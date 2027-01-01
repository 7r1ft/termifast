
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Command;

use crate::builtins::{fs as bfs, sys as bsys};
use crate::parser::tokenize_args;
use crate::state::{strip_verbatim_prefix, ShellState};
use crate::win32;

fn read_input(
    files: &[String],
    state: &ShellState,
    stdin_data: Option<&[u8]>,
    stderr: &mut dyn Write,
) -> Option<Vec<u8>> {
    if !files.is_empty() {
        let mut buf = Vec::new();
        for f in files {
            match fs::read(state.resolve_path(f)) {
                Ok(b) => buf.extend_from_slice(&b),
                Err(e) => {
                    let _ = writeln!(stderr, "{}: {}", f, e);
                    return None;
                }
            }
        }
        Some(buf)
    } else if let Some(d) = stdin_data {
        Some(d.to_vec())
    } else {
        let mut buf = Vec::new();
        let _ = io::stdin().read_to_end(&mut buf);
        Some(buf)
    }
}

pub fn cmd_uuid(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut count = 1usize;
    let mut upper = false;
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-u" || tokens[i] == "--upper" {
            upper = true;
        } else if tokens[i] == "-n" {
            i += 1;
            count = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
        } else if let Ok(n) = tokens[i].parse::<usize>() {
            count = n.max(1);
        }
        i += 1;
    }
    for _ in 0..count {
        let mut bytes = [0u8; 16];
        for chunk in bytes.chunks_mut(2) {
            let r = state.next_random();
            chunk[0] = (r & 0xFF) as u8;
            chunk[1] = ((r >> 8) & 0xFF) as u8;
        }
        bytes[6] = (bytes[6] & 0x0F) | 0x40;
        bytes[8] = (bytes[8] & 0x3F) | 0x80;
        let s = if upper {
            format!(
                "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
            )
        } else {
            format!(
                "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
            )
        };
        let _ = writeln!(stdout, "{}", s);
    }
    0
}

pub fn cmd_base64(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut decode = false;
    let mut files = Vec::new();
    for t in tokens {
        if t == "-d" || t == "--decode" {
            decode = true;
        } else {
            files.push(t);
        }
    }
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    if decode {
        match b64_decode(&data) {
            Ok(out) => {
                let _ = stdout.write_all(&out);
                0
            }
            Err(e) => {
                let _ = writeln!(stderr, "base64: {}", e);
                1
            }
        }
    } else {
        let _ = writeln!(stdout, "{}", b64_encode(&data));
        0
    }
}

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_CHARS[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_CHARS[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_CHARS[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_CHARS[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn b64_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn b64_decode(input: &[u8]) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = input
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return Err("invalid base64 length");
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let a = b64_val(chunk[0]).ok_or("invalid character")?;
        let b = b64_val(chunk[1]).ok_or("invalid character")?;
        let pad_c = chunk[2] == b'=';
        let pad_d = chunk[3] == b'=';
        let c = if pad_c { 0 } else { b64_val(chunk[2]).ok_or("invalid character")? };
        let d = if pad_d { 0 } else { b64_val(chunk[3]).ok_or("invalid character")? };
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((triple >> 16) & 0xFF) as u8);
        if !pad_c {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if !pad_d {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

pub fn cmd_seq(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let nums: Vec<i64> = tokenize_args(args_raw)
        .into_iter()
        .filter_map(|t| t.parse().ok())
        .collect();
    let (start, step, end) = match nums.as_slice() {
        [e] => (1, 1, *e),
        [s, e] => (*s, if *e >= *s { 1 } else { -1 }, *e),
        [s, st, e] => (*s, *st, *e),
        _ => {
            let _ = writeln!(stderr, "seq: usage: seq [FIRST [INCREMENT]] LAST");
            return 1;
        }
    };
    if step == 0 {
        return 1;
    }
    let mut cur = start;
    while (step > 0 && cur <= end) || (step < 0 && cur >= end) {
        let _ = writeln!(stdout, "{}", cur);
        cur += step;
    }
    0
}

pub fn cmd_cut(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut delim = "\t".to_string();
    let mut field = 1usize;
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-d" {
            i += 1;
            if let Some(d) = tokens.get(i) {
                delim = d.clone();
            }
        } else if let Some(d) = tokens[i].strip_prefix("-d") {
            delim = d.to_string();
        } else if tokens[i] == "-f" {
            i += 1;
            field = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(1);
        } else if let Some(f) = tokens[i].strip_prefix("-f") {
            field = f.parse().unwrap_or(1);
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let text = String::from_utf8_lossy(&data);
    let idx = field.saturating_sub(1);
    for l in text.lines() {
        let part = l.split(&delim).nth(idx).unwrap_or("");
        let _ = writeln!(stdout, "{}", part);
    }
    0
}

pub fn cmd_tr(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let delete = tokens.first().map(|s| s == "-d").unwrap_or(false);
    let args: Vec<String> = tokens.into_iter().filter(|t| t != "-d").collect();
    if args.is_empty() {
        let _ = writeln!(stderr, "tr: missing operand");
        return 1;
    }
    let Some(data) = read_input(&[], _state, stdin_data, stderr) else {
        return 1;
    };
    let text = String::from_utf8_lossy(&data);
    let s1: Vec<char> = args[0].chars().collect();
    let s2: Vec<char> = args.get(1).map(|s| s.chars().collect()).unwrap_or_default();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if let Some(pos) = s1.iter().position(|&x| x == c) {
            if !delete {
                if let Some(&rep) = s2.get(pos).or_else(|| s2.last()) {
                    out.push(rep);
                }
            }
        } else {
            out.push(c);
        }
    }
    let _ = write!(stdout, "{}", out);
    0
}

pub fn cmd_rev(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let files = tokenize_args(args_raw);
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let text = String::from_utf8_lossy(&data);
    for l in text.lines() {
        let r: String = l.chars().rev().collect();
        let _ = writeln!(stdout, "{}", r);
    }
    0
}

pub fn cmd_nl(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let files = tokenize_args(args_raw);
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let text = String::from_utf8_lossy(&data);
    for (i, l) in text.lines().enumerate() {
        let _ = writeln!(stdout, "{:>6}\t{}", i + 1, l);
    }
    0
}

pub fn cmd_tac(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let files = tokenize_args(args_raw);
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let text = String::from_utf8_lossy(&data);
    for l in text.lines().rev() {
        let _ = writeln!(stdout, "{}", l);
    }
    0
}

fn fmt_human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2}G", b / GB)
    } else if b >= MB {
        format!("{:.2}M", b / MB)
    } else if b >= KB {
        format!("{:.1}K", b / KB)
    } else {
        format!("{}B", bytes)
    }
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(rd) = fs::read_dir(path) {
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(m) = e.metadata() {
                if m.is_dir() {
                    total += dir_size(&p);
                } else {
                    total += m.len();
                }
            }
        }
    }
    total
}

pub fn cmd_du(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let target = tokens
        .into_iter()
        .find(|t| !t.starts_with('-'))
        .map(|t| state.resolve_path(&t))
        .unwrap_or_else(|| state.cwd.clone());
    let mut grand = 0u64;
    if target.is_file() {
        let sz = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        let _ = writeln!(stdout, "{:>8}  {}", fmt_human_size(sz), target.to_string_lossy());
        return 0;
    }
    if let Ok(rd) = fs::read_dir(&target) {
        let mut items = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            let sz = if p.is_dir() {
                dir_size(&p)
            } else {
                e.metadata().map(|m| m.len()).unwrap_or(0)
            };
            grand += sz;
            items.push((sz, e.file_name().to_string_lossy().into_owned()));
        }
        items.sort_by(|a, b| b.0.cmp(&a.0));
        for (sz, name) in items {
            let _ = writeln!(stdout, "{:>8}  {}", fmt_human_size(sz), name);
        }
    }
    let _ = writeln!(stdout, "{:>8}  TOTAL", fmt_human_size(grand));
    0
}

pub fn cmd_df(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{:<6} {:>10} {:>10} {:>10} {:>6}  {}", "Drive", "Size", "Used", "Avail", "Use%", "Label");
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        if let Some((free, total)) = win32::get_disk_free_space(&root) {
            let used = total.saturating_sub(free);
            let pct = if total > 0 { (used * 100) / total } else { 0 };
            let label = win32::get_volume_info(&root).map(|(l, _, _)| l).unwrap_or_default();
            let _ = writeln!(
                stdout,
                "{:<6} {:>10} {:>10} {:>10} {:>5}%  {}",
                format!("{}:", letter as char),
                fmt_human_size(total),
                fmt_human_size(used),
                fmt_human_size(free),
                pct,
                label
            );
        }
    }
    0
}

pub fn cmd_stat(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "stat: missing file operand");
        return 1;
    }
    for t in tokens {
        let p = state.resolve_path(&t);
        match fs::metadata(&p) {
            Ok(m) => {
                let kind = if m.is_dir() {
                    "Directory"
                } else if m.is_file() {
                    "File"
                } else {
                    "Other"
                };
                let attr = win32::get_file_attributes(&p).unwrap_or(0);
                let _ = writeln!(stdout, "  Path: {}", strip_verbatim_prefix(p).to_string_lossy());
                let _ = writeln!(stdout, "  Type: {}", kind);
                let _ = writeln!(stdout, "  Size: {} bytes ({})", m.len(), fmt_human_size(m.len()));
                let _ = writeln!(
                    stdout,
                    "  Attr: {}{}{}{}",
                    if (attr & win32::FILE_ATTRIBUTE_ARCHIVE) != 0 { 'A' } else { '-' },
                    if (attr & win32::FILE_ATTRIBUTE_SYSTEM) != 0 { 'S' } else { '-' },
                    if (attr & win32::FILE_ATTRIBUTE_HIDDEN) != 0 { 'H' } else { '-' },
                    if (attr & win32::FILE_ATTRIBUTE_READONLY) != 0 { 'R' } else { '-' },
                );
            }
            Err(e) => {
                let _ = writeln!(stderr, "stat: {}: {}", t, e);
                return 1;
            }
        }
    }
    0
}

pub fn cmd_basename(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "basename: missing operand");
        return 1;
    }
    let name = Path::new(&tokens[0])
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let trimmed = if let Some(suf) = tokens.get(1) {
        name.strip_suffix(suf.as_str()).unwrap_or(&name).to_string()
    } else {
        name
    };
    let _ = writeln!(stdout, "{}", trimmed);
    0
}

pub fn cmd_dirname(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "dirname: missing operand");
        return 1;
    }
    let parent = Path::new(&tokens[0])
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string());
    let _ = writeln!(stdout, "{}", if parent.is_empty() { "." } else { &parent });
    0
}

pub fn cmd_readlink(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let Some(t) = tokens.into_iter().find(|x| !x.starts_with('-')) else {
        let _ = writeln!(stderr, "readlink: missing operand");
        return 1;
    };
    let p = state.resolve_path(&t);
    match fs::read_link(&p).or_else(|_| fs::canonicalize(&p)) {
        Ok(target) => {
            let _ = writeln!(stdout, "{}", strip_verbatim_prefix(target).to_string_lossy());
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "readlink: {}", e);
            1
        }
    }
}

pub fn cmd_ln(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let sym = tokens.iter().any(|t| t == "-s" || t == "--symbolic");
    let pos: Vec<String> = tokens.into_iter().filter(|t| !t.starts_with('-')).collect();
    if pos.len() != 2 {
        let _ = writeln!(stderr, "ln: usage: ln [-s] TARGET LINK");
        return 1;
    }
    if sym {
        let target_p = state.resolve_path(&pos[0]);
        let flag = if target_p.is_dir() { "/d " } else { "" };
        bfs::cmd_mklink(&format!("{}\"{}\" \"{}\"", flag, pos[1], pos[0]), state, stdout, stderr)
    } else {
        bfs::cmd_mklink(&format!("/h \"{}\" \"{}\"", pos[1], pos[0]), state, stdout, stderr)
    }
}

pub fn cmd_cmp(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.len() != 2 {
        let _ = writeln!(stderr, "cmp: usage: cmp FILE1 FILE2");
        return 2;
    }
    let (b1, b2) = match (fs::read(state.resolve_path(&tokens[0])), fs::read(state.resolve_path(&tokens[1]))) {
        (Ok(a), Ok(b)) => (a, b),
        _ => {
            let _ = writeln!(stderr, "cmp: cannot open file");
            return 2;
        }
    };
    let min_l = b1.len().min(b2.len());
    for i in 0..min_l {
        if b1[i] != b2[i] {
            let _ = writeln!(stdout, "{} {} differ: byte {}", tokens[0], tokens[1], i + 1);
            return 1;
        }
    }
    if b1.len() != b2.len() {
        let _ = writeln!(stdout, "cmp: EOF on shorter file");
        return 1;
    }
    0
}

pub fn cmd_strings(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut min_len = 4usize;
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-n" {
            i += 1;
            min_len = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(4);
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let mut cur = Vec::new();
    for &b in &data {
        if (0x20..=0x7E).contains(&b) {
            cur.push(b);
        } else {
            if cur.len() >= min_len {
                let _ = writeln!(stdout, "{}", String::from_utf8_lossy(&cur));
            }
            cur.clear();
        }
    }
    if cur.len() >= min_len {
        let _ = writeln!(stdout, "{}", String::from_utf8_lossy(&cur));
    }
    0
}

pub fn cmd_xxd(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut limit: Option<usize> = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-l" {
            i += 1;
            limit = tokens.get(i).and_then(|s| s.parse().ok());
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    let Some(data) = read_input(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let slice = match limit {
        Some(l) => &data[..data.len().min(l)],
        None => &data,
    };
    for (idx, chunk) in slice.chunks(16).enumerate() {
        let _ = write!(stdout, "{:08x}: ", idx * 16);
        for j in 0..16 {
            if j < chunk.len() {
                let _ = write!(stdout, "{:02x}", chunk[j]);
            } else {
                let _ = write!(stdout, "  ");
            }
            if j % 2 == 1 {
                let _ = write!(stdout, " ");
            }
        }
        let _ = write!(stdout, " ");
        for &b in chunk {
            let c = if (0x20..=0x7E).contains(&b) { b as char } else { '.' };
            let _ = write!(stdout, "{}", c);
        }
        let _ = writeln!(stdout);
    }
    0
}

pub fn cmd_cal(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let lt = win32::local_time();
    let months = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    let days_in_month = |y: u16, m: u16| -> u16 {
        match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                    29
                } else {
                    28
                }
            }
            _ => 30,
        }
    };
    let t = [0i32, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = lt.year as i32;
    let m = lt.month as usize;
    if m < 3 {
        y -= 1;
    }
    let first_dow = ((y + y / 4 - y / 100 + y / 400 + t[m - 1] + 1) % 7) as usize;
    let dim = days_in_month(lt.year, lt.month);
    let title = format!("{} {}", months[(lt.month - 1) as usize], lt.year);
    let _ = writeln!(stdout, "{:^20}", title);
    let _ = writeln!(stdout, "Su Mo Tu We Th Fr Sa");
    for _ in 0..first_dow {
        let _ = write!(stdout, "   ");
    }
    let mut col = first_dow;
    for d in 1..=dim {
        if d == lt.day {
            let _ = write!(stdout, "\x1b[7m{:>2}\x1b[0m ", d);
        } else {
            let _ = write!(stdout, "{:>2} ", d);
        }
        col += 1;
        if col == 7 {
            let _ = writeln!(stdout);
            col = 0;
        }
    }
    if col != 0 {
        let _ = writeln!(stdout);
    }
    0
}

pub fn cmd_calc(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let expr = args_raw.trim();
    if expr.is_empty() {
        let _ = writeln!(stderr, "calc: usage: calc <expression>  (supports PEMDAS, (), ^, **, *, /, %, +, -)");
        return 1;
    }

    let (assign_var, eval_expr) = if let Some(eq) = expr.find('=') {
        let lhs = expr[..eq].trim();
        let rhs = expr[eq + 1..].trim();
        if !lhs.is_empty()
            && expr.as_bytes().get(eq + 1) != Some(&b'=')
            && lhs.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            (Some(lhs.to_string()), rhs)
        } else {
            (None, expr)
        }
    } else {
        (None, expr)
    };

    let mut parser = PemdasParser {
        bytes: eval_expr.as_bytes(),
        pos: 0,
        state,
    };
    match parser.parse_expr() {
        Ok(val) => {
            parser.skip_ws();
            if parser.pos < parser.bytes.len() {
                let _ = writeln!(stderr, "calc: unexpected token near '{}'", &eval_expr[parser.pos..]);
                return 1;
            }
            let formatted = format_calc_number(val);
            if let Some(var) = assign_var {
                state.set_env(&var, formatted.clone());
            }
            let _ = writeln!(stdout, "{}", formatted);
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "calc: {}", e);
            1
        }
    }
}

fn format_calc_number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v.is_sign_positive() { "Infinity" } else { "-Infinity" }.to_string();
    }
    if v.abs() < 1e15 && (v - v.round()).abs() < 1e-12 {
        return format!("{}", v.round() as i64);
    }
    let s = format!("{:.10}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

struct PemdasParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    state: &'a mut ShellState,
}

impl<'a> PemdasParser<'a> {
    #[inline]
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    #[inline]
    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Result<f64, &'static str> {
        let mut left = self.parse_mul_div()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    left += self.parse_mul_div()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    left -= self.parse_mul_div()?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_mul_div(&mut self) -> Result<f64, &'static str> {
        let mut left = self.parse_pow()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    if self.bytes.get(self.pos + 1) == Some(&b'*') {
                        break;
                    }
                    self.pos += 1;
                    left *= self.parse_pow()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let r = self.parse_pow()?;
                    if r == 0.0 {
                        return Err("division by zero");
                    }
                    left /= r;
                }
                Some(b'%') => {
                    self.pos += 1;
                    let r = self.parse_pow()?;
                    if r == 0.0 {
                        return Err("modulo by zero");
                    }
                    left %= r;
                }
                Some(b'(') => {
                    left *= self.parse_pow()?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_pow(&mut self) -> Result<f64, &'static str> {
        let base = self.parse_unary()?;
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'^') {
            self.pos += 1;
            let exp = self.parse_pow()?;
            Ok(base.powf(exp))
        } else if self.bytes.get(self.pos) == Some(&b'*')
            && self.bytes.get(self.pos + 1) == Some(&b'*')
        {
            self.pos += 2;
            let exp = self.parse_pow()?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> Result<f64, &'static str> {
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<f64, &'static str> {
        self.skip_ws();
        let Some(&ch) = self.bytes.get(self.pos) else {
            return Err("unexpected end of expression");
        };
        if ch == b'(' {
            self.pos += 1;
            let val = self.parse_expr()?;
            if self.peek() != Some(b')') {
                return Err("missing closing parenthesis ')'");
            }
            self.pos += 1;
            return Ok(val);
        }
        if ch.is_ascii_digit() || ch == b'.' {
            let start = self.pos;
            let mut seen_dot = false;
            while self.pos < self.bytes.len() {
                let b = self.bytes[self.pos];
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else if b == b'.' && !seen_dot {
                    seen_dot = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "invalid number")?;
            return s.parse::<f64>().map_err(|_| "invalid number");
        }
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = self.pos;
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
            {
                self.pos += 1;
            }
            let name = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
            if name.eq_ignore_ascii_case("pi") {
                return Ok(std::f64::consts::PI);
            }
            if name.eq_ignore_ascii_case("e") {
                return Ok(std::f64::consts::E);
            }
            return Ok(self
                .state
                .get_env(name)
                .and_then(|v| v.trim().parse::<f64>().ok())
                .unwrap_or(0.0));
        }
        Err("invalid syntax in expression")
    }
}

pub fn cmd_clear_autocomplete(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    state.clear_autocomplete();
    let _ = writeln!(stdout, "Autocomplete history and command cache cleared.");
    0
}

pub fn cmd_updater(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let current = env!("CARGO_PKG_VERSION");
    let _ = writeln!(stdout, "TermiFast Updater");
    let _ = writeln!(stdout, "Current version: v{}", current);
    let _ = writeln!(stdout, "Checking https://github.com/7r1ft/termifast/releases ...");

    let out = Command::new("curl.exe")
        .args([
            "-fsSL",
            "-m",
            "8",
            "-H",
            "User-Agent: TermiFast-Updater",
            "https://api.github.com/repos/7r1ft/termifast/releases/latest",
        ])
        .output();

    match out {
        Ok(o) if o.status.success() => {
            let body = String::from_utf8_lossy(&o.stdout);
            let latest_tag = body
                .split("\"tag_name\"")
                .nth(1)
                .and_then(|s| s.split('"').nth(1))
                .unwrap_or("")
                .trim();
            if latest_tag.is_empty() {
                let _ = writeln!(stderr, "[WARN] Could not parse latest release version.");
                return 1;
            }
            let latest_clean = latest_tag.trim_start_matches('v');
            if latest_clean == current {
                let _ = writeln!(stdout, "[OK] You are up to date ({})!", latest_tag);
            } else {
                let _ = writeln!(stdout, "[UPDATE] New version available: {} (you have v{})", latest_tag, current);
                let _ = writeln!(stdout, "Download: https://github.com/7r1ft/termifast/releases/tag/{}", latest_tag);
            }
            0
        }
        Ok(_) => {
            let _ = writeln!(stderr, "[ERROR] Failed to reach GitHub Releases API.");
            1
        }
        Err(e) => {
            let _ = writeln!(stderr, "[ERROR] Could not run curl.exe: {}", e);
            1
        }
    }
}

pub fn cmd_settings(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let action = tokens.first().map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "list".to_string());

    match action.as_str() {
        "list" | "show" => {
            let c = &state.config;
            let _ = writeln!(stdout, "TermiFast Settings  (use: settings set <key> <value>)\n");
            let _ = writeln!(stdout, "  {:<18} {}", "prompt", c.prompt);
            let _ = writeln!(stdout, "  {:<18} {}", "max_history", c.max_history);
            let _ = writeln!(stdout, "  {:<18} {}", "autosuggest", c.autosuggest);
            let _ = writeln!(stdout, "  {:<18} {}", "persist_history", c.persist_history);
            let _ = writeln!(stdout, "  {:<18} {}", "color", c.color);
            let _ = writeln!(stdout, "  {:<18} {}", "console_color", c.console_color);
            let _ = writeln!(stdout, "  {:<18} {}", "dir_color", c.dir_color);
            let _ = writeln!(stdout, "  {:<18} {}", "title", c.title);
            let _ = writeln!(stdout, "  {:<18} {}", "startup_banner", c.startup_banner);
            if let Some(p) = crate::config::AppConfig::config_path() {
                let _ = writeln!(stdout, "\nConfig file: {}", p.to_string_lossy());
            }
            if let Some(p) = crate::config::AppConfig::cache_dir() {
                let _ = writeln!(stdout, "Cache dir:   {}", p.to_string_lossy());
            }
            if let Some(p) = crate::config::AppConfig::bin_dir() {
                let _ = writeln!(stdout, "Custom bin:  {}", p.to_string_lossy());
            }
            0
        }
        "path" => {
            if let Some(p) = crate::config::AppConfig::config_path() {
                let _ = writeln!(stdout, "{}", p.to_string_lossy());
            }
            0
        }
        "reset" => {
            state.config = crate::config::AppConfig::default();
            state.prompt = state.config.prompt.clone();
            state.title = state.config.title.clone();
            state.console_ansi.clear();
            let _ = win32::set_console_color_attr(0x07);
            let _ = state.config.save();
            let _ = writeln!(stdout, "Settings reset to defaults.");
            0
        }
        "get" => {
            let Some(key) = tokens.get(1) else {
                let _ = writeln!(stderr, "Usage: settings get <key>");
                return 1;
            };
            let c = &state.config;
            let val = match key.to_ascii_lowercase().as_str() {
                "prompt" => Some(c.prompt.clone()),
                "max_history" => Some(c.max_history.to_string()),
                "autosuggest" => Some(c.autosuggest.to_string()),
                "persist_history" => Some(c.persist_history.to_string()),
                "color" => Some(c.color.to_string()),
                "console_color" => Some(c.console_color.clone()),
                "dir_color" => Some(c.dir_color.clone()),
                "title" => Some(c.title.clone()),
                "startup_banner" => Some(c.startup_banner.to_string()),
                _ => None,
            };
            match val {
                Some(v) => {
                    let _ = writeln!(stdout, "{}", v);
                    0
                }
                None => {
                    let _ = writeln!(stderr, "Unknown setting '{}'.", key);
                    1
                }
            }
        }
        "set" => {
            if tokens.len() < 3 {
                let _ = writeln!(stderr, "Usage: settings set <key> <value>");
                return 1;
            }
            let key = tokens[1].to_ascii_lowercase();
            let val = tokens[2..].join(" ");
            match key.as_str() {
                "prompt" => {
                    state.config.prompt = val.clone();
                    state.prompt = val.clone();
                }
                "max_history" => match val.parse::<usize>() {
                    Ok(n) => state.config.max_history = n.max(10).min(100_000),
                    Err(_) => {
                        let _ = writeln!(stderr, "max_history must be a number.");
                        return 1;
                    }
                },
                "autosuggest" => state.config.autosuggest = crate::config::parse_bool(&val),
                "persist_history" => state.config.persist_history = crate::config::parse_bool(&val),
                "color" => {
                    let on = crate::config::parse_bool(&val);
                    state.config.color = on;
                    state.color_enabled = on;
                }
                "console_color" => {
                    if val.eq_ignore_ascii_case("default") || val.eq_ignore_ascii_case("reset") {
                        state.config.console_color = "default".to_string();
                        state.console_ansi.clear();
                        let _ = win32::set_console_color_attr(0x07);
                    } else if let Some((attr, ansi)) = crate::config::hex_pair_to_ansi(&val) {
                        state.config.console_color = val.to_ascii_uppercase();
                        state.console_ansi = ansi.clone();
                        let _ = win32::set_console_color_attr(attr);
                        if state.color_enabled {
                            let _ = write!(stdout, "{}", ansi);
                        }
                    } else {
                        let _ = writeln!(stderr, "Invalid console_color (use hex like 0A or 'default').");
                        return 1;
                    }
                }
                "dir_color" => {
                    state.config.dir_color = val.to_ascii_lowercase();
                }
                "title" => {
                    state.config.title = val.clone();
                    state.title = val.clone();
                    win32::set_console_title(&val);
                }
                "startup_banner" => state.config.startup_banner = crate::config::parse_bool(&val),
                _ => {
                    let _ = writeln!(stderr, "Unknown setting '{}'. Run 'settings' to list keys.", key);
                    return 1;
                }
            }
            let _ = state.config.save();
            let _ = writeln!(stdout, "Saved: {} = {}", key, val);
            0
        }
        _ => {
            let _ = writeln!(stderr, "Usage: settings [list | get <key> | set <key> <val> | reset | path]");
            1
        }
    }
}

pub fn cmd_properties(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    if !args_raw.trim().is_empty() {
        return cmd_settings(args_raw, state, stdout, stderr);
    }
    let (cols, rows) = win32::console_size();
    let cp = win32::get_output_cp();
    let _ = writeln!(stdout, "+----------------------------------------------+");
    let _ = writeln!(stdout, "| TermiFast Properties  (v{})               |", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(stdout, "+----------------------------------------------+");
    let _ = writeln!(stdout, "  Console Size     {}x{}", cols, rows);
    let _ = writeln!(stdout, "  Code Page        {}", cp);
    let _ = writeln!(stdout, "  Working Dir      {}", state.cwd_display());
    let _ = writeln!(stdout, "  Title            {}", state.config.title);
    let _ = writeln!(stdout, "  Prompt           {}", state.config.prompt);
    let _ = writeln!(stdout, "  Console Color    {}  (change: color 0A)", state.config.console_color);
    let _ = writeln!(stdout, "  Dir Color        {}  (blue|default|cyan|green|...)", state.config.dir_color);
    let _ = writeln!(stdout, "  Colors Enabled   {}", state.config.color);
    let _ = writeln!(stdout, "  Autosuggest      {}", state.config.autosuggest);
    let _ = writeln!(stdout, "  Persist History  {}  (max {})", state.config.persist_history, state.config.max_history);
    let _ = writeln!(stdout, "  Startup Banner   {}", state.config.startup_banner);
    if let Some(p) = crate::config::AppConfig::config_path() {
        let _ = writeln!(stdout, "  Config File      {}", p.to_string_lossy());
    }
    let _ = writeln!(stdout, "+----------------------------------------------+");
    let _ = writeln!(stdout, "Edit with: properties set <key> <value>");
    0
}

pub fn cmd_export(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    bsys::cmd_set(args_raw, state, stdout, stderr)
}

pub fn cmd_unset(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    for tok in tokenize_args(args_raw) {
        state.remove_env(&tok);
    }
    0
}

pub fn cmd_alias(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    if args_raw.trim().is_empty() {
        return bsys::cmd_doskey("/macros", state, stdout, stderr);
    }
    bsys::cmd_doskey(args_raw, state, stdout, stderr)
}

pub fn cmd_yes(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut count = 10usize;
    let mut text = "y".to_string();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-n" {
            i += 1;
            count = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(10);
        } else {
            text = tokens[i].clone();
        }
        i += 1;
    }
    for _ in 0..count {
        let _ = writeln!(stdout, "{}", text);
    }
    0
}

pub fn cmd_open(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let target = args_raw.trim().trim_matches('"');
    let actual = if target.is_empty() {
        state.cwd_display()
    } else if target.contains("://") {
        target.to_string()
    } else {
        state.resolve_path(target).to_string_lossy().into_owned()
    };
    match Command::new("cmd").args(["/c", "start", "", &actual]).spawn() {
        Ok(_) => 0,
        Err(e) => {
            let _ = writeln!(stderr, "open: {}", e);
            1
        }
    }
}

pub fn cmd_wc_file(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let Some(t) = tokens.first() else {
        let _ = writeln!(stderr, "size: missing file");
        return 1;
    };
    match File::open(state.resolve_path(t)).and_then(|f| f.metadata()) {
        Ok(m) => {
            let _ = writeln!(stdout, "{} bytes ({})", m.len(), fmt_human_size(m.len()));
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "size: {}", e);
            1
        }
    }
}
