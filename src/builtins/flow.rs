use std::fs;
use std::io::Write;
use std::path::Path;

use crate::executor::{execute_line, execute_script_file};
use crate::parser::{tokenize_args, wildcard_match};
use crate::state::ShellState;

pub fn cmd_shift(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let mut start = 0usize;
    let trimmed = args_raw.trim();
    if let Some(rest) = trimmed.strip_prefix('/') {
        if let Ok(n) = rest.parse::<usize>() {
            start = n;
        }
    }
    if let Some(frame) = state.batch_stack.last_mut() {
        if start < frame.args.len() {
            frame.args.remove(start);
        }
    }
    0
}

pub fn cmd_goto(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let label = args_raw
        .trim()
        .trim_start_matches(':')
        .to_ascii_lowercase();
    if label.is_empty() {
        let _ = writeln!(stderr, "No label specified.");
        return 1;
    }
    if let Some(frame) = state.batch_stack.last_mut() {
        if label == "eof" {
            frame.exit_batch = true;
            return 0;
        }
        frame.goto_target = Some(label);
        0
    } else {
        let _ = writeln!(stderr, "GOTO is only valid in batch scripts.");
        1
    }
}

pub fn cmd_call(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.is_empty() {
        return 0;
    }

    // `call :label [args...]`
    if let Some(rest) = trimmed.strip_prefix(':') {
        let mut parts = tokenize_args(rest);
        if parts.is_empty() {
            return 1;
        }
        let label = parts.remove(0).to_ascii_lowercase();
        let parent_frame = match state.batch_stack.last() {
            Some(f) => f.clone(),
            None => {
                let _ = writeln!(stderr, "CALL :label is only valid in batch scripts.");
                return 1;
            }
        };
        let target_pc = match parent_frame.labels.get(&label) {
            Some(&pc) => pc,
            None => {
                let _ = writeln!(stderr, "The system cannot find the batch label specified - {}", label);
                return 1;
            }
        };
        let mut call_args = vec![format!(":{}", label)];
        call_args.extend(parts);
        let mut sub_frame = crate::state::BatchFrame {
            script_path: parent_frame.script_path,
            args: call_args,
            lines: parent_frame.lines,
            labels: parent_frame.labels,
            pc: target_pc,
            goto_target: None,
            exit_batch: false,
        };
        return crate::executor::run_batch_frame(&mut sub_frame, state);
    }

    let tokens = tokenize_args(trimmed);
    let target = &tokens[0];
    if let Some(path) = state.search_path_executable(target) {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if ext == "bat" || ext == "cmd" {
            return execute_script_file(&path, &tokens[1..], state);
        }
    }

    execute_line(trimmed, state, !state.batch_stack.is_empty())
}

pub fn cmd_if(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut s = args_raw.trim();
    let mut case_insensitive = false;
    if s.len() >= 2 && s[..2].eq_ignore_ascii_case("/i") {
        let next = s.as_bytes().get(2).copied().unwrap_or(b' ');
        if next.is_ascii_whitespace() {
            case_insensitive = true;
            s = s[2..].trim_start();
        }
    }

    let mut negate = false;
    if let Some(rest) = strip_kw_ci(s, "not") {
        negate = true;
        s = rest;
    }

    let (cond_ok, after_cond) = if let Some(rest) = strip_kw_ci(s, "exist") {
        let (target_raw, rem) = take_cmd_token(rest);
        let target = expand_for_header(target_raw, state);
        let p = state.resolve_path(target.trim_matches('"'));
        let exists = if target.contains('*') || target.contains('?') {
            let parent = p.parent().unwrap_or(&state.cwd);
            let pat = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            fs::read_dir(parent)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .any(|e| wildcard_match(&pat, &e.file_name().to_string_lossy()))
                })
                .unwrap_or(false)
        } else {
            p.exists()
        };
        (exists, rem)
    } else if let Some(rest) = strip_kw_ci(s, "defined") {
        let (var_raw, rem) = take_cmd_token(rest);
        let var = expand_for_header(var_raw, state);
        (state.get_env(&var).is_some(), rem)
    } else if let Some(rest) = strip_kw_ci(s, "errorlevel") {
        let (num_str_raw, rem) = take_cmd_token(rest);
        let num_str = expand_for_header(num_str_raw, state);
        let threshold = num_str.parse::<i32>().unwrap_or(0);
        (state.errorlevel >= threshold, rem)
    } else if let Some(rest) = strip_kw_ci(s, "cmdextversion") {
        let (num_str_raw, rem) = take_cmd_token(rest);
        let num_str = expand_for_header(num_str_raw, state);
        let threshold = num_str.parse::<i32>().unwrap_or(0);
        let ver = if state.extensions { 2 } else { 0 };
        (ver >= threshold, rem)
    } else if let Some((lhs_raw, rhs_raw, rem)) = parse_double_eq(s) {
        let lhs = expand_for_header(lhs_raw, state);
        let rhs = expand_for_header(rhs_raw, state);
        let ok = if case_insensitive {
            lhs.eq_ignore_ascii_case(&rhs)
        } else {
            lhs == rhs
        };
        (ok, rem)
    } else {
        let (lhs_raw, r1) = take_cmd_token(s);
        let (op, r2) = take_cmd_token(r1);
        let (rhs_raw, r3) = take_cmd_token(r2);
        if op.is_empty() || rhs_raw.is_empty() {
            let _ = writeln!(stderr, "The syntax of the command is incorrect.");
            return 1;
        }
        let lhs = expand_for_header(lhs_raw, state);
        let rhs = expand_for_header(rhs_raw, state);
        let l_clean = lhs.trim_matches('"');
        let r_clean = rhs.trim_matches('"');
        let num_cmp = match (l_clean.parse::<i64>(), r_clean.parse::<i64>()) {
            (Ok(a), Ok(b)) => Some(a.cmp(&b)),
            _ => None,
        };
        let ord = if let Some(c) = num_cmp {
            c
        } else if case_insensitive {
            l_clean.to_ascii_lowercase().cmp(&r_clean.to_ascii_lowercase())
        } else {
            l_clean.cmp(r_clean)
        };
        let ok = match op.to_ascii_lowercase().as_str() {
            "equ" => ord == std::cmp::Ordering::Equal,
            "neq" => ord != std::cmp::Ordering::Equal,
            "lss" => ord == std::cmp::Ordering::Less,
            "leq" => ord != std::cmp::Ordering::Greater,
            "gtr" => ord == std::cmp::Ordering::Greater,
            "geq" => ord != std::cmp::Ordering::Less,
            _ => {
                let _ = writeln!(stderr, "{} was unexpected at this time.", op);
                return 1;
            }
        };
        (ok, r3)
    };

    let result = if negate { !cond_ok } else { cond_ok };
    let (then_part, else_part) = split_if_else(after_cond.trim());

    let in_batch = !state.batch_stack.is_empty();
    if result {
        run_block_or_cmd(then_part, state, in_batch)
    } else if let Some(ep) = else_part {
        run_block_or_cmd(ep, state, in_batch)
    } else {
        state.errorlevel
    }
}

fn run_block_or_cmd(text: &str, state: &mut ShellState, in_batch: bool) -> i32 {
    let t = text.trim();
    if t.starts_with('(') && t.ends_with(')') && t.len() >= 2 {
        execute_line(&t[1..t.len() - 1], state, in_batch)
    } else {
        execute_line(t, state, in_batch)
    }
}

fn expand_for_header(s: &str, state: &mut ShellState) -> String {
    let in_batch = !state.batch_stack.is_empty();
    crate::parser::expand_percent_vars(s, state, in_batch)
}

fn split_if_else(s: &str) -> (&str, Option<&str>) {
    let bytes = s.as_bytes();
    let mut in_quotes = false;
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if b == b'(' {
                depth += 1;
            } else if b == b')' && depth > 0 {
                depth -= 1;
            } else if depth == 0 && b.is_ascii_whitespace() {
                let rest = s[i..].trim_start();
                if let Some(after) = strip_kw_ci(rest, "else") {
                    return (s[..i].trim(), Some(after.trim()));
                }
            }
        }
        i += 1;
    }
    (s, None)
}

fn strip_kw_ci<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    if s.len() >= kw.len() && s[..kw.len()].eq_ignore_ascii_case(kw) {
        let next = s.as_bytes().get(kw.len()).copied().unwrap_or(b' ');
        if next.is_ascii_whitespace() {
            return Some(s[kw.len()..].trim_start());
        }
    }
    None
}

fn take_cmd_token(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    if s.is_empty() {
        return ("", "");
    }
    if s.starts_with('"') {
        if let Some(end) = s[1..].find('"') {
            return (&s[..2 + end], s[2 + end..].trim_start());
        }
        return (s, "");
    }
    let idx = s.find(|c: char| c.is_ascii_whitespace()).unwrap_or(s.len());
    (&s[..idx], s[idx..].trim_start())
}

fn parse_double_eq(s: &str) -> Option<(&str, &str, &str)> {
    let bytes = s.as_bytes();
    let mut in_quotes = false;
    let mut i = 0;
    while i + 1 < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && b == b' ' {
            return None;
        } else if !in_quotes && b == b'=' && bytes[i + 1] == b'=' {
            let lhs = s[..i].trim();
            let after = s[i + 2..].trim_start();
            let (rhs, rem) = take_cmd_token(after);
            return Some((lhs, rhs, rem));
        }
        i += 1;
    }
    None
}

pub fn cmd_for(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut s = args_raw.trim();
    let mut mode = "";
    let mut root_dir: Option<String> = None;

    if s.len() >= 2 && s.as_bytes()[0] == b'/' {
        let flag = s.as_bytes()[1].to_ascii_lowercase();
        match flag {
            b'l' => {
                mode = "l";
                s = s[2..].trim_start();
            }
            b'd' => {
                mode = "d";
                s = s[2..].trim_start();
            }
            b'r' => {
                mode = "r";
                s = s[2..].trim_start();
                if !s.starts_with('%') {
                    let (dir, rem) = take_cmd_token(s);
                    root_dir = Some(dir.trim_matches('"').to_string());
                    s = rem;
                }
            }
            _ => {}
        }
    }

    // Parse loop variable `%i` or `%%i`
    let (var_tok, rem) = take_cmd_token(s);
    let var_ch = var_tok.trim_start_matches('%').chars().next();
    let var_ch = match var_ch {
        Some(c) if c.is_ascii_alphabetic() => c,
        _ => {
            let _ = writeln!(stderr, "{} was unexpected at this time.", var_tok);
            return 1;
        }
    };

    let rem = match strip_kw_ci(rem, "in") {
        Some(r) => r,
        None => {
            let _ = writeln!(stderr, "The syntax of the command is incorrect.");
            return 1;
        }
    };

    if !rem.starts_with('(') {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let close_pos = match rem.find(')') {
        Some(p) => p,
        None => {
            let _ = writeln!(stderr, "The syntax of the command is incorrect.");
            return 1;
        }
    };
    let set_str = &rem[1..close_pos];
    let after_set = rem[close_pos + 1..].trim_start();
    let body = match strip_kw_ci(after_set, "do") {
        Some(b) => b.trim(),
        None => {
            let _ = writeln!(stderr, "The syntax of the command is incorrect.");
            return 1;
        }
    };

    let in_batch = !state.batch_stack.is_empty();
    let mut rc = 0;

    if mode == "l" {
        let parts: Vec<i64> = set_str
            .split([',', ' ', ';'])
            .filter(|p| !p.trim().is_empty())
            .filter_map(|p| p.trim().parse().ok())
            .collect();
        if parts.len() != 3 {
            let _ = writeln!(stderr, "The syntax of the command is incorrect.");
            return 1;
        }
        let (start, step, end) = (parts[0], parts[1], parts[2]);
        let mut cur = start;
        while (step > 0 && cur <= end) || (step < 0 && cur >= end) {
            state.for_vars.insert(var_ch, cur.to_string());
            rc = run_block_or_cmd(body, state, in_batch);
            if step == 0 {
                break;
            }
            cur += step;
        }
        state.for_vars.remove(&var_ch);
        return rc;
    }

    let items = tokenize_args(set_str);
    let mut values = Vec::new();
    for item in items {
        if mode == "r" {
            let base = root_dir
                .as_deref()
                .map(|d| state.resolve_path(d))
                .unwrap_or_else(|| state.cwd.clone());
            collect_recursive_matches(&base, &item, &mut values);
        } else if item.contains('*') || item.contains('?') {
            if let Ok(rd) = fs::read_dir(&state.cwd) {
                let mut found: Vec<_> = rd
                    .flatten()
                    .filter(|e| {
                        let is_dir = e.path().is_dir();
                        if mode == "d" && !is_dir {
                            return false;
                        }
                        if mode.is_empty() && is_dir {
                            return false;
                        }
                        wildcard_match(&item, &e.file_name().to_string_lossy())
                    })
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect();
                found.sort();
                values.extend(found);
            }
        } else {
            values.push(item);
        }
    }

    for val in values {
        state.for_vars.insert(var_ch, val);
        rc = run_block_or_cmd(body, state, in_batch);
    }
    state.for_vars.remove(&var_ch);
    rc
}

fn collect_recursive_matches(dir: &Path, pat: &str, out: &mut Vec<String>) {
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut subdirs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if wildcard_match(pat, &e.file_name().to_string_lossy()) {
            out.push(p.to_string_lossy().into_owned());
        }
    }
    subdirs.sort();
    for sd in subdirs {
        collect_recursive_matches(&sd, pat, out);
    }
}
