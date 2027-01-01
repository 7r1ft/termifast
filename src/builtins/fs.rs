use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::parser::{tokenize_args, wildcard_match};
use crate::state::{drive_letter_of, strip_verbatim_prefix, ShellState};
use crate::win32;

fn fmt_commas(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut parts = Vec::new();
    while n > 0 {
        parts.push(format!("{:03}", n % 1000));
        n /= 1000;
    }
    parts.reverse();
    if let Some(first) = parts.first_mut() {
        *first = first.trim_start_matches('0').to_string();
    }
    parts.join(",")
}

fn fmt_mtime(time: Option<SystemTime>) -> String {
    let secs = time
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let tod = secs % 86_400;
    let hour24 = tod / 3600;
    let minute = (tod % 3600) / 60;
    let ampm = if hour24 >= 12 { "PM" } else { "AM" };
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:02}/{:02}/{:04}  {:02}:{:02} {}", m, d, year, hour12, minute, ampm)
}

fn expand_glob(state: &ShellState, raw_pattern: &str) -> (PathBuf, String) {
    let cleaned = raw_pattern.trim_matches('"');
    let has_wild = cleaned.contains('*') || cleaned.contains('?');
    if !has_wild {
        let p = state.resolve_path(cleaned);
        if p.is_dir() {
            return (p, "*".to_string());
        }
        if let (Some(parent), Some(name)) = (p.parent(), p.file_name()) {
            if !parent.as_os_str().is_empty() {
                return (parent.to_path_buf(), name.to_string_lossy().into_owned());
            }
        }
        return (state.cwd.clone(), cleaned.to_string());
    }

    if let Some(sep) = cleaned.rfind(['\\', '/']) {
        let dir_part = if sep == 0 {
            "\\"
        } else {
            &cleaned[..sep]
        };
        let pat = &cleaned[sep + 1..];
        let dir = state.resolve_path(dir_part);
        let pat_str = if pat.is_empty() { "*" } else { pat };
        (dir, pat_str.to_string())
    } else {
        (state.cwd.clone(), cleaned.to_string())
    }
}

fn expand_matching_files(state: &ShellState, raw_pattern: &str) -> Vec<PathBuf> {
    let cleaned = raw_pattern.trim_matches('"');
    if !cleaned.contains('*') && !cleaned.contains('?') {
        return vec![state.resolve_path(cleaned)];
    }
    let (dir, pat) = expand_glob(state, cleaned);
    let mut matches = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if wildcard_match(&pat, &name) {
                matches.push(entry.path());
            }
        }
    }
    matches.sort();
    matches
}

pub fn cmd_cd(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.is_empty() {
        let _ = writeln!(stdout, "{}", state.cwd_display());
        return 0;
    }

    let mut switch_drive = false;
    let mut rest = trimmed;
    let lower = rest.to_ascii_lowercase();
    if lower == "/d" {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    if let Some(after) = lower.strip_prefix("/d ") {
        switch_drive = true;
        rest = rest[rest.len() - after.len()..].trim();
    } else if rest.len() >= 2 && rest[..2].eq_ignore_ascii_case("/d") {
        let ch = rest.as_bytes().get(2).copied().unwrap_or(b' ');
        if ch.is_ascii_whitespace() {
            switch_drive = true;
            rest = rest[2..].trim();
        }
    }

    let target_str = rest.trim_matches('"');
    if target_str.is_empty() {
        let _ = writeln!(stdout, "{}", state.cwd_display());
        return 0;
    }

    if target_str == "%1" || target_str.starts_with("%1\\") || target_str.starts_with("%1/") {
        if let Some(home) = state.get_env("USERPROFILE").or_else(|| state.get_env("HOME")) {
            let mut p = PathBuf::from(home);
            let sub = target_str[2..].trim_start_matches(['\\', '/']);
            if !sub.is_empty() {
                p = p.join(sub);
            }
            if let Err(e) = state.set_cwd(&p) {
                let _ = writeln!(stderr, "The system cannot find the path specified. ({})", e);
                return 1;
            }
            return 0;
        }
        let _ = writeln!(stderr, "USERPROFILE/HOME is not defined.");
        return 1;
    }

    if target_str == "%2" || target_str.starts_with("%2\\") || target_str.starts_with("%2/") {
        crate::config::AppConfig::ensure_dirs();
        if let Some(app) = crate::config::AppConfig::app_dir() {
            let mut p = app;
            let sub = target_str[2..].trim_start_matches(['\\', '/']);
            if !sub.is_empty() {
                p = p.join(sub);
            }
            if let Err(e) = state.set_cwd(&p) {
                let _ = writeln!(stderr, "The system cannot find the path specified. ({})", e);
                return 1;
            }
            return 0;
        }
        let _ = writeln!(stderr, "LOCALAPPDATA is not defined.");
        return 1;
    }

    if target_str.len() == 2
        && target_str.as_bytes()[0].is_ascii_alphabetic()
        && target_str.as_bytes()[1] == b':'
    {
        let d = target_str.as_bytes()[0].to_ascii_uppercase() as char;
        let dir = state
            .drive_dirs
            .get(&d)
            .cloned()
            .unwrap_or_else(|| PathBuf::from(format!("{}:\\", d)));
        if switch_drive {
            if let Err(e) = state.set_cwd(&dir) {
                let _ = writeln!(stderr, "The system cannot find the path specified. ({})", e);
                return 1;
            }
        } else {
            let _ = writeln!(stdout, "{}", strip_verbatim_prefix(dir).to_string_lossy());
        }
        return 0;
    }

    let target = state.resolve_path(target_str);
    let cur_drive = drive_letter_of(&state.cwd);
    let tgt_drive = drive_letter_of(&target);

    if !target.exists() {
        let _ = writeln!(stderr, "The system cannot find the path specified.");
        return 1;
    }
    if !target.is_dir() {
        let _ = writeln!(stderr, "The directory name is invalid.");
        return 1;
    }

    if !switch_drive && cur_drive.is_some() && tgt_drive.is_some() && cur_drive != tgt_drive {
        if let Some(d) = tgt_drive {
            let canon = fs::canonicalize(&target)
                .map(strip_verbatim_prefix)
                .unwrap_or(target);
            state.drive_dirs.insert(d, canon);
        }
        return 0;
    }

    if let Err(e) = state.set_cwd(&target) {
        let _ = writeln!(stderr, "The system cannot find the path specified. ({})", e);
        return 1;
    }
    0
}

#[derive(Default)]
struct DirOpts {
    bare: bool,
    wide: bool,
    recurse: bool,
    lower: bool,
    no_commas: bool,
    sort_spec: String,
    attr_include: u32,
    attr_exclude: u32,
    has_attr_filter: bool,
}

struct DirEntryInfo {
    name: String,
    is_dir: bool,
    size: u64,
    mtime: Option<SystemTime>,
    attr: u32,
}

pub fn cmd_dir(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut opts = DirOpts::default();
    let mut targets: Vec<String> = Vec::new();

    for tok in tokens {
        if tok.starts_with('/') && tok.len() >= 2 && !Path::new(&tok).exists() {
            let flag = tok[1..].to_ascii_lowercase();
            if flag == "b" {
                opts.bare = true;
            } else if flag == "w" || flag == "d" {
                opts.wide = true;
            } else if flag == "s" {
                opts.recurse = true;
            } else if flag == "l" {
                opts.lower = true;
            } else if flag == "-c" {
                opts.no_commas = true;
            } else if flag == "o" {
                opts.sort_spec = "gn".to_string();
            } else if let Some(spec) = flag.strip_prefix("o:") {
                opts.sort_spec = spec.to_string();
            } else if flag == "a" {
                opts.has_attr_filter = true;
                opts.attr_include = 0;
                opts.attr_exclude = 0;
            } else if let Some(spec) = flag.strip_prefix("a:") {
                opts.has_attr_filter = true;
                let mut neg = false;
                for c in spec.chars() {
                    if c == '-' {
                        neg = true;
                        continue;
                    }
                    let bit = match c {
                        'd' => win32::FILE_ATTRIBUTE_DIRECTORY,
                        'h' => win32::FILE_ATTRIBUTE_HIDDEN,
                        's' => win32::FILE_ATTRIBUTE_SYSTEM,
                        'r' => win32::FILE_ATTRIBUTE_READONLY,
                        'a' => win32::FILE_ATTRIBUTE_ARCHIVE,
                        _ => 0,
                    };
                    if neg {
                        opts.attr_exclude |= bit;
                    } else {
                        opts.attr_include |= bit;
                    }
                    neg = false;
                }
            } else if flag == "?" {
                let _ = writeln!(
                    stdout,
                    "Displays a list of files and subdirectories in a directory.\n\nDIR [path][filename] [/A[[:]attributes]] [/B] [/L] [/O[[:]sortorder]] [/S] [/W] [/-C]"
                );
                return 0;
            }
        } else {
            targets.push(tok);
        }
    }

    if targets.is_empty() {
        targets.push("*".to_string());
    }

    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    let mut printed_header = false;
    let mut any_match = false;

    for raw_t in &targets {
        let (dir, pat) = expand_glob(state, raw_t);
        if !dir.exists() {
            let _ = writeln!(stderr, "File Not Found");
            return 1;
        }
        if !opts.bare && !printed_header {
            print_vol_header(&dir, stdout);
            printed_header = true;
        }
        let (f_count, b_count, matched) = list_dir_recursive(&dir, &pat, &opts, state, stdout);
        total_files += f_count;
        total_bytes += b_count;
        if matched {
            any_match = true;
        }
    }

    if !any_match {
        let _ = writeln!(stderr, "File Not Found");
        return 1;
    }

    if !opts.bare && opts.recurse {
        let _ = writeln!(stdout, "\n     Total Files Listed:");
        let byte_str = if opts.no_commas {
            total_bytes.to_string()
        } else {
            fmt_commas(total_bytes)
        };
        let _ = writeln!(
            stdout,
            "{:>16} File(s) {:>14} bytes",
            fmt_commas(total_files),
            byte_str
        );
    }

    if !opts.bare {
        if let Some(d) = drive_letter_of(&state.cwd) {
            if let Some((free, _)) = win32::get_disk_free_space(&format!("{}:\\", d)) {
                let _ = writeln!(
                    stdout,
                    "{:>31} bytes free",
                    fmt_commas(free)
                );
            }
        }
    }

    0
}

fn print_vol_header(dir: &Path, stdout: &mut dyn Write) {
    if let Some(d) = drive_letter_of(dir) {
        let root = format!("{}:\\", d);
        if let Some((label, serial, _)) = win32::get_volume_info(&root) {
            if label.is_empty() {
                let _ = writeln!(stdout, " Volume in drive {} has no label.", d);
            } else {
                let _ = writeln!(stdout, " Volume in drive {} is {}", d, label);
            }
            let hi = (serial >> 16) & 0xFFFF;
            let lo = serial & 0xFFFF;
            let _ = writeln!(stdout, " Volume Serial Number is {:04X}-{:04X}", hi, lo);
        }
    }
}

fn list_dir_recursive(
    dir: &Path,
    pat: &str,
    opts: &DirOpts,
    state: &ShellState,
    stdout: &mut dyn Write,
) -> (u64, u64, bool) {
    let mut entries = Vec::new();
    let mut subdirs = Vec::new();

    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return (0, 0, false),
    };

    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        let attr = win32::get_file_attributes(&path).unwrap_or(0);
        let is_dir = (attr & win32::FILE_ATTRIBUTE_DIRECTORY) != 0;

        if is_dir && opts.recurse {
            subdirs.push(path.clone());
        }

        if !wildcard_match(pat, &name) {
            continue;
        }

        if opts.has_attr_filter {
            if (attr & opts.attr_include) != opts.attr_include {
                continue;
            }
            if (attr & opts.attr_exclude) != 0 {
                continue;
            }
        } else {
            if (attr & (win32::FILE_ATTRIBUTE_HIDDEN | win32::FILE_ATTRIBUTE_SYSTEM)) != 0 {
                continue;
            }
        }

        let meta = e.metadata().ok();
        let size = if is_dir {
            0
        } else {
            meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        let mtime = meta.and_then(|m| m.modified().ok());
        entries.push(DirEntryInfo {
            name: if opts.lower {
                name.to_ascii_lowercase()
            } else {
                name
            },
            is_dir,
            size,
            mtime,
            attr,
        });
    }

    sort_dir_entries(&mut entries, &opts.sort_spec);

    let mut file_count = 0u64;
    let mut dir_count = 0u64;
    let mut total_bytes = 0u64;

    if !entries.is_empty() && !opts.bare {
        let _ = writeln!(
            stdout,
            "\n Directory of {}\n",
            strip_verbatim_prefix(dir.to_path_buf()).to_string_lossy()
        );
    }

    if opts.bare {
        for e in &entries {
            if opts.recurse {
                let _ = writeln!(
                    stdout,
                    "{}",
                    strip_verbatim_prefix(dir.join(&e.name)).to_string_lossy()
                );
            } else {
                let _ = writeln!(stdout, "{}", e.name);
            }
            if e.is_dir {
                dir_count += 1;
            } else {
                file_count += 1;
                total_bytes += e.size;
            }
        }
    } else if opts.wide {
        let (cols, _) = win32::console_size();
        let max_len = entries
            .iter()
            .map(|e| e.name.len() + if e.is_dir { 2 } else { 0 })
            .max()
            .unwrap_or(10)
            + 2;
        let per_row = (cols / max_len.max(1)).max(1);
        for (idx, e) in entries.iter().enumerate() {
            let label = if e.is_dir {
                format!("[{}]", e.name)
            } else {
                e.name.clone()
            };
            let padded = format!("{:<width$}", label, width = max_len);
            let styled = style_entry(state, &padded, e);
            let _ = write!(stdout, "{}", styled);
            if (idx + 1) % per_row == 0 || idx + 1 == entries.len() {
                let _ = writeln!(stdout);
            }
            if e.is_dir {
                dir_count += 1;
            } else {
                file_count += 1;
                total_bytes += e.size;
            }
        }
    } else {
        for e in &entries {
            let ts = fmt_mtime(e.mtime);
            let styled_name = style_entry(state, &e.name, e);
            if e.is_dir {
                let _ = writeln!(stdout, "{}    <DIR>          {}", ts, styled_name);
                dir_count += 1;
            } else {
                let sz_str = if opts.no_commas {
                    e.size.to_string()
                } else {
                    fmt_commas(e.size)
                };
                let _ = writeln!(stdout, "{}    {:>14} {}", ts, sz_str, styled_name);
                file_count += 1;
                total_bytes += e.size;
            }
        }
    }

    if !opts.bare && !entries.is_empty() {
        let byte_str = if opts.no_commas {
            total_bytes.to_string()
        } else {
            fmt_commas(total_bytes)
        };
        let _ = writeln!(
            stdout,
            "{:>16} File(s) {:>14} bytes",
            fmt_commas(file_count),
            byte_str
        );
        if !opts.recurse {
            let _ = writeln!(stdout, "{:>16} Dir(s)", fmt_commas(dir_count));
        }
    }

    let mut matched = !entries.is_empty();
    if opts.recurse {
        subdirs.sort();
        for sd in subdirs {
            let (f, b, m) = list_dir_recursive(&sd, pat, opts, state, stdout);
            file_count += f;
            total_bytes += b;
            if m {
                matched = true;
            }
        }
    }

    (file_count, total_bytes, matched)
}

fn style_entry(state: &ShellState, display: &str, e: &DirEntryInfo) -> String {
    if !state.color_enabled {
        return display.to_string();
    }
    if e.is_dir {
        match crate::config::resolve_dir_ansi(&state.config.dir_color) {
            Some(code) => state.color_code(&code, display),
            None => display.to_string(),
        }
    } else {
        let lower = e.name.to_ascii_lowercase();
        if lower.ends_with(".exe")
            || lower.ends_with(".cmd")
            || lower.ends_with(".bat")
            || lower.ends_with(".com")
            || lower.ends_with(".ps1")
        {
            state.color_code("1;32", display)
        } else if (e.attr & win32::FILE_ATTRIBUTE_HIDDEN) != 0 {
            state.color_code("2", display)
        } else {
            display.to_string()
        }
    }
}

fn sort_dir_entries(entries: &mut [DirEntryInfo], spec: &str) {
    if spec.is_empty() {
        return;
    }
    let mut keys: Vec<(bool, char)> = Vec::new();
    let mut rev = false;
    for c in spec.chars() {
        if c == '-' {
            rev = true;
            continue;
        }
        keys.push((rev, c));
        rev = false;
    }
    entries.sort_by(|a, b| {
        for &(r, k) in &keys {
            let ord = match k {
                'g' => b.is_dir.cmp(&a.is_dir),
                'n' => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                's' => a.size.cmp(&b.size),
                'd' => a.mtime.cmp(&b.mtime),
                'e' => {
                    let ea = Path::new(&a.name)
                        .extension()
                        .map(|x| x.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    let eb = Path::new(&b.name)
                        .extension()
                        .map(|x| x.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    ea.cmp(&eb)
                }
                _ => std::cmp::Ordering::Equal,
            };
            let ord = if r { ord.reverse() } else { ord };
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        std::cmp::Ordering::Equal
    });
}

pub fn cmd_mkdir(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let mut rc = 0;
    for tok in tokens {
        let p = state.resolve_path(&tok);
        if let Err(e) = fs::create_dir_all(&p) {
            let _ = writeln!(stderr, "A subdirectory or file {} already exists or cannot be created ({}).", tok, e);
            rc = 1;
        }
    }
    rc
}

pub fn cmd_rmdir(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut recurse = false;
    let mut targets = Vec::new();
    for tok in tokens {
        if tok.eq_ignore_ascii_case("/s") {
            recurse = true;
        } else if tok.eq_ignore_ascii_case("/q") {
        } else {
            targets.push(tok);
        }
    }
    if targets.is_empty() {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let mut rc = 0;
    for t in targets {
        let p = state.resolve_path(&t);
        if !p.exists() {
            let _ = writeln!(stderr, "The system cannot find the file specified.");
            rc = 1;
            continue;
        }
        let res = if recurse {
            fs::remove_dir_all(&p)
        } else {
            fs::remove_dir(&p)
        };
        if let Err(e) = res {
            let _ = writeln!(stderr, "{}: {}", t, e);
            rc = 1;
        }
    }
    rc
}

pub fn cmd_type(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.is_empty() {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let mut rc = 0;
    let mut buf = vec![0u8; 64 * 1024];
    for tok in tokens {
        let files = expand_matching_files(state, &tok);
        if files.is_empty() {
            let _ = writeln!(stderr, "The system cannot find the file specified.");
            rc = 1;
            continue;
        }
        let multi = files.len() > 1;
        for f in files {
            match File::open(&f) {
                Ok(mut file) => {
                    if multi {
                        let _ = writeln!(stderr, "\n{}\n", f.to_string_lossy());
                    }
                    loop {
                        match file.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                let _ = stdout.write_all(&buf[..n]);
                            }
                            Err(e) => {
                                let _ = writeln!(stderr, "{}", e);
                                rc = 1;
                                break;
                            }
                        }
                    }
                }
                Err(_) => {
                    let _ = writeln!(stderr, "The system cannot find the file specified.");
                    rc = 1;
                }
            }
        }
    }
    rc
}

pub fn cmd_copy(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut args = Vec::new();
    for t in tokens {
        if t.starts_with('/') && t.len() <= 3 {
            continue;
        }
        args.push(t);
    }
    if args.is_empty() {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }

    let src_spec = &args[0];
    let dst_spec = args.get(1).map(|s| s.as_str());

    if src_spec.contains('+') {
        let parts: Vec<&str> = src_spec.split('+').collect();
        let dest = match dst_spec {
            Some(d) => state.resolve_path(d),
            None => state.resolve_path(parts[0]),
        };
        let mut out_file = match File::create(&dest) {
            Ok(f) => f,
            Err(e) => {
                let _ = writeln!(stderr, "{}", e);
                return 1;
            }
        };
        for p in parts {
            let src = state.resolve_path(p);
            match File::open(&src) {
                Ok(mut f) => {
                    if let Err(e) = io::copy(&mut f, &mut out_file) {
                        let _ = writeln!(stderr, "{}", e);
                        return 1;
                    }
                }
                Err(_) => {
                    let _ = writeln!(stderr, "The system cannot find the file specified.");
                    return 1;
                }
            }
        }
        let _ = writeln!(stdout, "        1 file(s) copied.");
        return 0;
    }

    let sources = expand_matching_files(state, src_spec);
    if sources.is_empty() || !sources[0].exists() {
        let _ = writeln!(stderr, "The system cannot find the file specified.");
        return 1;
    }

    let mut copied = 0u64;
    let dst_path = dst_spec
        .map(|d| state.resolve_path(d))
        .unwrap_or_else(|| state.cwd.clone());
    let dst_is_dir = dst_path.is_dir() || sources.len() > 1;

    for src in sources {
        if src.is_dir() {
            continue;
        }
        let target = if dst_is_dir {
            dst_path.join(src.file_name().unwrap_or_default())
        } else {
            dst_path.clone()
        };
        match fs::copy(&src, &target) {
            Ok(_) => copied += 1,
            Err(e) => {
                let _ = writeln!(stderr, "{}", e);
                return 1;
            }
        }
    }
    let _ = writeln!(stdout, "        {} file(s) copied.", copied);
    0
}

pub fn cmd_move(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let args: Vec<String> = tokens
        .into_iter()
        .filter(|t| !(t.starts_with('/') && t.len() <= 3))
        .collect();
    if args.len() < 2 {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let sources = expand_matching_files(state, &args[0]);
    if sources.is_empty() || !sources[0].exists() {
        let _ = writeln!(stderr, "The system cannot find the file specified.");
        return 1;
    }
    let dst = state.resolve_path(&args[1]);
    let dst_is_dir = dst.is_dir() || sources.len() > 1;
    let mut moved = 0u64;
    for src in sources {
        let target = if dst_is_dir {
            dst.join(src.file_name().unwrap_or_default())
        } else {
            dst.clone()
        };
        let res = fs::rename(&src, &target).or_else(|_| {
            fs::copy(&src, &target).and_then(|_| fs::remove_file(&src))
        });
        match res {
            Ok(_) => moved += 1,
            Err(e) => {
                let _ = writeln!(stderr, "{}", e);
                return 1;
            }
        }
    }
    let _ = writeln!(stdout, "        {} file(s) moved.", moved);
    0
}

pub fn cmd_del(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut force = false;
    let mut recurse = false;
    let mut targets = Vec::new();
    for tok in tokens {
        let low = tok.to_ascii_lowercase();
        if low == "/f" {
            force = true;
        } else if low == "/s" {
            recurse = true;
        } else if low == "/q" || low == "/p" || low.starts_with("/a") {
        } else {
            targets.push(tok);
        }
    }
    if targets.is_empty() {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let mut rc = 0;
    for t in targets {
        if recurse {
            let (dir, pat) = expand_glob(state, &t);
            delete_recursive(&dir, &pat, force, stderr, &mut rc);
        } else {
            let files = expand_matching_files(state, &t);
            if files.is_empty() || !files[0].exists() {
                let _ = writeln!(stderr, "Could Not Find {}", t);
                rc = 1;
                continue;
            }
            for f in files {
                if f.is_dir() {
                    if let Ok(rd) = fs::read_dir(&f) {
                        for e in rd.flatten() {
                            if e.path().is_file() {
                                remove_file_maybe_force(&e.path(), force, stderr, &mut rc);
                            }
                        }
                    }
                } else {
                    remove_file_maybe_force(&f, force, stderr, &mut rc);
                }
            }
        }
    }
    rc
}

fn delete_recursive(dir: &Path, pat: &str, force: bool, stderr: &mut dyn Write, rc: &mut i32) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                delete_recursive(&p, pat, force, stderr, rc);
            } else {
                let name = e.file_name().to_string_lossy().into_owned();
                if wildcard_match(pat, &name) {
                    remove_file_maybe_force(&p, force, stderr, rc);
                }
            }
        }
    }
}

fn remove_file_maybe_force(path: &Path, force: bool, stderr: &mut dyn Write, rc: &mut i32) {
    if force {
        if let Some(attr) = win32::get_file_attributes(path) {
            if (attr & win32::FILE_ATTRIBUTE_READONLY) != 0 {
                win32::set_file_attributes(path, attr & !win32::FILE_ATTRIBUTE_READONLY);
            }
        }
    }
    if let Err(e) = fs::remove_file(path) {
        let _ = writeln!(stderr, "{}: {}", path.to_string_lossy(), e);
        *rc = 1;
    }
}

pub fn cmd_ren(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    if tokens.len() != 2 {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }
    let src = state.resolve_path(&tokens[0]);
    if !src.exists() {
        let _ = writeln!(stderr, "The system cannot find the file specified.");
        return 1;
    }
    let dst = src
        .parent()
        .map(|p| p.join(&tokens[1]))
        .unwrap_or_else(|| PathBuf::from(&tokens[1]));
    if let Err(e) = fs::rename(&src, &dst) {
        let _ = writeln!(stderr, "{}", e);
        return 1;
    }
    0
}

pub fn cmd_mklink(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut is_dir = false;
    let mut is_hard = false;
    let mut positional = Vec::new();
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "/d" | "/j" => is_dir = true,
            "/h" => is_hard = true,
            _ => positional.push(t),
        }
    }
    if positional.len() != 2 {
        let _ = writeln!(stderr, "The syntax of the command is incorrect.\nMKLINK [[/D] | [/H] | [/J]] Link Target");
        return 1;
    }
    let link = state.resolve_path(&positional[0]);
    let target = state.resolve_path(&positional[1]);
    if is_hard {
        if win32::create_hard_link(&link, &target) {
            let _ = writeln!(
                stdout,
                "Hardlink created for {} <<===>> {}",
                positional[0], positional[1]
            );
            0
        } else {
            let _ = writeln!(stderr, "Failed to create hardlink.");
            1
        }
    } else if is_dir {
        #[cfg(windows)]
        let res = std::os::windows::fs::symlink_dir(&target, &link);
        #[cfg(unix)]
        let res = std::os::unix::fs::symlink(&target, &link);
        #[cfg(not(any(windows, unix)))]
        let res = std::io::Result::Err(std::io::Error::other("unsupported"));
        match res {
            Ok(_) => {
                let _ = writeln!(
                    stdout,
                    "symbolic link created for {} <<===>> {}",
                    positional[0], positional[1]
                );
                0
            }
            Err(e) => {
                let _ = writeln!(stderr, "{}", e);
                1
            }
        }
    } else {
        #[cfg(windows)]
        let res = std::os::windows::fs::symlink_file(&target, &link);
        #[cfg(unix)]
        let res = std::os::unix::fs::symlink(&target, &link);
        #[cfg(not(any(windows, unix)))]
        let res = std::io::Result::Err(std::io::Error::other("unsupported"));
        match res {
            Ok(_) => {
                let _ = writeln!(
                    stdout,
                    "symbolic link created for {} <<===>> {}",
                    positional[0], positional[1]
                );
                0
            }
            Err(e) => {
                let _ = writeln!(stderr, "{}", e);
                1
            }
        }
    }
}

pub fn cmd_attrib(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut add_mask = 0u32;
    let mut rem_mask = 0u32;
    let mut targets = Vec::new();
    for tok in tokens {
        if (tok.starts_with('+') || tok.starts_with('-')) && tok.len() == 2 {
            let bit = match tok.as_bytes()[1].to_ascii_lowercase() {
                b'r' => win32::FILE_ATTRIBUTE_READONLY,
                b'h' => win32::FILE_ATTRIBUTE_HIDDEN,
                b's' => win32::FILE_ATTRIBUTE_SYSTEM,
                b'a' => win32::FILE_ATTRIBUTE_ARCHIVE,
                _ => 0,
            };
            if tok.starts_with('+') {
                add_mask |= bit;
            } else {
                rem_mask |= bit;
            }
        } else if tok.starts_with('/') {
            continue;
        } else {
            targets.push(tok);
        }
    }
    if targets.is_empty() {
        targets.push("*".to_string());
    }
    for t in targets {
        let files = expand_matching_files(state, &t);
        for f in files {
            if let Some(attr) = win32::get_file_attributes(&f) {
                if add_mask != 0 || rem_mask != 0 {
                    let next = (attr | add_mask) & !rem_mask;
                    if !win32::set_file_attributes(&f, next) {
                        let _ = writeln!(stderr, "Unable to change attribute - {}", f.to_string_lossy());
                    }
                } else {
                    let a = if (attr & win32::FILE_ATTRIBUTE_ARCHIVE) != 0 { 'A' } else { ' ' };
                    let s = if (attr & win32::FILE_ATTRIBUTE_SYSTEM) != 0 { 'S' } else { ' ' };
                    let h = if (attr & win32::FILE_ATTRIBUTE_HIDDEN) != 0 { 'H' } else { ' ' };
                    let r = if (attr & win32::FILE_ATTRIBUTE_READONLY) != 0 { 'R' } else { ' ' };
                    let _ = writeln!(
                        stdout,
                        "{}  {}{}{}       {}",
                        a,
                        s,
                        h,
                        r,
                        strip_verbatim_prefix(f).to_string_lossy()
                    );
                }
            }
        }
    }
    0
}

pub fn cmd_tree(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut show_files = false;
    let mut ascii = false;
    let mut root = state.cwd.clone();
    for tok in tokens {
        match tok.to_ascii_lowercase().as_str() {
            "/f" => show_files = true,
            "/a" => ascii = true,
            _ => root = state.resolve_path(&tok),
        }
    }
    if !root.is_dir() {
        let _ = writeln!(stderr, "Invalid path - {}", root.to_string_lossy());
        return 1;
    }
    let _ = writeln!(
        stdout,
        "{}",
        strip_verbatim_prefix(root.clone()).to_string_lossy()
    );
    print_tree(&root, "", show_files, ascii, stdout);
    0
}

fn print_tree(dir: &Path, prefix: &str, show_files: bool, ascii: bool, stdout: &mut dyn Write) {
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut entries: Vec<_> = rd
        .flatten()
        .filter(|e| {
            let is_dir = e.path().is_dir();
            is_dir || show_files
        })
        .collect();
    entries.sort_by_key(|e| e.file_name().to_string_lossy().to_ascii_lowercase());

    let (mid_branch, last_branch, pipe_cont, space_cont) = if ascii {
        ("+---", "\\---", "|   ", "    ")
    } else {
        ("├───", "└───", "│   ", "    ")
    };

    for (idx, e) in entries.iter().enumerate() {
        let is_last = idx + 1 == entries.len();
        let name = e.file_name().to_string_lossy().into_owned();
        let _ = writeln!(
            stdout,
            "{}{}{}",
            prefix,
            if is_last { last_branch } else { mid_branch },
            name
        );
        if e.path().is_dir() {
            let next_prefix = format!("{}{}", prefix, if is_last { space_cont } else { pipe_cont });
            print_tree(&e.path(), &next_prefix, show_files, ascii, stdout);
        }
    }
}

pub fn cmd_xcopy(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut recurse = false;
    let mut empty_dirs = false;
    let mut quiet = false;
    let mut positional = Vec::new();
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "/s" => recurse = true,
            "/e" => {
                recurse = true;
                empty_dirs = true;
            }
            "/q" => quiet = true,
            "/y" | "/i" | "/h" | "/k" | "/r" | "/c" => {}
            _ => positional.push(t),
        }
    }
    if positional.len() < 2 {
        let _ = writeln!(stderr, "Invalid number of parameters");
        return 4;
    }
    let src = state.resolve_path(&positional[0]);
    let dst = state.resolve_path(&positional[1]);
    if !src.exists() {
        let _ = writeln!(stderr, "File not found - {}", positional[0]);
        return 4;
    }
    let mut count = 0u64;
    if src.is_dir() {
        if let Err(e) = xcopy_dir(&src, &dst, recurse, empty_dirs, quiet, stdout, &mut count) {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    } else {
        let target = if dst.is_dir() {
            dst.join(src.file_name().unwrap_or_default())
        } else {
            if let Some(p) = dst.parent() {
                let _ = fs::create_dir_all(p);
            }
            dst
        };
        if let Err(e) = fs::copy(&src, &target) {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
        count = 1;
        if !quiet {
            let _ = writeln!(stdout, "{}", src.to_string_lossy());
        }
    }
    let _ = writeln!(stdout, "{} File(s) copied", count);
    0
}

fn xcopy_dir(
    src: &Path,
    dst: &Path,
    recurse: bool,
    empty_dirs: bool,
    quiet: bool,
    stdout: &mut dyn Write,
    count: &mut u64,
) -> io::Result<()> {
    if empty_dirs {
        fs::create_dir_all(dst)?;
    }
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            if recurse {
                xcopy_dir(&sp, &dp, recurse, empty_dirs, quiet, stdout, count)?;
            }
        } else {
            if let Some(p) = dp.parent() {
                fs::create_dir_all(p)?;
            }
            fs::copy(&sp, &dp)?;
            *count += 1;
            if !quiet {
                let _ = writeln!(stdout, "{}", sp.to_string_lossy());
            }
        }
    }
    Ok(())
}

pub fn cmd_find(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut invert = false;
    let mut count_only = false;
    let mut line_nums = false;
    let mut ignore_case = false;
    let mut positional = Vec::new();
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "/v" => invert = true,
            "/c" => count_only = true,
            "/n" => line_nums = true,
            "/i" => ignore_case = true,
            "/off" | "/offline" => {}
            _ => positional.push(t),
        }
    }
    if positional.is_empty() {
        let _ = writeln!(stderr, "FIND: Parameter format not correct");
        return 2;
    }
    let needle_raw = &positional[0];
    let needle = if ignore_case {
        needle_raw.to_ascii_lowercase()
    } else {
        needle_raw.clone()
    };

    let mut found_any = false;
    let search_text = |text: &str, label: Option<&str>, out: &mut dyn Write| -> bool {
        if let Some(lbl) = label {
            let _ = writeln!(out, "\n---------- {}", lbl);
        }
        let mut count = 0u64;
        for (idx, line) in text.lines().enumerate() {
            let hay = if ignore_case {
                line.to_ascii_lowercase()
            } else {
                line.to_string()
            };
            let matches = hay.contains(&needle);
            let keep = if invert { !matches } else { matches };
            if keep {
                count += 1;
                if !count_only {
                    if line_nums {
                        let _ = writeln!(out, "[{}]{}", idx + 1, line);
                    } else {
                        let _ = writeln!(out, "{}", line);
                    }
                }
            }
        }
        if count_only {
            let _ = writeln!(out, "{}", count);
        }
        count > 0
    };

    if positional.len() == 1 {
        let mut owned = String::new();
        let text = if let Some(data) = stdin_data {
            String::from_utf8_lossy(data).into_owned()
        } else {
            let _ = io::stdin().read_to_string(&mut owned);
            owned
        };
        found_any = search_text(&text, None, stdout);
    } else {
        for pat in &positional[1..] {
            let files = expand_matching_files(state, pat);
            for f in files {
                match fs::read_to_string(&f) {
                    Ok(content) => {
                        let lbl = f.to_string_lossy().to_ascii_uppercase();
                        if search_text(&content, Some(&lbl), stdout) {
                            found_any = true;
                        }
                    }
                    Err(_) => {
                        let _ = writeln!(stderr, "File not found - {}", f.to_string_lossy());
                        return 2;
                    }
                }
            }
        }
    }

    if found_any { 0 } else { 1 }
}

pub fn cmd_fc(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut binary = false;
    let mut ignore_case = false;
    let mut positional = Vec::new();
    for t in tokens {
        match t.to_ascii_lowercase().as_str() {
            "/b" => binary = true,
            "/c" => ignore_case = true,
            "/l" | "/n" | "/a" | "/w" | "/u" => {}
            _ => positional.push(t),
        }
    }
    if positional.len() != 2 {
        let _ = writeln!(stderr, "FC: Insufficient number of file specifications");
        return 2;
    }
    let p1 = state.resolve_path(&positional[0]);
    let p2 = state.resolve_path(&positional[1]);
    let _ = writeln!(
        stdout,
        "Comparing files {} and {}",
        positional[0], positional[1]
    );
    if binary {
        let (b1, b2) = match (fs::read(&p1), fs::read(&p2)) {
            (Ok(a), Ok(b)) => (a, b),
            _ => {
                let _ = writeln!(stderr, "FC: cannot open file");
                return 2;
            }
        };
        let min_len = b1.len().min(b2.len());
        let mut diffs = 0usize;
        for i in 0..min_len {
            if b1[i] != b2[i] {
                let _ = writeln!(stdout, "{:08X}: {:02X} {:02X}", i, b1[i], b2[i]);
                diffs += 1;
            }
        }
        if b1.len() != b2.len() {
            let _ = writeln!(stdout, "FC: {} longer than {}", if b1.len() > b2.len() { &positional[0] } else { &positional[1] }, if b1.len() > b2.len() { &positional[1] } else { &positional[0] });
            diffs += 1;
        }
        if diffs == 0 {
            let _ = writeln!(stdout, "FC: no differences encountered");
            return 0;
        }
        return 1;
    }

    let (t1, t2) = match (fs::read_to_string(&p1), fs::read_to_string(&p2)) {
        (Ok(a), Ok(b)) => (a, b),
        _ => {
            let _ = writeln!(stderr, "FC: cannot open file");
            return 2;
        }
    };
    let l1: Vec<&str> = t1.lines().collect();
    let l2: Vec<&str> = t2.lines().collect();
    let max_l = l1.len().max(l2.len());
    let mut diffs = 0usize;
    for i in 0..max_l {
        let a = l1.get(i).copied().unwrap_or("");
        let b = l2.get(i).copied().unwrap_or("");
        let same = if ignore_case {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        };
        if !same {
            let _ = writeln!(stdout, "***** {} (line {})", positional[0], i + 1);
            let _ = writeln!(stdout, "{}", a);
            let _ = writeln!(stdout, "***** {} (line {})", positional[1], i + 1);
            let _ = writeln!(stdout, "{}", b);
            diffs += 1;
        }
    }
    if diffs == 0 {
        let _ = writeln!(stdout, "FC: no differences encountered");
        0
    } else {
        1
    }
}

pub fn cmd_where(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut quiet = false;
    let mut patterns = Vec::new();
    for t in tokens {
        if t.eq_ignore_ascii_case("/q") {
            quiet = true;
        } else if !t.starts_with('/') {
            patterns.push(t);
        }
    }
    if patterns.is_empty() {
        let _ = writeln!(stderr, "ERROR: Invalid syntax.");
        return 2;
    }

    let pathext_raw = if cfg!(windows) {
        state
            .env_map
            .get("PATHEXT")
            .map(|(_, v)| v.as_str())
            .unwrap_or(".COM;.EXE;.BAT;.CMD;.VBS;.JS;.WSF;.MSC")
    } else {
        ""
    };
    let exts: Vec<&str> = pathext_raw.split(';').filter(|s| !s.is_empty()).collect();
    let path_var = state
        .env_map
        .get("PATH")
        .map(|(_, v)| v.as_str())
        .unwrap_or("");

    let mut found_any = false;
    let mut seen = std::collections::HashSet::new();

    let mut dirs = Vec::new();
    dirs.push(state.cwd.clone());
    let path_sep = if cfg!(windows) { ';' } else { ':' };
    for d in path_var.split(path_sep) {
        let d = d.trim().trim_matches('"');
        if !d.is_empty() {
            dirs.push(PathBuf::from(d));
        }
    }

    for pat in &patterns {
        for dir in &dirs {
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    let fname = e.file_name().to_string_lossy().into_owned();
                    let lower = fname.to_ascii_lowercase();
                    let mut hit = wildcard_match(pat, &fname);
                    if !hit && !pat.contains('.') {
                        for ext in &exts {
                            let with_ext = format!("{}{}", pat, ext);
                            if wildcard_match(&with_ext, &fname) {
                                hit = true;
                                break;
                            }
                        }
                    }
                    if hit && e.path().is_file() && seen.insert(e.path().to_string_lossy().to_ascii_lowercase()) {
                        let _ = lower;
                        found_any = true;
                        if !quiet {
                            let _ = writeln!(stdout, "{}", e.path().to_string_lossy());
                        }
                    }
                }
            }
        }
    }

    if found_any {
        0
    } else {
        if !quiet {
            let _ = writeln!(stderr, "INFO: Could not find files for the given pattern(s).");
        }
        1
    }
}
