
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::builtins::{fs as bfs, sys as bsys};
use crate::executor::execute_line;
use crate::parser::tokenize_args;
use crate::state::{drive_letter_of, format_cmd_date, format_cmd_time, ShellState};
use crate::win32;

pub fn cmd_ls(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut show_all = false;
    let mut bare = false;
    let mut recurse = false;
    let mut target: Option<String> = None;

    for t in tokens {
        let low = t.to_ascii_lowercase();
        if low == "-force" || low == "-a" || low == "-la" || low == "-al" {
            show_all = true;
        } else if low == "-name" || low == "-1" {
            bare = true;
        } else if low == "-recurse" || low == "-r" {
            recurse = true;
        } else if low == "-l" || low == "-h" || low == "-lh" {
        } else if low == "-path" || low == "-literalpath" {
            continue;
        } else if !low.starts_with('-') {
            target = Some(t);
        }
    }

    let mut dir_args = String::new();
    if show_all {
        dir_args.push_str("/a ");
    }
    if bare {
        dir_args.push_str("/b ");
    }
    if recurse {
        dir_args.push_str("/s ");
    }
    if let Some(t) = target {
        dir_args.push('"');
        dir_args.push_str(&t);
        dir_args.push('"');
    }
    bfs::cmd_dir(dir_args.trim(), state, stdout, stderr)
}

pub fn cmd_pwd(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{}", state.cwd_display());
    0
}

pub fn cmd_set_location(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let target = tokens
        .into_iter()
        .find(|t| !t.eq_ignore_ascii_case("-path") && !t.eq_ignore_ascii_case("-literalpath"))
        .unwrap_or_default();
    if target.is_empty() {
        return bfs::cmd_cd("", state, stdout, stderr);
    }
    bfs::cmd_cd(&format!("/d \"{}\"", target), state, stdout, stderr)
}

pub fn cmd_get_content(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut head_n: Option<usize> = None;
    let mut tail_n: Option<usize> = None;
    let mut files = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "-head" || low == "-totalcount" || low == "-first" {
            i += 1;
            head_n = tokens.get(i).and_then(|s| s.parse().ok());
        } else if low == "-tail" || low == "-last" {
            i += 1;
            tail_n = tokens.get(i).and_then(|s| s.parse().ok());
        } else if low == "-path" || low == "-literalpath" || low == "-raw" || low == "-encoding" {
            if low == "-encoding" {
                i += 1;
            }
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }

    if files.is_empty() {
        let _ = writeln!(stderr, "Get-Content: missing file path.");
        return 1;
    }

    if head_n.is_none() && tail_n.is_none() {
        let joined = files
            .iter()
            .map(|f| format!("\"{}\"", f))
            .collect::<Vec<_>>()
            .join(" ");
        return bfs::cmd_type(&joined, state, stdout, stderr);
    }

    for f in files {
        match fs::read_to_string(state.resolve_path(&f)) {
            Ok(content) => {
                let lines: Vec<&str> = content.lines().collect();
                if let Some(n) = head_n {
                    for l in lines.iter().take(n) {
                        let _ = writeln!(stdout, "{}", l);
                    }
                } else if let Some(n) = tail_n {
                    let start = lines.len().saturating_sub(n);
                    for l in &lines[start..] {
                        let _ = writeln!(stdout, "{}", l);
                    }
                }
            }
            Err(e) => {
                let _ = writeln!(stderr, "{}: {}", f, e);
                return 1;
            }
        }
    }
    0
}

pub fn cmd_write_file(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    append: bool,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut path: Option<String> = None;
    let mut value: Option<String> = None;
    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "-path" || low == "-filepath" || low == "-literalpath" {
            i += 1;
            path = tokens.get(i).cloned();
        } else if low == "-value" || low == "-inputobject" {
            i += 1;
            value = tokens.get(i).cloned();
        } else if low == "-encoding" {
            i += 1;
        } else if low == "-append" || low == "-nonewline" || low == "-force" {
        } else if path.is_none() {
            path = Some(tokens[i].clone());
        } else if value.is_none() {
            value = Some(tokens[i].clone());
        }
        i += 1;
    }

    let path_str = match path {
        Some(p) => p,
        None => {
            let _ = writeln!(stderr, "Missing target file path.");
            return 1;
        }
    };
    let target = state.resolve_path(&path_str);
    let mut f = match if append {
        OpenOptions::new().create(true).append(true).open(&target)
    } else {
        fs::File::create(&target)
    } {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    };

    if let Some(v) = value {
        let _ = writeln!(f, "{}", v);
    } else if let Some(d) = stdin_data {
        let _ = f.write_all(d);
    }
    0
}

pub fn cmd_new_item(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut is_dir = false;
    let mut path: Option<String> = None;
    let mut value: Option<String> = None;
    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "-itemtype" || low == "-type" {
            i += 1;
            if let Some(t) = tokens.get(i) {
                is_dir = t.eq_ignore_ascii_case("directory") || t.eq_ignore_ascii_case("dir");
            }
        } else if low == "-path" {
            i += 1;
            path = tokens.get(i).cloned();
        } else if low == "-value" {
            i += 1;
            value = tokens.get(i).cloned();
        } else if low == "-force" {
        } else if path.is_none() {
            path = Some(tokens[i].clone());
        }
        i += 1;
    }

    let p_str = match path {
        Some(p) => p,
        None => {
            let _ = writeln!(stderr, "New-Item: missing path.");
            return 1;
        }
    };
    let p = state.resolve_path(&p_str);
    let res = if is_dir {
        fs::create_dir_all(&p)
    } else {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&p, value.unwrap_or_default())
    };
    if let Err(e) = res {
        let _ = writeln!(stderr, "{}", e);
        1
    } else {
        0
    }
}

pub fn cmd_touch(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "touch: missing file operand");
        return 1;
    }
    for t in tokens {
        let p = state.resolve_path(&t);
        if !p.exists() {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Err(e) = fs::File::create(&p) {
                let _ = writeln!(stderr, "touch: {}: {}", t, e);
                return 1;
            }
        }
    }
    0
}

pub fn cmd_test_path(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut path = None;
    let mut container = false;
    let mut leaf = false;
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "-pathtype" | "-path" | "-literalpath" => {}
            "container" => container = true,
            "leaf" => leaf = true,
            _ => {
                if path.is_none() {
                    path = Some(t);
                }
            }
        }
    }
    let ok = match path {
        Some(p_str) => {
            let p = state.resolve_path(&p_str);
            if container {
                p.is_dir()
            } else if leaf {
                p.is_file()
            } else {
                p.exists()
            }
        }
        None => false,
    };
    let _ = writeln!(stdout, "{}", if ok { "True" } else { "False" });
    if ok { 0 } else { 1 }
}

pub fn cmd_resolve_path(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let t = match tokens.into_iter().find(|x| !x.starts_with('-')) {
        Some(x) => x,
        None => {
            let _ = writeln!(stdout, "{}", state.cwd_display());
            return 0;
        }
    };
    let p = state.resolve_path(&t);
    match fs::canonicalize(&p) {
        Ok(c) => {
            let _ = writeln!(stdout, "{}", crate::state::strip_verbatim_prefix(c).to_string_lossy());
            0
        }
        Err(_) => {
            let _ = writeln!(stderr, "Cannot find path '{}'", t);
            1
        }
    }
}

pub fn cmd_split_path(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut want_leaf = false;
    let mut path_str = String::new();
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "-leaf" => want_leaf = true,
            "-parent" | "-path" => {}
            _ => path_str = t,
        }
    }
    let p = PathBuf::from(&path_str);
    if want_leaf {
        let _ = writeln!(stdout, "{}", p.file_name().unwrap_or_default().to_string_lossy());
    } else {
        let _ = writeln!(stdout, "{}", p.parent().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default());
    }
    0
}

pub fn cmd_join_path(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens: Vec<String> = tokenize_args(args_raw)
        .into_iter()
        .filter(|t| !t.eq_ignore_ascii_case("-path") && !t.eq_ignore_ascii_case("-childpath"))
        .collect();
    if tokens.len() < 2 {
        let _ = writeln!(stderr, "Join-Path: requires path and childPath.");
        return 1;
    }
    let mut p = PathBuf::from(&tokens[0]);
    for child in &tokens[1..] {
        p = p.join(child);
    }
    let _ = writeln!(stdout, "{}", p.to_string_lossy());
    0
}

pub fn cmd_remove_item(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut recurse = false;
    let mut targets = Vec::new();
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "-recurse" | "-r" | "-rf" => recurse = true,
            "-force" | "-f" | "-path" | "-literalpath" => {}
            _ => targets.push(t),
        }
    }
    let mut rc = 0;
    for t in targets {
        let p = state.resolve_path(&t);
        if p.is_dir() && recurse {
            rc |= bfs::cmd_rmdir(&format!("/s /q \"{}\"", t), state, stdout, stderr);
        } else if p.is_dir() {
            rc |= bfs::cmd_rmdir(&format!("\"{}\"", t), state, stdout, stderr);
        } else {
            rc |= bfs::cmd_del(&format!("/f /q \"{}\"", t), state, stdout, stderr);
        }
    }
    rc
}

pub fn cmd_select_string(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut pattern: Option<String> = None;
    let mut files = Vec::new();
    let mut case_sensitive = false;
    let mut invert = false;
    let mut line_nums = false;

    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "-pattern" {
            i += 1;
            pattern = tokens.get(i).cloned();
        } else if low == "-path" {
            i += 1;
            if let Some(f) = tokens.get(i) {
                files.push(f.clone());
            }
        } else if low == "-casesensitive" {
            case_sensitive = true;
        } else if low == "-notmatch" || low == "-v" {
            invert = true;
        } else if low == "-n" {
            line_nums = true;
        } else if low == "-i" {
            case_sensitive = false;
        } else if low == "-simplematch" {
        } else if pattern.is_none() {
            pattern = Some(tokens[i].clone());
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }

    let pat = match pattern {
        Some(p) => p,
        None => {
            let _ = writeln!(stderr, "Select-String: missing pattern.");
            return 1;
        }
    };
    let mut find_args = String::new();
    if !case_sensitive {
        find_args.push_str("/i ");
    }
    if invert {
        find_args.push_str("/v ");
    }
    if line_nums {
        find_args.push_str("/n ");
    }
    find_args.push('"');
    find_args.push_str(&pat);
    find_args.push('"');
    for f in files {
        find_args.push_str(" \"");
        find_args.push_str(&f);
        find_args.push('"');
    }
    bfs::cmd_find(&find_args, state, stdin_data, stdout, stderr)
}

pub fn cmd_select_object(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut first: Option<usize> = None;
    let mut last: Option<usize> = None;
    let mut skip = 0usize;
    let mut unique = false;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "-first" | "-n" => {
                i += 1;
                first = tokens.get(i).and_then(|s| s.parse().ok());
            }
            "-last" => {
                i += 1;
                last = tokens.get(i).and_then(|s| s.parse().ok());
            }
            "-skip" => {
                i += 1;
                skip = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            "-unique" => unique = true,
            _ => {}
        }
        i += 1;
    }

    let text = read_stdin_text(stdin_data);
    let mut lines: Vec<&str> = text.lines().skip(skip).collect();
    if unique {
        let mut seen = std::collections::HashSet::new();
        lines.retain(|l| seen.insert(*l));
    }
    if let Some(n) = first {
        lines.truncate(n);
    } else if let Some(n) = last {
        let start = lines.len().saturating_sub(n);
        lines = lines[start..].to_vec();
    }
    for l in lines {
        let _ = writeln!(stdout, "{}", l);
    }
    0
}

pub fn cmd_head(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut n = 10usize;
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-n" {
            i += 1;
            n = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(10);
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    if files.is_empty() {
        let text = read_stdin_text(stdin_data);
        for l in text.lines().take(n) {
            let _ = writeln!(stdout, "{}", l);
        }
        return 0;
    }
    for f in files {
        match fs::read_to_string(state.resolve_path(&f)) {
            Ok(c) => {
                for l in c.lines().take(n) {
                    let _ = writeln!(stdout, "{}", l);
                }
            }
            Err(e) => {
                let _ = writeln!(stderr, "head: {}: {}", f, e);
                return 1;
            }
        }
    }
    0
}

pub fn cmd_tail(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut n = 10usize;
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-n" {
            i += 1;
            n = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(10);
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    let print_tail = |text: &str, out: &mut dyn Write| {
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(n);
        for l in &lines[start..] {
            let _ = writeln!(out, "{}", l);
        }
    };
    if files.is_empty() {
        print_tail(&read_stdin_text(stdin_data), stdout);
        return 0;
    }
    for f in files {
        match fs::read_to_string(state.resolve_path(&f)) {
            Ok(c) => print_tail(&c, stdout),
            Err(e) => {
                let _ = writeln!(stderr, "tail: {}: {}", f, e);
                return 1;
            }
        }
    }
    0
}

pub fn cmd_measure_object(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut files = Vec::new();
    for t in tokens {
        if !t.starts_with('-') {
            files.push(t);
        }
    }
    let text = if !files.is_empty() {
        let mut s = String::new();
        for f in files {
            match fs::read_to_string(state.resolve_path(&f)) {
                Ok(c) => s.push_str(&c),
                Err(e) => {
                    let _ = writeln!(stderr, "{}: {}", f, e);
                    return 1;
                }
            }
        }
        s
    } else {
        read_stdin_text(stdin_data)
    };
    let lines = text.lines().count();
    let words = text.split_whitespace().count();
    let chars = text.chars().count();
    let _ = writeln!(stdout, "Lines:      {}", lines);
    let _ = writeln!(stdout, "Words:      {}", words);
    let _ = writeln!(stdout, "Characters: {}", chars);
    0
}

pub fn cmd_uniq(
    _args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let text = read_stdin_text(stdin_data);
    let mut prev: Option<&str> = None;
    for l in text.lines() {
        if prev != Some(l) {
            let _ = writeln!(stdout, "{}", l);
            prev = Some(l);
        }
    }
    0
}

pub fn cmd_tee(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let append = tokens.iter().any(|t| t.eq_ignore_ascii_case("-append") || t == "-a");
    let path = match tokens.into_iter().find(|t| !t.starts_with('-')) {
        Some(p) => p,
        None => {
            let _ = writeln!(stderr, "Tee-Object: missing file path.");
            return 1;
        }
    };
    let text = read_stdin_text(stdin_data);
    let _ = write!(stdout, "{}", text);
    let target = state.resolve_path(&path);
    let res = if append {
        OpenOptions::new().create(true).append(true).open(&target).and_then(|mut f| f.write_all(text.as_bytes()))
    } else {
        fs::write(&target, text.as_bytes())
    };
    if let Err(e) = res {
        let _ = writeln!(stderr, "{}", e);
        return 1;
    }
    0
}

pub fn cmd_write_host(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut no_newline = false;
    let mut parts = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "-nonewline" {
            no_newline = true;
        } else if low == "-foregroundcolor" || low == "-backgroundcolor" || low == "-separator" {
            i += 1;
        } else if low == "-object" {
        } else {
            parts.push(tokens[i].clone());
        }
        i += 1;
    }
    if no_newline {
        let _ = write!(stdout, "{}", parts.join(" "));
    } else {
        let _ = writeln!(stdout, "{}", parts.join(" "));
    }
    0
}

pub fn cmd_get_date(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{} {}", format_cmd_date(), format_cmd_time());
    0
}

pub fn cmd_get_random(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut min = 0i64;
    let mut max = i32::MAX as i64;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "-minimum" | "-min" => {
                i += 1;
                min = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(0);
            }
            "-maximum" | "-max" => {
                i += 1;
                max = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(max);
            }
            _ => {}
        }
        i += 1;
    }
    let span = (max - min).max(1) as u64;
    let val = min + (state.next_random() as u64 % span) as i64;
    let _ = writeln!(stdout, "{}", val);
    0
}

pub fn cmd_get_psdrive(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{:<6} {:>12} {:>12}  {}", "Name", "Used (GB)", "Free (GB)", "Label");
    let _ = writeln!(stdout, "{:<6} {:>12} {:>12}  {}", "----", "---------", "---------", "-----");
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        if let Some((free, total)) = win32::get_disk_free_space(&root) {
            let used = total.saturating_sub(free);
            let label = win32::get_volume_info(&root).map(|(l, _, _)| l).unwrap_or_default();
            let _ = writeln!(
                stdout,
                "{:<6} {:>12.2} {:>12.2}  {}",
                letter as char,
                used as f64 / (1024.0 * 1024.0 * 1024.0),
                free as f64 / (1024.0 * 1024.0 * 1024.0),
                label
            );
        }
    }
    0
}

pub fn cmd_get_clipboard(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    match Command::new("powershell")
        .args(["-NoProfile", "-Command", "Get-Clipboard"])
        .output()
    {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            let _ = stderr.write_all(&o.stderr);
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            1
        }
    }
}

pub fn cmd_get_filehash(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut algo = "SHA256".to_string();
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("-algorithm") {
            i += 1;
            if let Some(a) = tokens.get(i) {
                algo = a.to_ascii_uppercase();
            }
        } else if tokens[i].eq_ignore_ascii_case("-path") {
            i += 1;
            if let Some(f) = tokens.get(i) {
                files.push(f.clone());
            }
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    for f in files {
        let p = state.resolve_path(&f);
        match Command::new("certutil")
            .args(["-hashfile", &p.to_string_lossy(), &algo])
            .output()
        {
            Ok(o) => {
                let s = String::from_utf8_lossy(&o.stdout);
                if let Some(hash) = s.lines().nth(1) {
                    let _ = writeln!(stdout, "{}  {}  {}", algo, hash.trim(), f);
                } else {
                    let _ = stdout.write_all(&o.stdout);
                }
            }
            Err(e) => {
                let _ = writeln!(stderr, "{}", e);
                return 1;
            }
        }
    }
    0
}

pub fn cmd_get_process(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut c = Command::new("tasklist");
    let tokens = tokenize_args(args_raw);
    if !tokens.is_empty() {
        let filter = format!("IMAGENAME eq {}*", tokens[0].trim_end_matches('*'));
        c.args(["/FI", &filter]);
    }
    match c.output() {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            let _ = stderr.write_all(&o.stderr);
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            1
        }
    }
}

pub fn cmd_stop_process(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut pid: Option<String> = None;
    let mut name: Option<String> = None;
    let mut force = false;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "-id" | "-pid" => {
                i += 1;
                pid = tokens.get(i).cloned();
            }
            "-name" => {
                i += 1;
                name = tokens.get(i).cloned();
            }
            "-force" | "-9" => force = true,
            _ => {
                if tokens[i].chars().all(|c| c.is_ascii_digit()) {
                    pid = Some(tokens[i].clone());
                } else {
                    name = Some(tokens[i].clone());
                }
            }
        }
        i += 1;
    }
    let mut c = Command::new("taskkill");
    if force {
        c.arg("/F");
    }
    if let Some(p) = pid {
        c.args(["/PID", &p]);
    } else if let Some(n) = name {
        let img = if n.to_ascii_lowercase().ends_with(".exe") {
            n
        } else {
            format!("{}.exe", n)
        };
        c.args(["/IM", &img]);
    } else {
        let _ = writeln!(stderr, "Stop-Process: specify -Id or -Name.");
        return 1;
    }
    match c.output() {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            let _ = stderr.write_all(&o.stderr);
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            1
        }
    }
}

pub fn cmd_sleep(
    args_raw: &str,
    _state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut ms: Option<u64> = None;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "-milliseconds" | "-ms" => {
                i += 1;
                ms = tokens.get(i).and_then(|s| s.parse().ok());
            }
            "-seconds" | "-s" => {
                i += 1;
                ms = tokens.get(i).and_then(|s| s.parse::<f64>().ok()).map(|v| (v * 1000.0) as u64);
            }
            _ => {
                if ms.is_none() {
                    ms = tokens[i].parse::<f64>().ok().map(|v| (v * 1000.0) as u64);
                }
            }
        }
        i += 1;
    }
    match ms {
        Some(m) => {
            thread::sleep(Duration::from_millis(m));
            0
        }
        None => {
            let _ = writeln!(stderr, "Start-Sleep: invalid duration.");
            1
        }
    }
}

pub fn cmd_measure_command(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    let inner = if trimmed.starts_with('{') && trimmed.ends_with('}') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    let start = Instant::now();
    let code = execute_line(inner, state, false);
    let elapsed = start.elapsed();
    let _ = writeln!(stdout, "\nTotalMilliseconds: {:.3}", elapsed.as_secs_f64() * 1000.0);
    code
}

pub fn cmd_curl(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let args: Vec<String> = tokens
        .into_iter()
        .map(|t| if t.eq_ignore_ascii_case("-uri") { String::new() } else { t })
        .filter(|t| !t.is_empty())
        .collect();
    let status = Command::new("curl.exe")
        .args(args)
        .current_dir(&state.cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    if state.is_tty {
        win32::enable_vt_mode();
    }
    match status {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => {
            let _ = writeln!(stderr, "curl failed: {}", e);
            1
        }
    }
}

pub fn cmd_get_command(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let t = args_raw.trim();
    if t.is_empty() {
        for &b in crate::builtins::BUILTIN_NAMES {
            let _ = writeln!(stdout, "Builtin  {}", b);
        }
        return 0;
    }
    if crate::builtins::is_builtin(t) {
        let _ = writeln!(stdout, "Builtin  {}", t);
        return 0;
    }
    if let Some(a) = state.aliases.get(&t.to_ascii_lowercase()) {
        let _ = writeln!(stdout, "Alias    {} -> {}", t, a);
        return 0;
    }
    bfs::cmd_where(t, state, stdout, stderr)
}

pub fn cmd_get_variable(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let name = args_raw.trim().trim_start_matches('$');
    if name.is_empty() {
        return bsys::cmd_set("", state, stdout, stderr);
    }
    bsys::cmd_set(name, state, stdout, stderr)
}

pub fn cmd_set_alias(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens: Vec<String> = tokenize_args(args_raw)
        .into_iter()
        .filter(|t| !t.eq_ignore_ascii_case("-name") && !t.eq_ignore_ascii_case("-value"))
        .collect();
    if tokens.len() < 2 {
        let _ = writeln!(stderr, "Set-Alias: requires name and value.");
        return 1;
    }
    bsys::cmd_doskey(&format!("{}={}", tokens[0], tokens[1..].join(" ")), state, stdout, stderr)
}

pub fn cmd_get_host(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "Name    : TermiFast");
    let _ = writeln!(stdout, "Version : {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(stdout, "Drive   : {}:", drive_letter_of(&state.cwd).unwrap_or('C'));
    0
}

pub fn cmd_get_service(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut c = Command::new("sc");
    let t = args_raw.trim();
    if t.is_empty() {
        c.args(["query", "type=", "service"]);
    } else {
        c.args(["query", t]);
    }
    match c.output() {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            let _ = stderr.write_all(&o.stderr);
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            1
        }
    }
}

pub fn cmd_irm(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut uri: Option<String> = None;
    let mut method: Option<String> = None;
    let mut body: Option<String> = None;
    let mut headers: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "-uri" {
            i += 1;
            uri = tokens.get(i).cloned();
        } else if low == "-method" {
            i += 1;
            method = tokens.get(i).cloned();
        } else if low == "-body" {
            i += 1;
            body = tokens.get(i).cloned();
        } else if low == "-headers" {
            i += 1;
            if let Some(h) = tokens.get(i) {
                headers.push(h.clone());
            }
        } else if low == "-usebasicparsing" || low == "-skipcertificatecheck" {
        } else if uri.is_none() && !tokens[i].starts_with('-') {
            uri = Some(tokens[i].clone());
        }
        i += 1;
    }
    let Some(url) = uri else {
        let _ = writeln!(stderr, "Invoke-RestMethod: missing URI.");
        return 1;
    };
    let mut c = Command::new("curl.exe");
    c.args(["-fsSL"]);
    if let Some(m) = method {
        c.args(["-X", &m.to_ascii_uppercase()]);
    }
    for h in headers {
        c.args(["-H", &h]);
    }
    if let Some(b) = body {
        c.args(["-d", &b]);
    }
    c.arg(&url);
    match c.output() {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            if !o.status.success() {
                let _ = stderr.write_all(&o.stderr);
            }
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "Invoke-RestMethod: {}", e);
            1
        }
    }
}

pub fn cmd_iex(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let script = if !args_raw.trim().is_empty() {
        let t = args_raw.trim();
        let unq = if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
            || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
        {
            &t[1..t.len() - 1]
        } else {
            t
        };
        unq.to_string()
    } else if let Some(d) = stdin_data {
        String::from_utf8_lossy(d).into_owned()
    } else {
        let mut s = String::new();
        let _ = io::stdin().read_to_string(&mut s);
        s
    };

    let trimmed = script.trim();
    if trimmed.is_empty() {
        return 0;
    }

    let looks_ps = trimmed.contains('$')
        || trimmed.contains("Invoke-")
        || trimmed.contains("New-Object")
        || trimmed.contains("Set-ExecutionPolicy")
        || trimmed.contains("[System.")
        || trimmed.contains("[Net.")
        || trimmed.contains("param(")
        || trimmed.contains("function ");

    if looks_ps {
        let ps_exe = if state.search_path_executable("pwsh").is_some() {
            "pwsh"
        } else {
            "powershell"
        };
        match Command::new(ps_exe)
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", trimmed])
            .current_dir(&state.cwd)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
        {
            Ok(s) => return s.code().unwrap_or(0),
            Err(e) => {
                let _ = writeln!(stderr, "Invoke-Expression: {}", e);
                return 1;
            }
        }
    }

    let mut rc = 0;
    for line in trimmed.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        rc = execute_line(l, state, false);
    }
    let _ = stdout.flush();
    rc
}

pub fn cmd_icm(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let t = args_raw.trim();
    let inner = if t.starts_with('{') && t.ends_with('}') && t.len() >= 2 {
        &t[1..t.len() - 1]
    } else {
        t
    };
    cmd_iex(inner, state, stdin_data, stdout, stderr)
}

pub fn cmd_where_object(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let text = read_stdin_text(stdin_data);
    let needle = args_raw
        .trim()
        .trim_matches('{')
        .trim_matches('}')
        .trim()
        .to_ascii_lowercase();
    for l in text.lines() {
        if needle.is_empty() || l.to_ascii_lowercase().contains(&needle) {
            let _ = writeln!(stdout, "{}", l);
        }
    }
    0
}

pub fn cmd_foreach_object(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let text = read_stdin_text(stdin_data);
    let body = args_raw
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim();
    let mut rc = 0;
    for l in text.lines() {
        let cmd = body.replace("$_", l).replace("$PSItem", l);
        rc = execute_line(&cmd, state, false);
    }
    rc
}

pub fn cmd_ps_passthrough(
    cmdlet: &str,
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let ps_exe = if state.search_path_executable("pwsh").is_some() {
        "pwsh"
    } else {
        "powershell"
    };
    let full = if args_raw.trim().is_empty() {
        cmdlet.to_string()
    } else {
        format!("{} {}", cmdlet, args_raw)
    };
    match Command::new(ps_exe)
        .args(["-NoProfile", "-Command", &full])
        .current_dir(&state.cwd)
        .output()
    {
        Ok(o) => {
            let _ = stdout.write_all(&o.stdout);
            let _ = stderr.write_all(&o.stderr);
            o.status.code().unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", cmdlet, e);
            1
        }
    }
}

fn read_stdin_text(stdin_data: Option<&[u8]>) -> String {
    if let Some(d) = stdin_data {
        String::from_utf8_lossy(d).into_owned()
    } else {
        let mut s = String::new();
        let _ = io::stdin().read_to_string(&mut s);
        s
    }
}
