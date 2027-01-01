
use std::fs;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::executor::execute_line;
use crate::parser::tokenize_args;
use crate::state::ShellState;
use crate::win32;

fn read_text(
    files: &[String],
    state: &ShellState,
    stdin_data: Option<&[u8]>,
    stderr: &mut dyn Write,
) -> Option<String> {
    if !files.is_empty() {
        let mut s = String::new();
        for f in files {
            match fs::read_to_string(state.resolve_path(f)) {
                Ok(c) => s.push_str(&c),
                Err(e) => {
                    let _ = writeln!(stderr, "{}: {}", f, e);
                    return None;
                }
            }
        }
        Some(s)
    } else if let Some(d) = stdin_data {
        Some(String::from_utf8_lossy(d).into_owned())
    } else {
        let mut s = String::new();
        let _ = io::stdin().read_to_string(&mut s);
        Some(s)
    }
}

pub fn cmd_uname(args: &str, _state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let (_, _, build) = win32::os_info();
    let (_, _, arch) = win32::cpu_info();
    let host = win32::computer_name();
    if args.contains("-a") {
        let _ = writeln!(stdout, "Windows {} {} TermiFast/{} {}", host, build, env!("CARGO_PKG_VERSION"), arch);
    } else if args.contains("-r") {
        let _ = writeln!(stdout, "{}", build);
    } else if args.contains("-m") {
        let _ = writeln!(stdout, "{}", arch);
    } else if args.contains("-n") {
        let _ = writeln!(stdout, "{}", host);
    } else {
        let _ = writeln!(stdout, "Windows");
    }
    0
}

pub fn cmd_nproc(_args: &str, _state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let (_, cores, _) = win32::cpu_info();
    let _ = writeln!(stdout, "{}", cores);
    0
}

pub fn cmd_arch(_args: &str, _state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let (_, _, arch) = win32::cpu_info();
    let _ = writeln!(stdout, "{}", arch);
    0
}

pub fn cmd_id(_args: &str, state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let user = state.get_env("USERNAME").unwrap_or_else(|| "user".into());
    let domain = state.get_env("USERDOMAIN").unwrap_or_else(win32::computer_name);
    let _ = writeln!(stdout, "uid=1000({}) gid=1000({}) groups={}", user, user, domain);
    0
}

pub fn cmd_free(args: &str, _state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let Some((used, total, pct)) = win32::memory_info() else { return 1; };
    let free = total.saturating_sub(used);
    if args.contains("-h") {
        let _ = writeln!(stdout, "              total        used        free   use%");
        let _ = writeln!(
            stdout,
            "Mem:      {:>7.2}Gi   {:>7.2}Gi   {:>7.2}Gi   {:>3}%",
            total as f64 / 1073741824.0,
            used as f64 / 1073741824.0,
            free as f64 / 1073741824.0,
            pct
        );
    } else {
        let _ = writeln!(stdout, "              total        used        free");
        let _ = writeln!(stdout, "Mem:      {:>9}   {:>9}   {:>9}", total / 1048576, used / 1048576, free / 1048576);
    }
    0
}

pub fn cmd_lscpu(_args: &str, _state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let (name, cores, arch) = win32::cpu_info();
    let _ = writeln!(stdout, "Architecture:        {}", arch);
    let _ = writeln!(stdout, "CPU(s):              {}", cores);
    let _ = writeln!(stdout, "Model name:          {}", name);
    0
}

pub fn cmd_sed(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let Some(script) = tokens.first() else {
        let _ = writeln!(stderr, "sed: usage: sed 's/old/new/[g]' [file]");
        return 1;
    };
    let rest = &tokens[1..];
    let parts: Vec<&str> = script.split('/').collect();
    if parts.len() < 3 || parts[0] != "s" {
        let _ = writeln!(stderr, "sed: unsupported expression (use s/old/new/[g])");
        return 1;
    }
    let old = parts[1];
    let new = parts[2];
    let global = parts.get(3).map(|f| f.contains('g')).unwrap_or(false);
    let Some(text) = read_text(rest, state, stdin_data, stderr) else { return 1; };
    for line in text.lines() {
        let out = if global {
            line.replace(old, new)
        } else {
            line.replacen(old, new, 1)
        };
        let _ = writeln!(stdout, "{}", out);
    }
    0
}

pub fn cmd_awk(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let Some(prog) = tokens.first() else {
        let _ = writeln!(stderr, "awk: usage: awk '{{print $1}}' [file]");
        return 1;
    };
    let field_idx: Option<usize> = prog
        .split('$')
        .nth(1)
        .and_then(|s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok());
    let Some(text) = read_text(&tokens[1..], state, stdin_data, stderr) else { return 1; };
    for line in text.lines() {
        match field_idx {
            Some(0) | None => { let _ = writeln!(stdout, "{}", line); }
            Some(n) => {
                let val = line.split_whitespace().nth(n - 1).unwrap_or("");
                let _ = writeln!(stdout, "{}", val);
            }
        }
    }
    0
}

pub fn cmd_fold(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut width = 80usize;
    let mut files = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "-w" {
            i += 1;
            width = tokens.get(i).and_then(|s| s.parse().ok()).unwrap_or(80).max(1);
        } else {
            files.push(tokens[i].clone());
        }
        i += 1;
    }
    let Some(text) = read_text(&files, state, stdin_data, stderr) else { return 1; };
    for line in text.lines() {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            let _ = writeln!(stdout);
        } else {
            for chunk in chars.chunks(width) {
                let s: String = chunk.iter().collect();
                let _ = writeln!(stdout, "{}", s);
            }
        }
    }
    0
}

pub fn cmd_expand(args: &str, state: &mut ShellState, stdin_data: Option<&[u8]>, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let files = tokenize_args(args);
    let Some(text) = read_text(&files, state, stdin_data, stderr) else { return 1; };
    let _ = write!(stdout, "{}", text.replace('\t', "    "));
    0
}

pub fn cmd_unexpand(args: &str, state: &mut ShellState, stdin_data: Option<&[u8]>, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let files = tokenize_args(args);
    let Some(text) = read_text(&files, state, stdin_data, stderr) else { return 1; };
    let _ = write!(stdout, "{}", text.replace("    ", "\t"));
    0
}

pub fn cmd_shuf(args: &str, state: &mut ShellState, stdin_data: Option<&[u8]>, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let files = tokenize_args(args);
    let Some(text) = read_text(&files, state, stdin_data, stderr) else { return 1; };
    let mut lines: Vec<&str> = text.lines().collect();
    for i in (1..lines.len()).rev() {
        let j = (state.next_random() as usize) % (i + 1);
        lines.swap(i, j);
    }
    for l in lines {
        let _ = writeln!(stdout, "{}", l);
    }
    0
}

pub fn cmd_transform(
    mode: &str,
    args: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let files: Vec<String> = tokenize_args(args);
    let inline = if files.is_empty() && stdin_data.is_none() && !args.trim().is_empty() {
        Some(args.trim().to_string())
    } else {
        None
    };
    let text = match inline {
        Some(s) => s,
        None => {
            let Some(t) = read_text(&files, state, stdin_data, stderr) else { return 1; };
            t
        }
    };
    match mode {
        "upper" => { let _ = writeln!(stdout, "{}", text.to_uppercase()); }
        "lower" => { let _ = writeln!(stdout, "{}", text.to_lowercase()); }
        "trim" => { for l in text.lines() { let _ = writeln!(stdout, "{}", l.trim()); } }
        "squeeze" => {
            for l in text.lines() {
                let s = l.split_whitespace().collect::<Vec<_>>().join(" ");
                let _ = writeln!(stdout, "{}", s);
            }
        }
        "titlecase" => {
            for l in text.lines() {
                let out = l.split_whitespace().map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        Some(f) => format!("{}{}", f.to_uppercase(), c.as_str().to_lowercase()),
                        None => String::new(),
                    }
                }).collect::<Vec<_>>().join(" ");
                let _ = writeln!(stdout, "{}", out);
            }
        }
        "dedup" => {
            let mut seen = std::collections::HashSet::new();
            for l in text.lines() {
                if seen.insert(l) { let _ = writeln!(stdout, "{}", l); }
            }
        }
        "lines" => { let _ = writeln!(stdout, "{}", text.lines().count()); }
        "words" => { let _ = writeln!(stdout, "{}", text.split_whitespace().count()); }
        "chars" => { let _ = writeln!(stdout, "{}", text.chars().count()); }
        "rot13" => {
            let out: String = text.chars().map(|c| match c {
                'a'..='m' | 'A'..='M' => ((c as u8) + 13) as char,
                'n'..='z' | 'N'..='Z' => ((c as u8) - 13) as char,
                other => other,
            }).collect();
            let _ = writeln!(stdout, "{}", out);
        }
        "urlencode" => {
            let mut out = String::with_capacity(text.len() * 2);
            for b in text.trim_end().bytes() {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    out.push(b as char);
                } else {
                    out.push_str(&format!("%{:02X}", b));
                }
            }
            let _ = writeln!(stdout, "{}", out);
        }
        "hex" => {
            for b in text.bytes() { let _ = write!(stdout, "{:02x}", b); }
            let _ = writeln!(stdout);
        }
        "unhex" => {
            let clean: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
            for pair in clean.chunks(2) {
                if pair.len() == 2 {
                    if let Ok(s) = std::str::from_utf8(pair) {
                        if let Ok(v) = u8::from_str_radix(s, 16) {
                            let _ = stdout.write_all(&[v]);
                        }
                    }
                }
            }
            let _ = writeln!(stdout);
        }
        "strip-ansi" => {
            let mut out = String::with_capacity(text.len());
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\x1b' && chars.peek() == Some(&'[') {
                    chars.next();
                    while let Some(nc) = chars.next() {
                        if nc.is_ascii_alphabetic() { break; }
                    }
                } else {
                    out.push(c);
                }
            }
            let _ = write!(stdout, "{}", out);
        }
        "fnv1a" => {
            let mut h: u64 = 0xcbf29ce484222325;
            for b in text.bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            let _ = writeln!(stdout, "{:016x}", h);
        }
        "crc32" => {
            let mut crc: u32 = 0xFFFF_FFFF;
            for b in text.bytes() {
                crc ^= b as u32;
                for _ in 0..8 {
                    crc = if (crc & 1) != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
                }
            }
            let _ = writeln!(stdout, "{:08x}", !crc);
        }
        _ => {}
    }
    0
}

pub fn cmd_base_fmt(mode: &str, args: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let n: i64 = match args.trim().parse() {
        Ok(v) => v,
        Err(_) => {
            let _ = writeln!(stderr, "{}: expected integer", mode);
            return 1;
        }
    };
    match mode {
        "bin" => { let _ = writeln!(stdout, "{:b}", n); }
        "oct" => { let _ = writeln!(stdout, "{:o}", n); }
        "charcode" => {
            for c in args.trim().chars() { let _ = write!(stdout, "{} ", c as u32); }
            let _ = writeln!(stdout);
        }
        "chr" => {
            if let Some(c) = char::from_u32(n as u32) {
                let _ = writeln!(stdout, "{}", c);
            }
        }
        _ => {}
    }
    0
}

pub fn cmd_math_extra(mode: &str, args: &str, state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let toks = tokenize_args(args);
    match mode {
        "isprime" => {
            let n: u64 = toks.first().and_then(|s| s.parse().ok()).unwrap_or(0);
            let prime = n >= 2 && (2..=((n as f64).sqrt() as u64)).all(|d| n % d != 0);
            let _ = writeln!(stdout, "{}", if prime { "true" } else { "false" });
            if prime { 0 } else { 1 }
        }
        "factor" => {
            let mut n: u64 = match toks.first().and_then(|s| s.parse().ok()) {
                Some(v) if v >= 2 => v,
                _ => { let _ = writeln!(stderr, "factor: provide integer >= 2"); return 1; }
            };
            let mut d = 2u64;
            let mut out = Vec::new();
            while d * d <= n {
                while n % d == 0 { out.push(d.to_string()); n /= d; }
                d += 1;
            }
            if n > 1 { out.push(n.to_string()); }
            let _ = writeln!(stdout, "{}", out.join(" "));
            0
        }
        "fib" => {
            let count: usize = toks.first().and_then(|s| s.parse().ok()).unwrap_or(10).min(90);
            let (mut a, mut b) = (0u64, 1u64);
            for _ in 0..count {
                let _ = write!(stdout, "{} ", a);
                let next = a.saturating_add(b);
                a = b;
                b = next;
            }
            let _ = writeln!(stdout);
            0
        }
        "gcd" => {
            let (mut a, mut b): (u64, u64) = match (
                toks.first().and_then(|s| s.parse().ok()),
                toks.get(1).and_then(|s| s.parse().ok()),
            ) {
                (Some(x), Some(y)) => (x, y),
                _ => { let _ = writeln!(stderr, "gcd: usage: gcd <a> <b>"); return 1; }
            };
            while b != 0 { let t = b; b = a % b; a = t; }
            let _ = writeln!(stdout, "{}", a);
            0
        }
        "lcm" => {
            let (a, b): (u64, u64) = match (
                toks.first().and_then(|s| s.parse().ok()),
                toks.get(1).and_then(|s| s.parse().ok()),
            ) {
                (Some(x), Some(y)) => (x, y),
                _ => { let _ = writeln!(stderr, "lcm: usage: lcm <a> <b>"); return 1; }
            };
            let (mut x, mut y) = (a, b);
            while y != 0 { let t = y; y = x % y; x = t; }
            let _ = writeln!(stdout, "{}", if x == 0 { 0 } else { (a / x).saturating_mul(b) });
            0
        }
        "sum" => {
            let total: f64 = toks.iter().filter_map(|s| s.parse::<f64>().ok()).sum();
            let _ = writeln!(stdout, "{}", total);
            0
        }
        "avg" => {
            let nums: Vec<f64> = toks.iter().filter_map(|s| s.parse::<f64>().ok()).collect();
            if nums.is_empty() { return 1; }
            let _ = writeln!(stdout, "{}", nums.iter().sum::<f64>() / nums.len() as f64);
            0
        }
        "coin" => {
            let _ = writeln!(stdout, "{}", if state.next_random() % 2 == 0 { "Heads" } else { "Tails" });
            0
        }
        "dice" => {
            let sides: u16 = toks.first().and_then(|s| s.parse().ok()).unwrap_or(6).max(2);
            let _ = writeln!(stdout, "{}", (state.next_random() % sides) + 1);
            0
        }
        "rng" => {
            let min: i64 = toks.first().and_then(|s| s.parse().ok()).unwrap_or(1);
            let max: i64 = toks.get(1).and_then(|s| s.parse().ok()).unwrap_or(100);
            let span = (max - min + 1).max(1) as u64;
            let _ = writeln!(stdout, "{}", min + (state.next_random() as u64 % span) as i64);
            0
        }
        "pwgen" | "password" => {
            let len: usize = toks.first().and_then(|s| s.parse().ok()).unwrap_or(16).clamp(4, 128);
            const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*-_=+";
            let mut out = String::with_capacity(len);
            for _ in 0..len {
                let idx = (state.next_random() as usize) % ALPHABET.len();
                out.push(ALPHABET[idx] as char);
            }
            let _ = writeln!(stdout, "{}", out);
            0
        }
        _ => 1,
    }
}

pub fn cmd_time_extra(mode: &str, args: &str, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    match mode {
        "epoch" => { let _ = writeln!(stdout, "{}", now); 0 }
        "fromepoch" => {
            let ts: u64 = args.trim().parse().unwrap_or(now);
            let days = ts / 86400;
            let tod = ts % 86400;
            let _ = writeln!(stdout, "Day+{} {:02}:{:02}:{:02} UTC", days, tod / 3600, (tod % 3600) / 60, tod % 60);
            0
        }
        _ => 1,
    }
}

pub fn cmd_box(args: &str, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let text = args.trim();
    let w = text.chars().count() + 2;
    let bar = "-".repeat(w);
    let _ = writeln!(stdout, "+{}+", bar);
    let _ = writeln!(stdout, "| {} |", text);
    let _ = writeln!(stdout, "+{}+", bar);
    0
}

pub fn cmd_repeat(args: &str, state: &mut ShellState, _stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let toks = tokenize_args(args);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "repeat: usage: repeat <count> <command...>");
        return 1;
    }
    let count: usize = toks[0].parse().unwrap_or(1).min(1000);
    let cmd = toks[1..].join(" ");
    let mut rc = 0;
    for _ in 0..count {
        rc = execute_line(&cmd, state, false);
    }
    rc
}

pub fn cmd_fortune(state: &mut ShellState, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    const QUOTES: &[&str] = &[
        "Simplicity is the soul of efficiency. — Austin Freeman",
        "Make it work, make it right, make it fast. — Kent Beck",
        "Premature optimization is the root of all evil. — Donald Knuth",
        "Talk is cheap. Show me the code. — Linus Torvalds",
        "First, solve the problem. Then, write the code. — John Johnson",
        "Fast software feels like magic.",
        "Zero dependencies, zero surprises.",
    ];
    let idx = (state.next_random() as usize) % QUOTES.len();
    let _ = writeln!(stdout, "{}", QUOTES[idx]);
    0
}

pub fn cmd_morse(args: &str, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let code = |c: char| -> &'static str {
        match c.to_ascii_uppercase() {
            'A' => ".-", 'B' => "-...", 'C' => "-.-.", 'D' => "-..", 'E' => ".",
            'F' => "..-.", 'G' => "--.", 'H' => "....", 'I' => "..", 'J' => ".---",
            'K' => "-.-", 'L' => ".-..", 'M' => "--", 'N' => "-.", 'O' => "---",
            'P' => ".--.", 'Q' => "--.-", 'R' => ".-.", 'S' => "...", 'T' => "-",
            'U' => "..-", 'V' => "...-", 'W' => ".--", 'X' => "-..-", 'Y' => "-.--",
            'Z' => "--..", '0' => "-----", '1' => ".----", '2' => "..---", '3' => "...--",
            '4' => "....-", '5' => ".....", '6' => "-....", '7' => "--...", '8' => "---..",
            '9' => "----.", ' ' => "/", _ => "",
        }
    };
    let parts: Vec<&str> = args.trim().chars().map(code).filter(|s| !s.is_empty()).collect();
    let _ = writeln!(stdout, "{}", parts.join(" "));
    0
}

pub fn cmd_passthrough(exe: &str, args: &str, state: &mut ShellState, _stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let mut c = Command::new(exe);
    c.current_dir(&state.cwd);
    for a in tokenize_args(args) {
        c.arg(a);
    }
    match c.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).status() {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => { let _ = writeln!(stderr, "{}: {}", exe, e); 1 }
    }
}

pub fn cmd_truncate(args: &str, state: &mut ShellState, _stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let toks = tokenize_args(args);
    let Some(file) = toks.last() else {
        let _ = writeln!(stderr, "truncate: missing file");
        return 1;
    };
    match fs::File::create(state.resolve_path(file)) {
        Ok(_) => 0,
        Err(e) => { let _ = writeln!(stderr, "truncate: {}", e); 1 }
    }
}

pub fn cmd_mktemp(state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let dir = state.get_env("TEMP").unwrap_or_else(|| ".".into());
    let path = std::path::Path::new(&dir).join(format!("tf_{}.tmp", state.next_random()));
    match fs::File::create(&path) {
        Ok(_) => { let _ = writeln!(stdout, "{}", path.to_string_lossy()); 0 }
        Err(e) => { let _ = writeln!(stderr, "mktemp: {}", e); 1 }
    }
}

pub fn cmd_file_info(args: &str, state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let toks = tokenize_args(args);
    let Some(f) = toks.first() else { return 1; };
    let p = state.resolve_path(f);
    if !p.exists() {
        let _ = writeln!(stderr, "{}: cannot open (No such file)", f);
        return 1;
    }
    let kind = if p.is_dir() {
        "directory"
    } else if let Ok(bytes) = fs::read(&p) {
        if bytes.starts_with(b"MZ") { "PE32/PE32+ Windows executable" }
        else if bytes.starts_with(b"\x89PNG") { "PNG image data" }
        else if bytes.starts_with(b"\xFF\xD8\xFF") { "JPEG image data" }
        else if bytes.starts_with(b"PK\x03\x04") { "ZIP archive data" }
        else if bytes.starts_with(b"%PDF") { "PDF document" }
        else if bytes.iter().take(512).any(|&b| b == 0) { "binary data" }
        else { "UTF-8/ASCII text" }
    } else {
        "unreadable"
    };
    let _ = writeln!(stdout, "{}: {}", f, kind);
    0
}

pub fn cmd_test(args: &str, state: &mut ShellState, _stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let toks = tokenize_args(args);
    let ok = match toks.as_slice() {
        [flag, val] if flag == "-e" => state.resolve_path(val).exists(),
        [flag, val] if flag == "-f" => state.resolve_path(val).is_file(),
        [flag, val] if flag == "-d" => state.resolve_path(val).is_dir(),
        [flag, val] if flag == "-z" => val.is_empty(),
        [flag, val] if flag == "-n" => !val.is_empty(),
        [a, op, b] if op == "=" || op == "==" => a == b,
        [a, op, b] if op == "!=" => a != b,
        [a, op, b] if op == "-eq" => a.parse::<i64>() == b.parse::<i64>(),
        [a, op, b] if op == "-ne" => a.parse::<i64>() != b.parse::<i64>(),
        _ => false,
    };
    if ok { 0 } else { 1 }
}

pub fn cmd_banner(args: &str, stdout: &mut dyn Write, _stderr: &mut dyn Write) -> i32 {
    let s = args.trim().to_uppercase();
    let sep = "=".repeat(s.len().max(1) * 2 + 4);
    let _ = writeln!(stdout, "{}", sep);
    let spaced: String = s.chars().map(|c| format!("{} ", c)).collect();
    let _ = writeln!(stdout, "  {}", spaced.trim_end());
    let _ = writeln!(stdout, "{}", sep);
    0
}

pub fn cmd_xargs(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let Some(text) = read_text(&[], state, stdin_data, stderr) else {
        return 1;
    };
    let base = if args_raw.trim().is_empty() {
        "echo"
    } else {
        args_raw.trim()
    };
    let mut rc = 0;
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        rc = execute_line(&format!("{} {}", base, l), state, false);
    }
    rc
}

pub fn cmd_source(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let Some(file) = toks.first() else {
        let _ = writeln!(stderr, "source: missing script file");
        return 1;
    };
    let p = state.resolve_path(file);
    if !p.is_file() {
        let _ = writeln!(stderr, "source: {}: No such file", file);
        return 1;
    }
    crate::executor::execute_script_file(&p, &toks[1..], state)
}

pub fn cmd_printf(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let unq = args_raw.trim().trim_matches('"').trim_matches('\'');
    let out = unq
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\r", "\r")
        .replace("\\\\", "\\");
    let _ = write!(stdout, "{}", out);
    0
}

pub fn cmd_read(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let var = args_raw.trim();
    if var.is_empty() {
        return 1;
    }
    let mut buf = String::new();
    if io::stdin().read_line(&mut buf).is_ok() {
        let val = buf.trim_end_matches(&['\r', '\n'][..]).to_string();
        state.set_env(var, val);
        0
    } else {
        1
    }
}

pub fn cmd_hashsum(
    algo: &str,
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "missing file operand");
        return 1;
    }
    let mut rc = 0;
    for f in toks {
        let p = state.resolve_path(&f);
        match Command::new("certutil")
            .args(["-hashfile", &p.to_string_lossy(), algo])
            .output()
        {
            Ok(o) if o.status.success() => {
                let s = String::from_utf8_lossy(&o.stdout);
                if let Some(h) = s.lines().nth(1) {
                    let _ = writeln!(stdout, "{}  {}", h.trim().to_ascii_lowercase(), f);
                }
            }
            _ => {
                let _ = writeln!(stderr, "{}: cannot open", f);
                rc = 1;
            }
        }
    }
    rc
}

pub fn cmd_comm(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() != 2 {
        let _ = writeln!(stderr, "comm: usage: comm <file1> <file2>");
        return 1;
    }
    let (Ok(a), Ok(b)) = (
        fs::read_to_string(state.resolve_path(&toks[0])),
        fs::read_to_string(state.resolve_path(&toks[1])),
    ) else {
        let _ = writeln!(stderr, "comm: cannot open files");
        return 1;
    };
    let set_a: std::collections::BTreeSet<&str> = a.lines().collect();
    let set_b: std::collections::BTreeSet<&str> = b.lines().collect();
    for line in set_a.difference(&set_b) {
        let _ = writeln!(stdout, "{}", line);
    }
    for line in set_b.difference(&set_a) {
        let _ = writeln!(stdout, "\t{}", line);
    }
    for line in set_a.intersection(&set_b) {
        let _ = writeln!(stdout, "\t\t{}", line);
    }
    0
}

pub fn cmd_column(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let files = tokenize_args(args_raw);
    let Some(text) = read_text(&files, state, stdin_data, stderr) else {
        return 1;
    };
    let rows: Vec<Vec<&str>> = text.lines().map(|l| l.split_whitespace().collect()).collect();
    let max_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut widths = vec![0usize; max_cols];
    for r in &rows {
        for (i, c) in r.iter().enumerate() {
            widths[i] = widths[i].max(c.len());
        }
    }
    for r in rows {
        for (i, c) in r.iter().enumerate() {
            let _ = write!(stdout, "{:<width$}  ", c, width = widths[i]);
        }
        let _ = writeln!(stdout);
    }
    0
}

pub fn cmd_editor(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    for candidate in ["nvim", "vim", "nano", "code"] {
        if state.search_path_executable(candidate).is_some() {
            return cmd_passthrough(candidate, args_raw, state, stdout, stderr);
        }
    }
    cmd_passthrough("notepad", args_raw, state, stdout, stderr)
}

pub fn cmd_watch(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let mut secs = 2u64;
    let mut idx = 0usize;
    if toks.get(0).map(|s| s.as_str()) == Some("-n") {
        secs = toks.get(1).and_then(|s| s.parse().ok()).unwrap_or(2).max(1);
        idx = 2;
    }
    let cmd = toks[idx..].join(" ");
    if cmd.is_empty() {
        let _ = writeln!(stderr, "watch: usage: watch [-n secs] <command>");
        return 1;
    }
    for _ in 0..5 {
        let _ = execute_line(&cmd, state, false);
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }
    0
}
