use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::config::AppConfig;
use crate::parser::tokenize_args;
use crate::state::ShellState;
use crate::win32;

fn read_input_text(
    file_arg: Option<&str>,
    state: &ShellState,
    stdin_data: Option<&[u8]>,
) -> Result<String, String> {
    if let Some(f) = file_arg {
        let p = state.resolve_path(f);
        fs::read_to_string(&p).map_err(|e| format!("{}: {}", f, e))
    } else if let Some(d) = stdin_data {
        Ok(String::from_utf8_lossy(d).into_owned())
    } else {
        Ok(String::new())
    }
}

fn fmt_bytes(b: u64) -> String {
    if b < 1024 {
        format!("{} B", b)
    } else if b < 1024 * 1024 {
        format!("{:.1} KB", b as f64 / 1024.0)
    } else if b < 1024 * 1024 * 1024 {
        format!("{:.2} MB", b as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA256_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let h = sha256(key);
        k[..32].copy_from_slice(&h);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(96);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn b64_decode_url(s: &str) -> Option<Vec<u8>> {
    let mut clean: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            o => o,
        })
        .collect();
    while clean.len() % 4 != 0 {
        clean.push('=');
    }
    let mut out = Vec::new();
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            b'=' => Some(0),
            _ => None,
        }
    };
    let bytes = clean.as_bytes();
    for chunk in bytes.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = val(chunk[2])?;
        let d = val(chunk[3])?;
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("txt") | Some("md") | Some("rs") | Some("log") => "text/plain; charset=utf-8",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

pub fn cmd_serve(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let port: u16 = toks.first().and_then(|s| s.parse().ok()).unwrap_or(8080);
    let root = state.cwd.clone();
    let addr = format!("127.0.0.1:{}", port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            let _ = writeln!(stderr, "serve: failed to bind {}: {}", addr, e);
            return 1;
        }
    };
    let _ = writeln!(stdout, "Serving {} at http://{}  (Ctrl+C to stop)", root.display(), addr);
    let _ = stdout.flush();
    for stream in listener.incoming() {
        if let Ok(mut s) = stream {
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            if n == 0 {
                continue;
            }
            let req = String::from_utf8_lossy(&buf[..n]);
            let first = req.lines().next().unwrap_or("");
            let raw_path = first.split_whitespace().nth(1).unwrap_or("/");
            let clean = raw_path.split('?').next().unwrap_or("/").trim_start_matches('/');
            let mut target = root.join(if clean.is_empty() { "index.html" } else { clean });
            if target.is_dir() {
                target = target.join("index.html");
            }
            let safe = target.starts_with(&root) && !clean.contains("..");
            if safe && target.is_file() {
                if let Ok(body) = fs::read(&target) {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        mime_type(&target),
                        body.len()
                    );
                    let _ = s.write_all(hdr.as_bytes());
                    let _ = s.write_all(&body);
                    let _ = writeln!(stdout, "200 /{}", clean);
                    let _ = stdout.flush();
                    continue;
                }
            }
            let body = b"404 Not Found\n";
            let hdr = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(hdr.as_bytes());
            let _ = s.write_all(body);
            let _ = writeln!(stdout, "404 /{}", clean);
            let _ = stdout.flush();
        }
    }
    0
}

pub fn cmd_http(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: http <url> [GET|POST]");
        return 1;
    }
    let url = &toks[0];
    let method = toks.get(1).map(|s| s.to_ascii_uppercase()).unwrap_or_else(|| "GET".into());
    if url.starts_with("http://") {
        let rest = &url[7..];
        let (host_port, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let addr = if host_port.contains(':') {
            host_port.to_string()
        } else {
            format!("{}:80", host_port)
        };
        let host = host_port.split(':').next().unwrap_or(host_port);
        let t0 = Instant::now();
        let mut s = match TcpStream::connect(&addr) {
            Ok(s) => s,
            Err(e) => {
                let _ = writeln!(stderr, "http: connect failed: {}", e);
                return 1;
            }
        };
        let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
        let req = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: TermiFast\r\nConnection: close\r\n\r\n",
            method, path, host
        );
        if s.write_all(req.as_bytes()).is_err() {
            return 1;
        }
        let mut resp = Vec::new();
        let _ = s.read_to_end(&mut resp);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let text = String::from_utf8_lossy(&resp);
        let status = text.lines().next().unwrap_or("Unknown");
        let _ = writeln!(stdout, "{}  ({:.1} ms, {} bytes)", status, ms, resp.len());
        let _ = writeln!(stdout, "{}", text);
        return 0;
    }
    let t0 = Instant::now();
    let out = std::process::Command::new("curl")
        .args(["-i", "-sS", "-X", &method, url])
        .output();
    match out {
        Ok(o) => {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let _ = writeln!(stdout, "Elapsed: {:.1} ms", ms);
            let _ = stdout.write_all(&o.stdout);
            if !o.stderr.is_empty() {
                let _ = stderr.write_all(&o.stderr);
            }
            o.status.code().unwrap_or(1)
        }
        Err(e) => {
            let _ = writeln!(stderr, "http: {}", e);
            1
        }
    }
}

pub fn cmd_bench(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: bench <command> [runs=10]");
        return 1;
    }
    let (cmd_str, runs) = if toks.len() >= 2 && toks.last().and_then(|s| s.parse::<usize>().ok()).is_some() {
        let n = toks.last().unwrap().parse::<usize>().unwrap().clamp(1, 500);
        (toks[..toks.len() - 1].join(" "), n)
    } else {
        (toks.join(" "), 10)
    };
    let mut times = Vec::with_capacity(runs);
    for _ in 0..runs {
        let t0 = Instant::now();
        let _ = crate::executor::execute_line(&cmd_str, state, false);
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let min = times.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = times.iter().cloned().fold(0.0_f64, f64::max);
    let avg = times.iter().sum::<f64>() / times.len() as f64;
    let _ = writeln!(stdout, "Command: {}", cmd_str);
    let _ = writeln!(stdout, "Runs:    {}", runs);
    let _ = writeln!(stdout, "Min:     {:.2} ms", min);
    let _ = writeln!(stdout, "Avg:     {:.2} ms", avg);
    let _ = writeln!(stdout, "Max:     {:.2} ms", max);
    0
}

pub fn cmd_countdown(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let secs: u64 = match toks.first().and_then(|s| s.parse().ok()) {
        Some(n) => n,
        None => {
            let _ = writeln!(stderr, "Usage: countdown <seconds> [message]");
            return 1;
        }
    };
    let msg = if toks.len() > 1 {
        toks[1..].join(" ")
    } else {
        "Done!".to_string()
    };
    for rem in (1..=secs).rev() {
        let _ = write!(stdout, "\rRemaining: {:>4}s ", rem);
        let _ = stdout.flush();
        std::thread::sleep(Duration::from_secs(1));
    }
    let _ = writeln!(stdout, "\r{}              ", msg);
    0
}

pub fn cmd_stopwatch(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "Stopwatch started. Press Enter to stop.");
    let _ = stdout.flush();
    let t0 = Instant::now();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    let el = t0.elapsed().as_secs_f64();
    let _ = writeln!(stdout, "Elapsed: {:.3} s", el);
    0
}

pub fn cmd_diff(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: diff <fileA> <fileB>");
        return 1;
    }
    let a = match fs::read_to_string(state.resolve_path(&toks[0])) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[0], e);
            return 1;
        }
    };
    let b = match fs::read_to_string(state.resolve_path(&toks[1])) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[1], e);
            return 1;
        }
    };
    let al: Vec<&str> = a.lines().collect();
    let bl: Vec<&str> = b.lines().collect();
    let max = al.len().max(bl.len());
    let mut diffs = 0usize;
    for i in 0..max {
        match (al.get(i), bl.get(i)) {
            (Some(x), Some(y)) if x == y => {}
            (Some(x), Some(y)) => {
                diffs += 1;
                let _ = writeln!(stdout, "@@ line {} @@", i + 1);
                let _ = writeln!(stdout, "{}", state.color_code("31", &format!("- {}", x)));
                let _ = writeln!(stdout, "{}", state.color_code("32", &format!("+ {}", y)));
            }
            (Some(x), None) => {
                diffs += 1;
                let _ = writeln!(stdout, "{}", state.color_code("31", &format!("- {} (line {})", x, i + 1)));
            }
            (None, Some(y)) => {
                diffs += 1;
                let _ = writeln!(stdout, "{}", state.color_code("32", &format!("+ {} (line {})", y, i + 1)));
            }
            (None, None) => {}
        }
    }
    if diffs == 0 {
        let _ = writeln!(stdout, "Files are identical.");
        0
    } else {
        1
    }
}

fn dir_size(p: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            let path = e.path();
            if let Ok(m) = fs::symlink_metadata(&path) {
                if m.is_file() {
                    total += m.len();
                } else if m.is_dir() && !m.file_type().is_symlink() {
                    total += dir_size(&path);
                }
            }
        }
    }
    total
}

fn print_tree_size(dir: &Path, pfx: &str, stdout: &mut dyn Write) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    entries.sort();
    let len = entries.len();
    for (i, p) in entries.into_iter().enumerate() {
        let last = i + 1 == len;
        let conn = if last { "\\---" } else { "+---" };
        let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if p.is_dir() {
            let sz = dir_size(&p);
            let _ = writeln!(stdout, "{}{}{}  [{}]", pfx, conn, name, fmt_bytes(sz));
            let next_pfx = format!("{}{}", pfx, if last { "    " } else { "|   " });
            print_tree_size(&p, &next_pfx, stdout);
        } else {
            let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let _ = writeln!(stdout, "{}{}{}  ({})", pfx, conn, name, fmt_bytes(sz));
        }
    }
}

pub fn cmd_tree_size(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let root = if args_raw.trim().is_empty() {
        state.cwd.clone()
    } else {
        state.resolve_path(args_raw.trim())
    };
    let _ = writeln!(stdout, "{}  [{}]", root.display(), fmt_bytes(dir_size(&root)));
    print_tree_size(&root, "", stdout);
    0
}

fn collect_files(dir: &Path, out: &mut Vec<(PathBuf, u64)>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(m) = fs::symlink_metadata(&p) {
                if m.is_file() {
                    out.push((p, m.len()));
                } else if m.is_dir() && !m.file_type().is_symlink() {
                    collect_files(&p, out);
                }
            }
        }
    }
}

pub fn cmd_dups(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let root = if args_raw.trim().is_empty() {
        state.cwd.clone()
    } else {
        state.resolve_path(args_raw.trim())
    };
    let mut files = Vec::new();
    collect_files(&root, &mut files);
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (p, sz) in files {
        by_size.entry(sz).or_default().push(p);
    }
    let mut groups = 0usize;
    for (sz, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        for p in paths {
            if let Ok(data) = fs::read(&p) {
                by_hash.entry(fnv1a_64(&data)).or_default().push(p);
            }
        }
        for (_, dup_paths) in by_hash {
            if dup_paths.len() > 1 {
                groups += 1;
                let _ = writeln!(stdout, "Duplicate group {} ({}):", groups, fmt_bytes(sz));
                for dp in dup_paths {
                    let _ = writeln!(stdout, "  {}", dp.display());
                }
            }
        }
    }
    if groups == 0 {
        let _ = writeln!(stdout, "No duplicate files found.");
    }
    0
}

pub fn cmd_replace(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let mut toks = tokenize_args(args_raw);
    let dry = toks.iter().any(|t| t == "--dry-run");
    toks.retain(|t| t != "--dry-run");
    if toks.len() < 3 {
        let _ = writeln!(stderr, "Usage: replace [--dry-run] <old> <new> <file>");
        return 1;
    }
    let path = state.resolve_path(&toks[2]);
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[2], e);
            return 1;
        }
    };
    let count = content.matches(&toks[0]).count();
    if dry {
        let _ = writeln!(stdout, "[dry-run] Would replace {} occurrence(s) in {}", count, toks[2]);
        return 0;
    }
    let updated = content.replace(&toks[0], &toks[1]);
    if let Err(e) = fs::write(&path, updated) {
        let _ = writeln!(stderr, "{}", e);
        return 1;
    }
    let _ = writeln!(stdout, "Replaced {} occurrence(s) in {}", count, toks[2]);
    0
}

pub fn cmd_csv(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let text = match read_input_text(toks.first().map(|s| s.as_str()), state, stdin_data) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "csv: {}", e);
            return 1;
        }
    };
    let sep = if text.lines().next().map(|l| l.contains('\t')).unwrap_or(false) {
        '\t'
    } else {
        ','
    };
    let rows: Vec<Vec<String>> = text
        .lines()
        .map(|l| l.split(sep).map(|c| c.trim().trim_matches('"').to_string()).collect())
        .collect();
    if rows.is_empty() {
        return 0;
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut widths = vec![0usize; cols];
    for r in &rows {
        for (i, c) in r.iter().enumerate() {
            widths[i] = widths[i].max(c.len());
        }
    }
    for (ri, r) in rows.iter().enumerate() {
        let mut line = String::new();
        for (i, w) in widths.iter().enumerate() {
            if i > 0 {
                line.push_str(" | ");
            }
            let val = r.get(i).map(|s| s.as_str()).unwrap_or("");
            line.push_str(&format!("{:<width$}", val, width = *w));
        }
        let _ = writeln!(stdout, "{}", line);
        if ri == 0 && rows.len() > 1 {
            let div: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
            let _ = writeln!(stdout, "{}", div.join("-+-"));
        }
    }
    0
}

pub fn cmd_slug(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let raw = if !args_raw.trim().is_empty() {
        args_raw.to_string()
    } else {
        stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default()
    };
    let mut out = String::new();
    let mut dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    let _ = writeln!(stdout, "{}", out.trim_end_matches('-'));
    0
}

pub fn cmd_lorem(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    const WORDS: &[&str] = &[
        "lorem", "ipsum", "dolor", "sit", "amet", "consectetur", "adipiscing", "elit",
        "sed", "do", "eiusmod", "tempor", "incididunt", "ut", "labore", "et", "dolore",
        "magna", "aliqua", "enim", "ad", "minim", "veniam", "quis", "nostrud", "exercitation",
        "ullamco", "laboris", "nisi", "aliquip", "ex", "ea", "commodo", "consequat",
    ];
    let n: usize = args_raw.trim().parse().unwrap_or(24).clamp(1, 500);
    let parts: Vec<&str> = (0..n).map(|i| WORDS[i % WORDS.len()]).collect();
    let _ = writeln!(stdout, "{}.", parts.join(" "));
    0
}

pub fn cmd_cidr(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let s = args_raw.trim();
    let (ip_s, pfx_s) = match s.split_once('/') {
        Some(pair) => pair,
        None => {
            let _ = writeln!(stderr, "Usage: cidr <ip/prefix>  (e.g. cidr 192.168.1.10/24)");
            return 1;
        }
    };
    let octets: Vec<u8> = ip_s.split('.').filter_map(|x| x.parse().ok()).collect();
    let pfx: u32 = match pfx_s.parse() {
        Ok(p) if p <= 32 => p,
        _ => {
            let _ = writeln!(stderr, "Invalid prefix length.");
            return 1;
        }
    };
    if octets.len() != 4 {
        let _ = writeln!(stderr, "Invalid IPv4 address.");
        return 1;
    }
    let ip = u32::from_be_bytes([octets[0], octets[1], octets[2], octets[3]]);
    let mask = if pfx == 0 { 0 } else { u32::MAX << (32 - pfx) };
    let net = ip & mask;
    let bcast = net | !mask;
    let fmt_ip = |v: u32| {
        let b = v.to_be_bytes();
        format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
    };
    let total = 1u64 << (32 - pfx);
    let usable = if pfx >= 31 { total } else { total - 2 };
    let first = if pfx >= 31 { net } else { net + 1 };
    let last = if pfx >= 31 { bcast } else { bcast - 1 };
    let _ = writeln!(stdout, "CIDR:       {}/{}", fmt_ip(ip), pfx);
    let _ = writeln!(stdout, "Netmask:    {}", fmt_ip(mask));
    let _ = writeln!(stdout, "Network:    {}", fmt_ip(net));
    let _ = writeln!(stdout, "Broadcast:  {}", fmt_ip(bcast));
    let _ = writeln!(stdout, "Range:      {} - {}", fmt_ip(first), fmt_ip(last));
    let _ = writeln!(stdout, "Usable:     {}", usable);
    0
}

pub fn cmd_hexview(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: hexview <file> [limit=256]");
        return 1;
    }
    let p = state.resolve_path(&toks[0]);
    let data = match fs::read(&p) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[0], e);
            return 1;
        }
    };
    let limit: usize = toks.get(1).and_then(|s| s.parse().ok()).unwrap_or(256).min(data.len());
    for (i, chunk) in data[..limit].chunks(16).enumerate() {
        let mut hex = String::new();
        let mut asc = String::new();
        for j in 0..16 {
            if j < chunk.len() {
                hex.push_str(&format!("{:02x} ", chunk[j]));
                let c = chunk[j];
                asc.push(if c.is_ascii_graphic() || c == b' ' { c as char } else { '.' });
            } else {
                hex.push_str("   ");
            }
        }
        let _ = writeln!(stdout, "{:08x}  {} |{}|", i * 16, hex, asc);
    }
    0
}

pub fn cmd_lines_range(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: lines-range <start> <end> [file]");
        return 1;
    }
    let a: usize = toks[0].parse().unwrap_or(1).max(1);
    let b: usize = toks[1].parse().unwrap_or(a).max(a);
    let text = match read_input_text(toks.get(2).map(|s| s.as_str()), state, stdin_data) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    };
    for (i, line) in text.lines().enumerate() {
        let ln = i + 1;
        if ln >= a && ln <= b {
            let _ = writeln!(stdout, "{}", line);
        }
    }
    0
}

pub fn cmd_backup(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: backup <file>");
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    if !src.is_file() {
        let _ = writeln!(stderr, "File not found: {}", toks[0]);
        return 1;
    }
    let lt = win32::local_time();
    let dst = PathBuf::from(format!(
        "{}.bak.{:04}{:02}{:02}-{:02}{:02}{:02}",
        src.to_string_lossy(),
        lt.year, lt.month, lt.day, lt.hour, lt.minute, lt.second
    ));
    match fs::copy(&src, &dst) {
        Ok(_) => {
            let _ = writeln!(stdout, "Backed up to {}", dst.display());
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "backup: {}", e);
            1
        }
    }
}

pub fn cmd_clip_file(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: clip-file <file>");
        return 1;
    }
    let data = match fs::read(state.resolve_path(&toks[0])) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[0], e);
            return 1;
        }
    };
    crate::builtins::sys::cmd_clip("", state, Some(&data), stdout, stderr)
}

pub fn cmd_todo(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    AppConfig::ensure_dirs();
    let file = match AppConfig::app_dir() {
        Some(d) => d.join("todo.txt"),
        None => {
            let _ = writeln!(stderr, "todo: app dir unavailable");
            return 1;
        }
    };
    let mut items: Vec<String> = fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|s| s.to_string())
        .collect();
    let toks = tokenize_args(args_raw);
    let sub = toks.first().map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "ls".into());
    match sub.as_str() {
        "ls" | "list" => {
            if items.is_empty() {
                let _ = writeln!(stdout, "No todos. Add one with: todo add <task>");
            } else {
                for (i, t) in items.iter().enumerate() {
                    let _ = writeln!(stdout, "{:>2}. {}", i + 1, t);
                }
            }
        }
        "add" if toks.len() >= 2 => {
            items.push(format!("[ ] {}", toks[1..].join(" ")));
            let _ = fs::write(&file, items.join("\n") + "\n");
            let _ = writeln!(stdout, "Added todo #{}.", items.len());
        }
        "done" if toks.len() >= 2 => {
            if let Ok(idx) = toks[1].parse::<usize>() {
                if idx >= 1 && idx <= items.len() {
                    items[idx - 1] = items[idx - 1].replacen("[ ]", "[x]", 1);
                    let _ = fs::write(&file, items.join("\n") + "\n");
                    let _ = writeln!(stdout, "Marked #{} done.", idx);
                    return 0;
                }
            }
            let _ = writeln!(stderr, "todo: invalid item number");
            return 1;
        }
        "rm" if toks.len() >= 2 => {
            if let Ok(idx) = toks[1].parse::<usize>() {
                if idx >= 1 && idx <= items.len() {
                    items.remove(idx - 1);
                    let _ = fs::write(&file, if items.is_empty() { String::new() } else { items.join("\n") + "\n" });
                    let _ = writeln!(stdout, "Removed #{}.", idx);
                    return 0;
                }
            }
            let _ = writeln!(stderr, "todo: invalid item number");
            return 1;
        }
        _ => {
            let _ = writeln!(stderr, "Usage: todo [ls | add <text> | done <n> | rm <n>]");
            return 1;
        }
    }
    0
}

pub fn cmd_colors(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "ANSI 16 colors:");
    for c in 30..=37 {
        let _ = write!(stdout, "\x1b[{}m{:>3}\x1b[0m ", c, c);
    }
    let _ = writeln!(stdout);
    for c in 90..=97 {
        let _ = write!(stdout, "\x1b[{}m{:>3}\x1b[0m ", c, c);
    }
    let _ = writeln!(stdout, "\n\nANSI 256 palette:");
    for i in 0..=255u16 {
        let _ = write!(stdout, "\x1b[48;5;{}m \x1b[0m", i);
        if (i + 1) % 32 == 0 {
            let _ = writeln!(stdout);
        }
    }
    0
}

pub fn cmd_bookmark(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    AppConfig::ensure_dirs();
    let file = match AppConfig::app_dir() {
        Some(d) => d.join("bookmarks.txt"),
        None => return 1,
    };
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for line in fs::read_to_string(&file).unwrap_or_default().lines() {
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let toks = tokenize_args(args_raw);
    let sub = toks.first().map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "ls".into());
    match sub.as_str() {
        "ls" | "list" => {
            if map.is_empty() {
                let _ = writeln!(stdout, "No bookmarks. Add with: bookmark add <name>");
            } else {
                for (k, v) in &map {
                    let _ = writeln!(stdout, "{:<14} {}", k, v);
                }
            }
        }
        "add" if toks.len() >= 2 => {
            let p = toks.get(2).map(|s| state.resolve_path(s)).unwrap_or_else(|| state.cwd.clone());
            map.insert(toks[1].clone(), p.to_string_lossy().into_owned());
            let body: String = map.iter().map(|(k, v)| format!("{}={}\n", k, v)).collect();
            let _ = fs::write(&file, body);
            let _ = writeln!(stdout, "Bookmarked '{}' -> {}", toks[1], p.display());
        }
        "go" if toks.len() >= 2 => {
            if let Some(target) = map.get(&toks[1]) {
                if let Err(e) = state.set_cwd(Path::new(target)) {
                    let _ = writeln!(stderr, "bookmark: {}", e);
                    return 1;
                }
                return 0;
            }
            let _ = writeln!(stderr, "Bookmark not found: {}", toks[1]);
            return 1;
        }
        "rm" if toks.len() >= 2 => {
            map.remove(&toks[1]);
            let body: String = map.iter().map(|(k, v)| format!("{}={}\n", k, v)).collect();
            let _ = fs::write(&file, body);
            let _ = writeln!(stdout, "Removed bookmark '{}'", toks[1]);
        }
        _ => {
            let _ = writeln!(stderr, "Usage: bookmark [ls | add <name> [dir] | go <name> | rm <name>]");
            return 1;
        }
    }
    0
}

pub fn cmd_rename_ext(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: rename-ext <old> <new>");
        return 1;
    }
    let old_e = toks[0].trim_start_matches('.').to_ascii_lowercase();
    let new_e = toks[1].trim_start_matches('.');
    let mut n = 0usize;
    if let Ok(rd) = fs::read_dir(&state.cwd) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if ext == old_e {
                    let dst = p.with_extension(new_e);
                    if fs::rename(&p, &dst).is_ok() {
                        n += 1;
                    }
                }
            }
        }
    }
    let _ = writeln!(stdout, "Renamed {} file(s).", n);
    0
}

fn find_empty_dirs(dir: &Path, root: &Path, delete: bool, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                find_empty_dirs(&p, root, delete, out);
            }
        }
    }
    if dir != root {
        let is_empty = fs::read_dir(dir).map(|mut r| r.next().is_none()).unwrap_or(false);
        if is_empty {
            out.push(dir.to_path_buf());
            if delete {
                let _ = fs::remove_dir(dir);
            }
        }
    }
}

pub fn cmd_empty_dirs(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let mut toks = tokenize_args(args_raw);
    let del = toks.iter().any(|t| t == "--delete");
    toks.retain(|t| t != "--delete");
    let root = toks.first().map(|s| state.resolve_path(s)).unwrap_or_else(|| state.cwd.clone());
    let mut found = Vec::new();
    find_empty_dirs(&root, &root, del, &mut found);
    for d in &found {
        let _ = writeln!(stdout, "{}{}", d.display(), if del { " (deleted)" } else { "" });
    }
    if found.is_empty() {
        let _ = writeln!(stdout, "No empty directories found.");
    }
    0
}

pub fn cmd_bigfiles(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let n: usize = toks.first().and_then(|s| s.parse().ok()).unwrap_or(10).clamp(1, 200);
    let root = toks.get(1).map(|s| state.resolve_path(s)).unwrap_or_else(|| state.cwd.clone());
    let mut files = Vec::new();
    collect_files(&root, &mut files);
    files.sort_by(|a, b| b.1.cmp(&a.1));
    for (p, sz) in files.into_iter().take(n) {
        let _ = writeln!(stdout, "{:>10}  {}", fmt_bytes(sz), p.display());
    }
    0
}

pub fn cmd_recent(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let n: usize = toks.first().and_then(|s| s.parse().ok()).unwrap_or(10).clamp(1, 200);
    let root = toks.get(1).map(|s| state.resolve_path(s)).unwrap_or_else(|| state.cwd.clone());
    let mut files = Vec::new();
    collect_files(&root, &mut files);
    let mut dated: Vec<(u64, PathBuf)> = files
        .into_iter()
        .map(|(p, _)| {
            let ts = fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (ts, p)
        })
        .collect();
    dated.sort_by(|a, b| b.0.cmp(&a.0));
    for (ts, p) in dated.into_iter().take(n) {
        let _ = writeln!(stdout, "{}  {}", ts, p.display());
    }
    0
}

fn parse_size_bytes(s: &str) -> Option<usize> {
    let low = s.trim().to_ascii_lowercase();
    if let Some(n) = low.strip_suffix("mb") {
        n.trim().parse::<usize>().ok().map(|x| x * 1024 * 1024)
    } else if let Some(n) = low.strip_suffix("kb") {
        n.trim().parse::<usize>().ok().map(|x| x * 1024)
    } else if let Some(n) = low.strip_suffix('m') {
        n.trim().parse::<usize>().ok().map(|x| x * 1024 * 1024)
    } else if let Some(n) = low.strip_suffix('k') {
        n.trim().parse::<usize>().ok().map(|x| x * 1024)
    } else {
        low.parse::<usize>().ok()
    }
}

pub fn cmd_split_file(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: split-file <file> <size>  (e.g. 1MB, 64KB)");
        return 1;
    }
    let chunk_sz = match parse_size_bytes(&toks[1]) {
        Some(n) if n > 0 => n,
        _ => {
            let _ = writeln!(stderr, "Invalid chunk size: {}", toks[1]);
            return 1;
        }
    };
    let src = state.resolve_path(&toks[0]);
    let data = match fs::read(&src) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[0], e);
            return 1;
        }
    };
    let mut parts = 0usize;
    for (i, ch) in data.chunks(chunk_sz).enumerate() {
        let p = PathBuf::from(format!("{}.part{:03}", src.to_string_lossy(), i + 1));
        if let Err(e) = fs::write(&p, ch) {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
        parts += 1;
    }
    let _ = writeln!(stdout, "Split into {} part(s).", parts);
    0
}

pub fn cmd_join_files(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: join-files <out> <part1> [part2...]");
        return 1;
    }
    let out_path = state.resolve_path(&toks[0]);
    let mut buf = Vec::new();
    for p in &toks[1..] {
        match fs::read(state.resolve_path(p)) {
            Ok(d) => buf.extend_from_slice(&d),
            Err(e) => {
                let _ = writeln!(stderr, "{}: {}", p, e);
                return 1;
            }
        }
    }
    match fs::write(&out_path, &buf) {
        Ok(_) => {
            let _ = writeln!(stdout, "Joined {} bytes into {}", buf.len(), toks[0]);
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            1
        }
    }
}

pub fn cmd_flatten(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let mut toks = tokenize_args(args_raw);
    let dry = toks.iter().any(|t| t == "--dry-run");
    toks.retain(|t| t != "--dry-run");
    let root = toks.first().map(|s| state.resolve_path(s)).unwrap_or_else(|| state.cwd.clone());
    let mut files = Vec::new();
    collect_files(&root, &mut files);
    let mut moved = 0usize;
    for (p, _) in files {
        if p.parent() == Some(&root) {
            continue;
        }
        if let Some(name) = p.file_name() {
            let dst = root.join(name);
            if dry {
                let _ = writeln!(stdout, "[dry-run] {} -> {}", p.display(), dst.display());
            } else if fs::rename(&p, &dst).is_ok() {
                moved += 1;
            }
        }
    }
    if !dry {
        let _ = writeln!(stdout, "Flattened {} file(s).", moved);
    }
    0
}

pub fn cmd_count_ext(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let root = if args_raw.trim().is_empty() {
        state.cwd.clone()
    } else {
        state.resolve_path(args_raw.trim())
    };
    let mut files = Vec::new();
    collect_files(&root, &mut files);
    let mut map: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    for (p, sz) in files {
        let ext = p
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))
            .unwrap_or_else(|| "(none)".to_string());
        let entry = map.entry(ext).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += sz;
    }
    for (ext, (cnt, sz)) in map {
        let _ = writeln!(stdout, "{:<12} {:>6} file(s)  {:>10}", ext, cnt, fmt_bytes(sz));
    }
    0
}

pub fn cmd_json_get(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: json-get <key> [file]");
        return 1;
    }
    let key = toks[0].split('.').last().unwrap_or(&toks[0]);
    let text = match read_input_text(toks.get(1).map(|s| s.as_str()), state, stdin_data) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    };
    let needle = format!("\"{}\"", key);
    if let Some(pos) = text.find(&needle) {
        let after = text[pos + needle.len()..].trim_start();
        if let Some(v) = after.strip_prefix(':') {
            let v = v.trim_start();
            let val = if let Some(rest) = v.strip_prefix('"') {
                rest.split('"').next().unwrap_or("").to_string()
            } else {
                v.split([',', '}', ']', '\n', '\r']).next().unwrap_or("").trim().to_string()
            };
            let _ = writeln!(stdout, "{}", val);
            return 0;
        }
    }
    let _ = writeln!(stderr, "Key not found: {}", toks[0]);
    1
}

pub fn cmd_toml2json(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let text = match read_input_text(toks.first().map(|s| s.as_str()), state, stdin_data) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    };
    let mut pairs = Vec::new();
    let mut section = String::new();
    for raw in text.lines() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].trim().to_string();
        } else if let Some((k, v)) = l.split_once('=') {
            let fk = if section.is_empty() {
                k.trim().to_string()
            } else {
                format!("{}.{}", section, k.trim())
            };
            let tv = v.trim();
            let jv = if tv.starts_with('"') || tv == "true" || tv == "false" || tv.parse::<f64>().is_ok() {
                tv.to_string()
            } else {
                format!("\"{}\"", tv.replace('"', "\\\""))
            };
            pairs.push(format!("  \"{}\": {}", fk, jv));
        }
    }
    let _ = writeln!(stdout, "{{\n{}\n}}", pairs.join(",\n"));
    0
}

pub fn cmd_env2json(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let mut entries: Vec<(&str, &str)> = state
        .env_map
        .values()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    entries.sort_by_key(|(k, _)| k.to_ascii_lowercase());
    let lines: Vec<String> = entries
        .into_iter()
        .map(|(k, v)| {
            format!(
                "  \"{}\": \"{}\"",
                k.replace('\\', "\\\\").replace('"', "\\\""),
                v.replace('\\', "\\\\").replace('"', "\\\"")
            )
        })
        .collect();
    let _ = writeln!(stdout, "{{\n{}\n}}", lines.join(",\n"));
    0
}

pub fn cmd_wrap(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let width: usize = args_raw.trim().parse().unwrap_or(80).max(10);
    let text = stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default();
    for line in text.lines() {
        let mut col = 0usize;
        for word in line.split_whitespace() {
            if col > 0 && col + 1 + word.len() > width {
                let _ = writeln!(stdout);
                col = 0;
            }
            if col > 0 {
                let _ = write!(stdout, " ");
                col += 1;
            }
            let _ = write!(stdout, "{}", word);
            col += word.len();
        }
        let _ = writeln!(stdout);
    }
    0
}

pub fn cmd_indent(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let n: usize = args_raw.trim().parse().unwrap_or(2);
    let pad = " ".repeat(n);
    let text = stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default();
    for line in text.lines() {
        let _ = writeln!(stdout, "{}{}", pad, line);
    }
    0
}

pub fn cmd_strip_empty(
    _args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let text = stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default();
    for line in text.lines() {
        if !line.trim().is_empty() {
            let _ = writeln!(stdout, "{}", line);
        }
    }
    0
}

pub fn cmd_freq(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let text = match read_input_text(toks.first().map(|s| s.as_str()), state, stdin_data) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for w in text.split_whitespace() {
        *counts.entry(w.to_ascii_lowercase()).or_insert(0) += 1;
    }
    let mut items: Vec<(String, usize)> = counts.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (w, c) in items.into_iter().take(50) {
        let _ = writeln!(stdout, "{:>6}  {}", c, w);
    }
    0
}

pub fn cmd_diff_words(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: diff-words \"<textA>\" \"<textB>\"");
        return 1;
    }
    let a: Vec<&str> = toks[0].split_whitespace().collect();
    let b: Vec<&str> = toks[1].split_whitespace().collect();
    let max = a.len().max(b.len());
    let mut out = Vec::new();
    for i in 0..max {
        match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) if x == y => out.push(x.to_string()),
            (Some(x), Some(y)) => {
                out.push(state.color_code("31", &format!("[-{}]", x)));
                out.push(state.color_code("32", &format!("[+{}]", y)));
            }
            (Some(x), None) => out.push(state.color_code("31", &format!("[-{}]", x))),
            (None, Some(y)) => out.push(state.color_code("32", &format!("[+{}]", y))),
            (None, None) => {}
        }
    }
    let _ = writeln!(stdout, "{}", out.join(" "));
    0
}

pub fn cmd_template(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: template <file> [KEY=VAL ...]");
        return 1;
    }
    let mut text = match fs::read_to_string(state.resolve_path(&toks[0])) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "{}: {}", toks[0], e);
            return 1;
        }
    };
    for pair in &toks[1..] {
        if let Some((k, v)) = pair.split_once('=') {
            text = text.replace(&format!("{{{{{}}}}}", k), v);
        }
    }
    for (k, v) in state.env_map.values() {
        text = text.replace(&format!("{{{{{}}}}}", k), v);
    }
    let _ = write!(stdout, "{}", text);
    0
}

pub fn cmd_case(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: case <camel|snake|kebab|pascal> <text>");
        return 1;
    }
    let mode = toks[0].to_ascii_lowercase();
    let raw = if toks.len() > 1 {
        toks[1..].join(" ")
    } else {
        stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default()
    };
    let words: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let res = match mode.as_str() {
        "snake" => words.join("_"),
        "kebab" => words.join("-"),
        "pascal" => words
            .iter()
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) => format!("{}{}", f.to_ascii_uppercase(), c.as_str()),
                    None => String::new(),
                }
            })
            .collect::<String>(),
        "camel" => words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == 0 {
                    w.clone()
                } else {
                    let mut c = w.chars();
                    match c.next() {
                        Some(f) => format!("{}{}", f.to_ascii_uppercase(), c.as_str()),
                        None => String::new(),
                    }
                }
            })
            .collect::<String>(),
        _ => {
            let _ = writeln!(stderr, "Unknown mode: {} (use camel|snake|kebab|pascal)", mode);
            return 1;
        }
    };
    let _ = writeln!(stdout, "{}", res);
    0
}

pub fn cmd_jwt(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tok = if !args_raw.trim().is_empty() {
        args_raw.trim().to_string()
    } else {
        stdin_data.map(|d| String::from_utf8_lossy(d).trim().to_string()).unwrap_or_default()
    };
    let parts: Vec<&str> = tok.split('.').collect();
    if parts.len() < 2 {
        let _ = writeln!(stderr, "jwt: invalid token");
        return 1;
    }
    let hdr = b64_decode_url(parts[0]).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let pay = b64_decode_url(parts[1]).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let _ = writeln!(stdout, "Header:\n  {}\nPayload:\n  {}", hdr, pay);
    0
}

pub fn cmd_hmac(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    let (key, msg) = if toks.len() >= 3 && toks[0].eq_ignore_ascii_case("sha256") {
        (&toks[1], toks[2..].join(" "))
    } else if toks.len() >= 2 {
        (&toks[0], toks[1..].join(" "))
    } else {
        let _ = writeln!(stderr, "Usage: hmac [sha256] <key> <message>");
        return 1;
    };
    let digest = hmac_sha256(key.as_bytes(), msg.as_bytes());
    let _ = writeln!(stdout, "{}", hex_encode(&digest));
    0
}

pub fn cmd_entropy(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let bytes = if !args_raw.trim().is_empty() {
        let p = state.resolve_path(args_raw.trim());
        if p.is_file() {
            fs::read(p).unwrap_or_default()
        } else {
            args_raw.trim().as_bytes().to_vec()
        }
    } else {
        stdin_data.unwrap_or(&[]).to_vec()
    };
    if bytes.is_empty() {
        let _ = writeln!(stdout, "0.00 bits/byte");
        return 0;
    }
    let mut freq = [0usize; 256];
    for &b in &bytes {
        freq[b as usize] += 1;
    }
    let len = bytes.len() as f64;
    let mut h = 0.0_f64;
    for &c in &freq {
        if c > 0 {
            let p = c as f64 / len;
            h -= p * p.log2();
        }
    }
    let _ = writeln!(stdout, "{:.4} bits/byte  (total ~{:.1} bits)", h, h * len);
    0
}

pub fn cmd_urlencode_d(
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let raw = if !args_raw.is_empty() {
        args_raw.to_string()
    } else {
        stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default()
    };
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(hex_s) = std::str::from_utf8(&b[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex_s, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        } else if b[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    let _ = writeln!(stdout, "{}", String::from_utf8_lossy(&out));
    0
}

pub fn cmd_html_esc(
    unesc: bool,
    args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let raw = if !args_raw.is_empty() {
        args_raw.to_string()
    } else {
        stdin_data.map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default()
    };
    let out = if unesc {
        raw.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&")
    } else {
        raw.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
    };
    let _ = writeln!(stdout, "{}", out);
    0
}

fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next()?;
    let mut it = core.split('.');
    let maj = it.next()?.parse().ok()?;
    let min = it.next().unwrap_or("0").parse().ok()?;
    let pat = it.next().unwrap_or("0").parse().ok()?;
    Some((maj, min, pat))
}

pub fn cmd_semver(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: semver <v1> <v2>");
        return 1;
    }
    match (parse_semver(&toks[0]), parse_semver(&toks[1])) {
        (Some(a), Some(b)) => {
            let op = match a.cmp(&b) {
                std::cmp::Ordering::Less => "<",
                std::cmp::Ordering::Equal => "=",
                std::cmp::Ordering::Greater => ">",
            };
            let _ = writeln!(stdout, "{} {} {}", toks[0], op, toks[1]);
            0
        }
        _ => {
            let _ = writeln!(stderr, "Invalid semver string.");
            1
        }
    }
}

pub fn cmd_scratch(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    AppConfig::ensure_dirs();
    let path = match AppConfig::app_dir() {
        Some(d) => d.join("scratch.txt"),
        None => {
            let _ = writeln!(stderr, "scratch: app dir unavailable");
            return 1;
        }
    };
    if args_raw.trim().eq_ignore_ascii_case("clear") {
        let _ = fs::write(&path, "");
        let _ = writeln!(stdout, "Scratchpad cleared.");
        return 0;
    }
    if !args_raw.trim().is_empty() {
        let mut f = fs::OpenOptions::new().create(true).append(true).open(&path);
        if let Ok(ref mut file) = f {
            let _ = writeln!(file, "{}", args_raw.trim());
        }
        let _ = writeln!(stdout, "Appended to {}", path.display());
        return 0;
    }
    let body = fs::read_to_string(&path).unwrap_or_default();
    if body.is_empty() {
        let _ = writeln!(stdout, "Scratchpad empty ({}). Use: scratch <text>", path.display());
    } else {
        let _ = write!(stdout, "{}", body);
    }
    0
}

pub fn cmd_cheat(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let topic = args_raw.trim().to_ascii_lowercase();
    let card = match topic.as_str() {
        "git" => "git status | git add -A | git commit -m \"msg\" | git push | git log --oneline -n 10",
        "regex" => ". any | \\d digit | \\w word | \\s space | ^ start | $ end | + 1+ | * 0+ | ? 0-1",
        "ansi" => "ESC[0m reset | ESC[1m bold | ESC[31m red | ESC[32m green | ESC[34m blue | ESC[36m cyan",
        "cron" => "min(0-59) hour(0-23) dom(1-31) mon(1-12) dow(0-6)\nExample: */15 * * * * = every 15 min",
        "http" => "200 OK | 201 Created | 301 Moved | 400 Bad Req | 401 Unauth | 403 Forbidden | 404 Not Found | 500 Server Err",
        _ => "Topics: git, regex, ansi, cron, http\nUsage: cheat <topic>",
    };
    let _ = writeln!(stdout, "{}", card);
    0
}

pub fn cmd_cron_next(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 5 {
        let _ = writeln!(stderr, "Usage: cron-next <min> <hour> <dom> <mon> <dow> [count=5]");
        return 1;
    }
    let count: usize = toks.get(5).and_then(|s| s.parse().ok()).unwrap_or(5).clamp(1, 20);
    let field_match = |spec: &str, val: u32| -> bool {
        if spec == "*" {
            return true;
        }
        if let Some(step) = spec.strip_prefix("*/") {
            return step.parse::<u32>().ok().map(|s| s > 0 && val % s == 0).unwrap_or(false);
        }
        spec.split(',').any(|part| part.parse::<u32>().ok() == Some(val))
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let mut ts = (now / 60 + 1) * 60;
    let mut hits = 0usize;
    let limit = ts + 60 * 60 * 24 * 366;
    while ts < limit && hits < count {
        let mins_total = ts / 60;
        let min = (mins_total % 60) as u32;
        let hour = ((mins_total / 60) % 24) as u32;
        let dow = ((ts / 86400 + 4) % 7) as u32;
        if field_match(&toks[0], min)
            && field_match(&toks[1], hour)
            && field_match(&toks[4], dow)
        {
            let _ = writeln!(stdout, "epoch {}  (UTC {:02}:{:02}, dow {})", ts, hour, min, dow);
            hits += 1;
        }
        ts += 60;
    }
    0
}

pub fn cmd_unit(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 3 {
        let _ = writeln!(stderr, "Usage: unit <val> <from> <to>  (e.g. unit 5 gb mb, unit 100 c f, unit 10 km mi)");
        return 1;
    }
    let val: f64 = match toks[0].parse() {
        Ok(v) => v,
        Err(_) => {
            let _ = writeln!(stderr, "Invalid number: {}", toks[0]);
            return 1;
        }
    };
    let from = toks[1].to_ascii_lowercase();
    let to = toks[2].to_ascii_lowercase();
    let bytes_factor = |u: &str| match u {
        "b" => Some(1.0),
        "kb" => Some(1000.0),
        "mb" => Some(1e6),
        "gb" => Some(1e9),
        "tb" => Some(1e12),
        "kib" => Some(1024.0),
        "mib" => Some(1024.0 * 1024.0),
        "gib" => Some(1024.0 * 1024.0 * 1024.0),
        _ => None,
    };
    let len_factor = |u: &str| match u {
        "m" => Some(1.0),
        "km" => Some(1000.0),
        "cm" => Some(0.01),
        "mm" => Some(0.001),
        "in" => Some(0.0254),
        "ft" => Some(0.3048),
        "mi" => Some(1609.344),
        _ => None,
    };
    let time_factor = |u: &str| match u {
        "ms" => Some(0.001),
        "s" | "sec" => Some(1.0),
        "min" => Some(60.0),
        "h" | "hr" => Some(3600.0),
        "d" | "day" => Some(86400.0),
        _ => None,
    };
    let out = if let (Some(a), Some(b)) = (bytes_factor(&from), bytes_factor(&to)) {
        Some(val * a / b)
    } else if let (Some(a), Some(b)) = (len_factor(&from), len_factor(&to)) {
        Some(val * a / b)
    } else if let (Some(a), Some(b)) = (time_factor(&from), time_factor(&to)) {
        Some(val * a / b)
    } else if from == "c" && to == "f" {
        Some(val * 9.0 / 5.0 + 32.0)
    } else if from == "f" && to == "c" {
        Some((val - 32.0) * 5.0 / 9.0)
    } else if from == "c" && to == "k" {
        Some(val + 273.15)
    } else if from == "k" && to == "c" {
        Some(val - 273.15)
    } else {
        None
    };
    match out {
        Some(v) => {
            let _ = writeln!(stdout, "{:.4} {}", v, to);
            0
        }
        None => {
            let _ = writeln!(stderr, "Unsupported conversion: {} -> {}", from, to);
            1
        }
    }
}

pub fn cmd_matrix(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let frames: usize = args_raw.trim().parse().unwrap_or(40).clamp(5, 300);
    let (cols, _) = win32::console_size();
    let w = cols.min(80).max(20);
    let mut seed: u64 = win32::uptime_secs().wrapping_add(0x9e3779b9);
    let glyphs = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ$#@%";
    for _ in 0..frames {
        let mut line = String::with_capacity(w);
        for _ in 0..w {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r = (seed >> 32) as usize;
            if r % 5 == 0 {
                line.push(glyphs[r % glyphs.len()] as char);
            } else {
                line.push(' ');
            }
        }
        let _ = writeln!(stdout, "\x1b[32m{}\x1b[0m", line);
        let _ = stdout.flush();
        std::thread::sleep(Duration::from_millis(45));
    }
    0
}

pub fn cmd_alias_save(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    AppConfig::ensure_dirs();
    let path = match AppConfig::app_dir() {
        Some(d) => d.join("aliases.txt"),
        None => {
            let _ = writeln!(stderr, "alias-save: app dir unavailable");
            return 1;
        }
    };
    let mut body = String::new();
    let mut keys: Vec<&String> = state.aliases.keys().collect();
    keys.sort();
    for k in keys {
        if let Some(v) = state.aliases.get(k) {
            body.push_str(&format!("{}={}\n", k, v));
        }
    }
    match fs::write(&path, body) {
        Ok(_) => {
            let _ = writeln!(stdout, "Saved {} alias(es) to {}", state.aliases.len(), path.display());
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "alias-save: {}", e);
            1
        }
    }
}
