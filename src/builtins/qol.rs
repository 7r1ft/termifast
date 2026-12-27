//! Practical everyday QoL commands from NEWCOMMANDS.md.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::builtins::{extra, fs as bfs, ps, sys as bsys};
use crate::config::AppConfig;
use crate::parser::{tokenize_args, wildcard_match};
use crate::state::{format_cmd_date, format_cmd_time, ShellState};
use crate::win32;

pub fn cmd_mkcd(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let dir = args_raw.trim();
    if dir.is_empty() {
        let _ = writeln!(stderr, "mkcd: usage: mkcd <directory>");
        return 1;
    }
    let rc = bfs::cmd_mkdir(dir, state, stdout, stderr);
    if rc != 0 {
        return rc;
    }
    bfs::cmd_cd(&format!("/d {}", dir), state, stdout, stderr)
}

pub fn cmd_up_dirs(
    levels: usize,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut target = state.cwd.clone();
    for _ in 0..levels {
        if let Some(p) = target.parent() {
            target = p.to_path_buf();
        }
    }
    if let Err(e) = state.set_cwd(&target) {
        let _ = writeln!(stderr, "{}", e);
        return 1;
    }
    0
}

pub fn cmd_findf(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let pat = args_raw.trim().trim_matches('"');
    if pat.is_empty() {
        let _ = writeln!(stderr, "findf: usage: findf <pattern>");
        return 1;
    }
    let wild = if pat.contains('*') || pat.contains('?') {
        pat.to_string()
    } else {
        format!("*{}*", pat)
    };
    let root = state.cwd.clone();
    let mut found = 0usize;
    findf_walk(&root, &wild, stdout, &mut found);
    if found == 0 {
        1
    } else {
        0
    }
}

fn findf_walk(dir: &Path, pat: &str, stdout: &mut dyn Write, found: &mut usize) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if wildcard_match(pat, &name) {
            let _ = writeln!(stdout, "{}", p.to_string_lossy());
            *found += 1;
        }
        if p.is_dir() {
            findf_walk(&p, pat, stdout, found);
        }
    }
}

pub fn cmd_trash(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "trash: usage: trash <file|dir>");
        return 1;
    }
    let mut rc = 0;
    for t in tokens {
        let p = state.resolve_path(&t);
        if !p.exists() {
            let _ = writeln!(stderr, "trash: not found: {}", t);
            rc = 1;
            continue;
        }
        let escaped = p.to_string_lossy().replace('\'', "''");
        let ps_cmd = if p.is_dir() {
            format!(
                "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory('{}','OnlyErrorDialogs','SendToRecycleBin')",
                escaped
            )
        } else {
            format!(
                "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{}','OnlyErrorDialogs','SendToRecycleBin')",
                escaped
            )
        };
        match Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_cmd])
            .status()
        {
            Ok(s) if s.success() => {
                let _ = writeln!(stdout, "Moved to Recycle Bin: {}", t);
            }
            _ => {
                let _ = writeln!(stderr, "trash: failed to recycle {}", t);
                rc = 1;
            }
        }
    }
    rc
}

pub fn cmd_paste(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    match win32::read_clipboard_text() {
        Some(text) => {
            let _ = write!(stdout, "{}", text);
            if !text.ends_with('\n') {
                let _ = writeln!(stdout);
            }
            0
        }
        None => {
            let _ = writeln!(stderr, "Clipboard is empty or unavailable.");
            1
        }
    }
}

pub fn cmd_port(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let port = args_raw.trim();
    if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
        let _ = writeln!(stderr, "port: usage: port <number>");
        return 1;
    }
    let needle = format!(":{}", port);
    match Command::new("netstat").args(["-ano"]).output() {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout);
            let mut found = false;
            for line in text.lines() {
                if line.contains(&needle) {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() >= 5 {
                        let pid = cols[cols.len() - 1];
                        let name = Command::new("tasklist")
                            .args(["/FI", &format!("PID eq {}", pid), "/NH", "/FO", "CSV"])
                            .output()
                            .ok()
                            .map(|t| {
                                let s = String::from_utf8_lossy(&t.stdout);
                                s.split(',').next().unwrap_or("").trim_matches('"').to_string()
                            })
                            .unwrap_or_default();
                        let _ = writeln!(stdout, "{}  PID={}  {}", line.trim(), pid, name);
                        found = true;
                    }
                }
            }
            if !found {
                let _ = writeln!(stdout, "No process found on port {}.", port);
                1
            } else {
                0
            }
        }
        Err(e) => {
            let _ = writeln!(stderr, "port: {}", e);
            1
        }
    }
}

pub fn cmd_killp(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let name = args_raw.trim();
    if name.is_empty() {
        let _ = writeln!(stderr, "killp: usage: killp <process_name>");
        return 1;
    }
    ps::cmd_stop_process(&format!("-Force -Name {}", name), state, stdout, stderr)
}

pub fn cmd_myip(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    // Local LAN IP via ipconfig
    if let Ok(o) = Command::new("ipconfig").output() {
        let text = String::from_utf8_lossy(&o.stdout);
        for line in text.lines() {
            if line.contains("IPv4 Address") {
                if let Some(ip) = line.split(':').nth(1) {
                    let _ = writeln!(stdout, "Local IP:  {}", ip.trim());
                }
            }
        }
    }
    // Public IP via curl
    if let Ok(o) = Command::new("curl.exe")
        .args(["-fsSL", "-m", "4", "https://api.ipify.org"])
        .output()
    {
        if o.status.success() {
            let _ = writeln!(stdout, "Public IP: {}", String::from_utf8_lossy(&o.stdout).trim());
        } else {
            let _ = writeln!(stdout, "Public IP: (offline or unreachable)");
        }
    }
    0
}

pub fn cmd_flushdns(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    match Command::new("ipconfig").arg("/flushdns").output() {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            let _ = stderr.write_all(&o.stderr);
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "flushdns: {}", e);
            1
        }
    }
}

pub fn cmd_pathls(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let p = state.get_env("PATH").unwrap_or_default();
    for entry in p.split(';').filter(|s| !s.is_empty()) {
        let _ = writeln!(stdout, "{}", entry);
    }
    0
}

pub fn cmd_envget(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let key = args_raw.trim().trim_matches('%');
    if key.is_empty() {
        let _ = writeln!(stderr, "envget: usage: envget <VAR>");
        return 1;
    }
    match state.get_env(key) {
        Some(v) => {
            let _ = writeln!(stdout, "{}", v);
            0
        }
        None => {
            let _ = writeln!(stderr, "Variable '{}' not defined.", key);
            1
        }
    }
}

pub fn cmd_git_shortcut(
    args: &[&str],
    extra_args: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut c = Command::new("git");
    c.current_dir(&state.cwd);
    c.args(args);
    if !extra_args.trim().is_empty() {
        if args == ["commit", "-m"] {
            c.arg(extra_args.trim().trim_matches('"'));
        } else {
            c.args(tokenize_args(extra_args));
        }
    }
    match c.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).status() {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => {
            let _ = writeln!(stderr, "git: {}", e);
            1
        }
    }
}

pub fn cmd_json(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let file = args_raw.trim().trim_matches('"');
    let raw = if !file.is_empty() {
        match fs::read_to_string(state.resolve_path(file)) {
            Ok(s) => s,
            Err(e) => {
                let _ = writeln!(stderr, "json: {}", e);
                return 1;
            }
        }
    } else if let Some(d) = stdin_data {
        String::from_utf8_lossy(d).into_owned()
    } else {
        let mut s = String::new();
        let _ = io::stdin().read_to_string(&mut s);
        s
    };

    // Zero-dependency JSON pretty printer
    let mut out = String::with_capacity(raw.len() + 64);
    let mut indent = 0usize;
    let mut in_str = false;
    let mut escape = false;
    for ch in raw.chars() {
        if in_str {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                out.push(ch);
            }
            '{' | '[' => {
                out.push(ch);
                indent += 2;
                out.push('\n');
                for _ in 0..indent {
                    out.push(' ');
                }
            }
            '}' | ']' => {
                indent = indent.saturating_sub(2);
                out.push('\n');
                for _ in 0..indent {
                    out.push(' ');
                }
                out.push(ch);
            }
            ',' => {
                out.push(',');
                out.push('\n');
                for _ in 0..indent {
                    out.push(' ');
                }
            }
            ':' => {
                out.push_str(": ");
            }
            c if c.is_whitespace() => {}
            other => out.push(other),
        }
    }
    let _ = writeln!(stdout, "{}", out);
    0
}

pub fn cmd_extract(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let Some(archive) = tokens.first() else {
        let _ = writeln!(stderr, "extract: usage: extract <archive>");
        return 1;
    };
    let path = state.resolve_path(archive);
    if !path.is_file() {
        let _ = writeln!(stderr, "extract: file not found: {}", archive);
        return 1;
    }
    let _ = writeln!(stdout, "Extracting {} ...", archive);
    // `tar -xf` is built into Windows 10/11 and supports .zip, .tar, .tar.gz, .7z (libarchive)
    match Command::new("tar")
        .args(["-xf", &path.to_string_lossy()])
        .current_dir(&state.cwd)
        .status()
    {
        Ok(s) if s.success() => {
            let _ = writeln!(stdout, "[OK] Extracted.");
            0
        }
        _ => {
            let _ = writeln!(stderr, "extract: failed (unsupported archive or missing tar).");
            1
        }
    }
}

pub fn cmd_note(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    AppConfig::ensure_dirs();
    let Some(notes_path) = AppConfig::app_dir().map(|d| d.join("notes.txt")) else {
        return 1;
    };
    let text = args_raw.trim();
    if text.is_empty() {
        match fs::read_to_string(&notes_path) {
            Ok(c) if !c.trim().is_empty() => {
                let lines: Vec<&str> = c.lines().collect();
                let start = lines.len().saturating_sub(20);
                for l in &lines[start..] {
                    let _ = writeln!(stdout, "{}", l);
                }
            }
            _ => {
                let _ = writeln!(stdout, "No notes yet. Add one with: note <text>");
            }
        }
        return 0;
    }
    let mut f = match OpenOptions::new().create(true).append(true).open(&notes_path) {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(stderr, "note: {}", e);
            return 1;
        }
    };
    let _ = writeln!(f, "[{} {}] {}", format_cmd_date(), format_cmd_time().trim(), text);
    let _ = writeln!(stdout, "Saved note.");
    0
}

pub fn cmd_timer(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let Some(mins_str) = tokens.first() else {
        let _ = writeln!(stderr, "timer: usage: timer <minutes> [label]");
        return 1;
    };
    let Ok(mins) = mins_str.parse::<f64>() else {
        let _ = writeln!(stderr, "timer: invalid minutes.");
        return 1;
    };
    let label = if tokens.len() > 1 {
        tokens[1..].join(" ")
    } else {
        "Timer".to_string()
    };
    let total_secs = (mins * 60.0).max(1.0) as u64;
    let _ = writeln!(stdout, "{}: counting down {}s...", label, total_secs);
    for rem in (1..=total_secs).rev() {
        let _ = write!(stdout, "\r  {:02}:{:02} remaining ", rem / 60, rem % 60);
        let _ = stdout.flush();
        thread::sleep(Duration::from_secs(1));
    }
    let _ = writeln!(stdout, "\r  [DONE] {} finished!\x07", label);
    0
}

pub fn cmd_hist(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let q = args_raw.trim().to_ascii_lowercase();
    for (i, h) in state.history.iter().enumerate() {
        if q.is_empty() || h.to_ascii_lowercase().contains(&q) {
            let _ = writeln!(stdout, "{:>4}  {}", i + 1, h);
        }
    }
    0
}

pub fn cmd_reload(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    state.config = AppConfig::load();
    state.prompt = state.config.prompt.clone();
    state.title = state.config.title.clone();
    state.path_cache.clear();
    win32::set_console_title(&state.title);
    let _ = writeln!(stdout, "Reloaded settings and cleared command cache.");
    0
}

pub fn cmd_clean_temp(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let Some(temp) = state.get_env("TEMP") else {
        return 1;
    };
    let mut freed = 0u64;
    let mut removed = 0u64;
    if let Ok(rd) = fs::read_dir(&temp) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                if fs::remove_file(&p).is_ok() {
                    freed += sz;
                    removed += 1;
                }
            }
        }
    }
    let _ = writeln!(
        stdout,
        "Cleaned {} temp file(s), freed {:.2} MB.",
        removed,
        freed as f64 / (1024.0 * 1024.0)
    );
    0
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = b"0123456789ABCDEF"[(b >> 4) as usize] as char;
            let lo = b"0123456789ABCDEF"[(b & 0x0F) as usize] as char;
            out.push(hi);
            out.push(lo);
        }
    }
    out
}

pub fn cmd_weather(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let city = args_raw.trim().trim_matches('"');
    let encoded = url_encode(city);
    let url = format!("https://wttr.in/{}?format=3", encoded);
    match Command::new("curl.exe").args(["-fsSL", "-m", "5", &url]).output() {
        Ok(o) if o.status.success() => {
            let _ = stdout.write_all(&o.stdout);
            0
        }
        _ => {
            let _ = writeln!(stderr, "weather: failed to fetch forecast.");
            1
        }
    }
}

pub fn cmd_qr(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let text = args_raw.trim().trim_matches('"').trim_matches('\'');
    if text.is_empty() {
        let _ = writeln!(stderr, "qr: usage: qr <text_or_url>");
        return 1;
    }
    let url = format!("https://qrenco.de/{}", url_encode(text));
    match Command::new("curl.exe").args(["-fsSL", "-m", "8", &url]).output() {
        Ok(o) if o.status.success() => {
            let _ = stdout.write_all(&o.stdout);
            0
        }
        _ => {
            let _ = writeln!(stderr, "qr: failed to generate QR code.");
            1
        }
    }
}

pub fn cmd_sizes_alias(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    extra::cmd_du(args_raw, state, stdout, stderr)
}

pub fn cmd_sysinfo_alias(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    bsys::cmd_systeminfo(args_raw, state, stdout, stderr)
}
