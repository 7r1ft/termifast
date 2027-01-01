use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::builtins;
use crate::parser::{
    expand_delayed_vars, expand_percent_vars, parse_line, split_command_and_args, tokenize_args,
    ChainOp, ParsedCommand, Pipeline, RedirectKind,
};
use crate::state::{BatchFrame, ShellState};

pub fn execute_line(raw_line: &str, state: &mut ShellState, in_batch: bool) -> i32 {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return state.errorlevel;
    }
    if trimmed.starts_with(':') {
        return state.errorlevel;
    }

    if !trimmed.bytes().any(|b| {
        matches!(b, b'&' | b'|' | b'>' | b'<' | b'(' | b'^' | b'@' | b'%' | b'!')
    }) {
        let simple = ParsedCommand {
            raw: trimmed.to_string(),
            suppress_echo: false,
            redirects: Vec::new(),
        };
        let code = execute_stage(&simple, state, None, false, in_batch).0;
        state.errorlevel = code;
        return code;
    }

    let entries = parse_line(trimmed);
    if entries.is_empty() {
        return state.errorlevel;
    }

    let mut last_code = state.errorlevel;
    for entry in entries {
        let should_run = match entry.op {
            ChainOp::Always => true,
            ChainOp::And => last_code == 0,
            ChainOp::Or => last_code != 0,
        };
        if !should_run {
            continue;
        }
        let mut pipeline = entry.pipeline;
        for stage in &mut pipeline.stages {
            let s = stage.raw.trim_start();
            let first = s
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if !s.starts_with('(') && first != "for" && first != "if" {
                stage.raw = expand_percent_vars(&stage.raw, state, in_batch);
            }
        }
        last_code = execute_pipeline(&pipeline, state, in_batch);
        state.errorlevel = last_code;
        if state.should_exit {
            break;
        }
        if let Some(f) = state.batch_stack.last() {
            if f.exit_batch || f.goto_target.is_some() {
                break;
            }
        }
    }
    last_code
}

fn execute_pipeline(pipeline: &Pipeline, state: &mut ShellState, in_batch: bool) -> i32 {
    if pipeline.stages.is_empty() {
        return 0;
    }
    if pipeline.stages.len() == 1 {
        return execute_stage(&pipeline.stages[0], state, None, false, in_batch).0;
    }

    let mut piped_data: Option<Vec<u8>> = None;
    let mut last_code = 0;
    let last_idx = pipeline.stages.len() - 1;

    for (idx, stage) in pipeline.stages.iter().enumerate() {
        let capture_stdout = idx < last_idx;
        let (code, out_buf) = execute_stage(
            stage,
            state,
            piped_data.as_deref(),
            capture_stdout,
            in_batch,
        );
        last_code = code;
        piped_data = out_buf;
    }
    last_code
}

fn execute_stage(
    cmd: &ParsedCommand,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    capture_stdout: bool,
    in_batch: bool,
) -> (i32, Option<Vec<u8>>) {
    let trimmed_pre = cmd.raw.trim();
    if trimmed_pre.starts_with('(') && trimmed_pre.ends_with(')') && trimmed_pre.len() >= 2 {
        let inner = &trimmed_pre[1..trimmed_pre.len() - 1];
        let code = execute_line(inner, state, in_batch);
        return (code, if capture_stdout { Some(Vec::new()) } else { None });
    }

    let first_pre = trimmed_pre
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let raw_owned = if first_pre == "for" || first_pre == "if" {
        trimmed_pre.to_string()
    } else {
        expand_delayed_vars(trimmed_pre, state)
    };
    let raw = raw_owned.trim();
    if raw.is_empty() {
        return (0, if capture_stdout { Some(Vec::new()) } else { None });
    }

    if in_batch && state.echo_on && !cmd.suppress_echo && !raw.starts_with(':') {
        let _ = writeln!(io::stdout(), "{}", raw);
    }

    let (head, rest) = split_command_and_args(raw);
    let effective_raw = if let Some(alias) = state.aliases.get(&head.to_ascii_lowercase()).cloned() {
        if alias.contains("$*") {
            alias.replace("$*", rest)
        } else if rest.is_empty() {
            alias
        } else {
            format!("{} {}", alias, rest)
        }
    } else {
        raw.to_string()
    };

    let (cmd_name, args_raw) = split_command_and_args(&effective_raw);
    if cmd_name.is_empty() {
        return (0, if capture_stdout { Some(Vec::new()) } else { None });
    }

    if args_raw.is_empty()
        && cmd_name.len() == 2
        && cmd_name.as_bytes()[0].is_ascii_alphabetic()
        && cmd_name.as_bytes()[1] == b':'
    {
        let d = cmd_name.as_bytes()[0].to_ascii_uppercase() as char;
        let target = state
            .drive_dirs
            .get(&d)
            .cloned()
            .unwrap_or_else(|| Path::new(&format!("{}:\\", d)).to_path_buf());
        if let Err(e) = state.set_cwd(&target) {
            let _ = writeln!(io::stderr(), "The system cannot find the drive specified. ({})", e);
            return (1, if capture_stdout { Some(Vec::new()) } else { None });
        }
        return (0, if capture_stdout { Some(Vec::new()) } else { None });
    }

    let mut stdin_override: Option<Vec<u8>> = None;
    let mut stdout_file: Option<(String, bool)> = None;
    let mut stderr_file: Option<(String, bool)> = None;
    let mut stderr_to_out = false;
    let mut stdout_to_err = false;

    for r in &cmd.redirects {
        let target = r.target.trim_matches('"').to_string();
        match r.kind {
            RedirectKind::Stdin => {
                let p = state.resolve_path(&target);
                match fs::read(&p) {
                    Ok(bytes) => stdin_override = Some(bytes),
                    Err(_) => {
                        let _ = writeln!(io::stderr(), "The system cannot find the file specified.");
                        return (1, if capture_stdout { Some(Vec::new()) } else { None });
                    }
                }
            }
            RedirectKind::StdoutTrunc => stdout_file = Some((target, false)),
            RedirectKind::StdoutAppend => stdout_file = Some((target, true)),
            RedirectKind::StderrTrunc => stderr_file = Some((target, false)),
            RedirectKind::StderrAppend => stderr_file = Some((target, true)),
            RedirectKind::StderrToOut => stderr_to_out = true,
            RedirectKind::StdoutToErr => stdout_to_err = true,
        }
    }

    let effective_stdin = stdin_override.as_deref().or(stdin_data);

    if builtins::is_builtin(cmd_name) {
        let mut out_buf = Vec::<u8>::new();
        let mut err_buf = Vec::<u8>::new();
        let use_out_buf = capture_stdout || stdout_file.is_some() || stdout_to_err;
        let use_err_buf = stderr_file.is_some() || stderr_to_out;

        let mut real_out = io::stdout();
        let mut real_err = io::stderr();

        let code = {
            let out_writer: &mut dyn Write = if use_out_buf {
                &mut out_buf
            } else {
                &mut real_out
            };
            let err_writer: &mut dyn Write = if use_err_buf {
                &mut err_buf
            } else {
                &mut real_err
            };
            builtins::dispatch(cmd_name, args_raw, state, effective_stdin, out_writer, err_writer)
                .unwrap_or(1)
        };

        let _ = real_out.flush();
        let _ = real_err.flush();

        if stderr_to_out && !err_buf.is_empty() {
            if use_out_buf {
                out_buf.extend_from_slice(&err_buf);
            } else {
                let _ = real_out.write_all(&err_buf);
            }
            err_buf.clear();
        }
        if stdout_to_err && !out_buf.is_empty() {
            let _ = real_err.write_all(&out_buf);
            out_buf.clear();
        }
        if let Some((ref target, append)) = stderr_file {
            write_redirect_file(state, target, append, &err_buf);
        }
        if let Some((ref target, append)) = stdout_file {
            write_redirect_file(state, target, append, &out_buf);
            return (code, if capture_stdout { Some(Vec::new()) } else { None });
        }

        if capture_stdout {
            return (code, Some(out_buf));
        }
        return (code, None);
    }

    let resolved = state.search_path_executable(cmd_name);
    let exe_path = match resolved {
        Some(p) => p,
        None => {
            if looks_like_ps_cmdlet(cmd_name) {
                let ps_exe = if state.search_path_executable("pwsh").is_some() {
                    "pwsh"
                } else {
                    "powershell"
                };
                let full_cmd = if args_raw.is_empty() {
                    cmd_name.to_string()
                } else {
                    format!("{} {}", cmd_name, args_raw)
                };
                return run_external_process(
                    Path::new(ps_exe),
                    &format!("-NoProfile -Command \"{}\"", full_cmd.replace('"', "\\\"")),
                    state,
                    effective_stdin,
                    capture_stdout,
                    stdout_file.as_ref(),
                    stderr_file.as_ref(),
                    stderr_to_out,
                );
            }
            let msg = format!(
                "'{}' is not recognized as an internal or external command,\noperable program or batch file.\n",
                cmd_name
            );
            if let Some((ref target, append)) = stderr_file {
                write_redirect_file(state, target, append, msg.as_bytes());
            } else if stderr_to_out && capture_stdout {
                return (9009, Some(msg.into_bytes()));
            } else {
                let _ = io::stderr().write_all(msg.as_bytes());
            }
            return (9009, if capture_stdout { Some(Vec::new()) } else { None });
        }
    };

    let ext = exe_path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "bat" || ext == "cmd" {
        let args = tokenize_args(args_raw);
        if cfg!(windows) {
            return run_batch_via_cmd(
                &exe_path,
                &args,
                state,
                effective_stdin,
                capture_stdout,
                stdout_file.as_ref(),
                stderr_file.as_ref(),
                stderr_to_out,
            );
        }
        let code = execute_script_file(&exe_path, &args, state);
        return (code, if capture_stdout { Some(Vec::new()) } else { None });
    }

    if ext == "ps1" {
        let ps_exe = if state.search_path_executable("pwsh").is_some() {
            "pwsh"
        } else {
            "powershell"
        };
        let ps_args = format!(
            "-NoProfile -ExecutionPolicy Bypass -File \"{}\" {}",
            exe_path.to_string_lossy(),
            args_raw
        );
        return run_external_process(
            Path::new(ps_exe),
            ps_args.trim(),
            state,
            effective_stdin,
            capture_stdout,
            stdout_file.as_ref(),
            stderr_file.as_ref(),
            stderr_to_out,
        );
    }

    run_external_process(
        &exe_path,
        args_raw,
        state,
        effective_stdin,
        capture_stdout,
        stdout_file.as_ref(),
        stderr_file.as_ref(),
        stderr_to_out,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_batch_via_cmd(
    exe_path: &Path,
    args: &[String],
    state: &ShellState,
    stdin_data: Option<&[u8]>,
    capture_stdout: bool,
    stdout_file: Option<&(String, bool)>,
    stderr_file: Option<&(String, bool)>,
    stderr_to_out: bool,
) -> (i32, Option<Vec<u8>>) {
    let mut cmd = Command::new("cmd.exe");
    cmd.current_dir(&state.cwd);
    cmd.arg("/c").arg(exe_path);
    for a in args {
        cmd.arg(a);
    }

    if stdin_data.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let pipe_out = capture_stdout || stdout_file.is_some();
    if pipe_out {
        cmd.stdout(Stdio::piped());
    }
    let pipe_err = stderr_file.is_some() || stderr_to_out;
    if pipe_err {
        cmd.stderr(Stdio::piped());
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(io::stderr(), "Failed to execute '{}': {}", exe_path.to_string_lossy(), e);
            return (1, if capture_stdout { Some(Vec::new()) } else { None });
        }
    };

    if let Some(data) = stdin_data {
        if let Some(mut child_in) = child.stdin.take() {
            let _ = child_in.write_all(data);
        }
    }

    let mut out_bytes = Vec::new();
    let mut err_bytes = Vec::new();
    if pipe_out {
        if let Some(mut s) = child.stdout.take() {
            let _ = s.read_to_end(&mut out_bytes);
        }
    }
    if pipe_err {
        if let Some(mut s) = child.stderr.take() {
            let _ = s.read_to_end(&mut err_bytes);
        }
    }

    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);

    if state.is_tty && !pipe_out {
        crate::win32::enable_vt_mode();
    }

    if stderr_to_out && !err_bytes.is_empty() {
        if pipe_out {
            out_bytes.extend_from_slice(&err_bytes);
        } else {
            let _ = io::stdout().write_all(&err_bytes);
        }
        err_bytes.clear();
    }
    if let Some((target, append)) = stderr_file {
        write_redirect_file(state, target, *append, &err_bytes);
    }
    if let Some((target, append)) = stdout_file {
        write_redirect_file(state, target, *append, &out_bytes);
        return (code, if capture_stdout { Some(Vec::new()) } else { None });
    }
    if capture_stdout {
        return (code, Some(out_bytes));
    }
    (code, None)
}

#[allow(clippy::too_many_arguments)]
fn run_external_process(
    exe_path: &Path,
    args_raw: &str,
    state: &ShellState,
    stdin_data: Option<&[u8]>,
    capture_stdout: bool,
    stdout_file: Option<&(String, bool)>,
    stderr_file: Option<&(String, bool)>,
    stderr_to_out: bool,
) -> (i32, Option<Vec<u8>>) {
    let mut cmd = Command::new(exe_path);
    cmd.current_dir(&state.cwd);
    for a in tokenize_args(args_raw) {
        cmd.arg(a);
    }

    if stdin_data.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let pipe_out = capture_stdout || stdout_file.is_some();
    if pipe_out {
        cmd.stdout(Stdio::piped());
    }
    let pipe_err = stderr_file.is_some() || stderr_to_out;
    if pipe_err {
        cmd.stderr(Stdio::piped());
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(io::stderr(), "Failed to execute '{}': {}", exe_path.to_string_lossy(), e);
            return (1, if capture_stdout { Some(Vec::new()) } else { None });
        }
    };

    if let Some(data) = stdin_data {
        if let Some(mut child_in) = child.stdin.take() {
            let _ = child_in.write_all(data);
        }
    }

    let mut out_bytes = Vec::new();
    let mut err_bytes = Vec::new();
    if pipe_out {
        if let Some(mut s) = child.stdout.take() {
            let _ = s.read_to_end(&mut out_bytes);
        }
    }
    if pipe_err {
        if let Some(mut s) = child.stderr.take() {
            let _ = s.read_to_end(&mut err_bytes);
        }
    }

    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);

    if state.is_tty && !pipe_out {
        crate::win32::enable_vt_mode();
    }

    if stderr_to_out && !err_bytes.is_empty() {
        if pipe_out {
            out_bytes.extend_from_slice(&err_bytes);
        } else {
            let _ = io::stdout().write_all(&err_bytes);
        }
        err_bytes.clear();
    }
    if let Some((target, append)) = stderr_file {
        write_redirect_file(state, target, *append, &err_bytes);
    }
    if let Some((target, append)) = stdout_file {
        write_redirect_file(state, target, *append, &out_bytes);
        return (code, if capture_stdout { Some(Vec::new()) } else { None });
    }
    if capture_stdout {
        return (code, Some(out_bytes));
    }
    (code, None)
}

fn looks_like_ps_cmdlet(name: &str) -> bool {
    let mut parts = name.splitn(2, '-');
    match (parts.next(), parts.next()) {
        (Some(verb), Some(noun)) => {
            !verb.is_empty()
                && !noun.is_empty()
                && verb.chars().all(|c| c.is_ascii_alphabetic())
                && noun.chars().all(|c| c.is_ascii_alphanumeric())
        }
        _ => false,
    }
}

fn write_redirect_file(state: &ShellState, target: &str, append: bool, bytes: &[u8]) {
    if target.eq_ignore_ascii_case("nul") {
        return;
    }
    let path = state.resolve_path(target);
    let file_res = if append {
        OpenOptions::new().create(true).append(true).open(&path)
    } else {
        File::create(&path)
    };
    match file_res {
        Ok(mut f) => {
            let _ = f.write_all(bytes);
        }
        Err(e) => {
            let _ = writeln!(io::stderr(), "Cannot open '{}' for writing: {}", target, e);
        }
    }
}

pub fn execute_script_file(path: &Path, args: &[String], state: &mut ShellState) -> i32 {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(io::stderr(), "Cannot open batch file '{}': {}", path.to_string_lossy(), e);
            return 1;
        }
    };
    let mut lines: Vec<String> = Vec::new();
    let mut acc = String::new();
    let mut paren_depth: usize = 0;

    for raw_line in content.lines() {
        let l = raw_line.trim_end();
        if !acc.is_empty() {
            if paren_depth > 0 && !l.trim().is_empty() && !acc.trim_end().ends_with('(') {
                let last_non_ws = acc.trim_end().chars().last();
                if last_non_ws != Some('&') && !l.trim_start().starts_with(')') {
                    acc.push_str(" & ");
                } else {
                    acc.push(' ');
                }
            }
            acc.push_str(l.trim());
        } else {
            acc = l.to_string();
        }

        let mut in_q = false;
        for ch in l.chars() {
            if ch == '"' {
                in_q = !in_q;
            } else if !in_q {
                if ch == '(' {
                    paren_depth += 1;
                } else if ch == ')' && paren_depth > 0 {
                    paren_depth -= 1;
                }
            }
        }

        if paren_depth == 0 {
            lines.push(std::mem::take(&mut acc));
        }
    }
    if !acc.is_empty() {
        lines.push(acc);
    }
    let mut labels = HashMap::new();
    for (idx, l) in lines.iter().enumerate() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix(':') {
            if !rest.starts_with(':') {
                let lbl = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !lbl.is_empty() {
                    labels.entry(lbl).or_insert(idx + 1);
                }
            }
        }
    }

    let mut frame_args = vec![path.to_string_lossy().into_owned()];
    frame_args.extend(args.iter().cloned());

    let mut frame = BatchFrame {
        script_path: Some(path.to_path_buf()),
        args: frame_args,
        lines,
        labels,
        pc: 0,
        goto_target: None,
        exit_batch: false,
    };

    run_batch_frame(&mut frame, state)
}

pub fn run_batch_frame(frame: &mut BatchFrame, state: &mut ShellState) -> i32 {
    state.batch_stack.push(frame.clone());
    let mut rc = 0;

    loop {
        let (line_opt, should_stop) = {
            let top = state.batch_stack.last_mut().unwrap();
            if let Some(target) = top.goto_target.take() {
                if let Some(&new_pc) = top.labels.get(&target) {
                    top.pc = new_pc;
                } else {
                    let _ = writeln!(
                        io::stderr(),
                        "The system cannot find the batch label specified - {}",
                        target
                    );
                    rc = 1;
                    break;
                }
            }
            if top.exit_batch || state.should_exit || top.pc >= top.lines.len() {
                (None, true)
            } else {
                let l = top.lines[top.pc].clone();
                top.pc += 1;
                (Some(l), false)
            }
        };

        if should_stop {
            break;
        }
        if let Some(line) = line_opt {
            rc = execute_line(&line, state, true);
        }
    }

    state.batch_stack.pop();
    rc
}
