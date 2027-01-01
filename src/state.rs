use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::AppConfig;
use crate::win32;

#[derive(Clone, Debug)]
pub struct LocalSnapshot {
    pub env: BTreeMap<String, (String, String)>,
    pub cwd: PathBuf,
    pub delayed_expansion: bool,
    pub extensions: bool,
}

#[derive(Clone, Debug)]
pub struct BatchFrame {
    pub script_path: Option<PathBuf>,
    pub args: Vec<String>,
    pub lines: Vec<String>,
    pub labels: HashMap<String, usize>,
    pub pc: usize,
    pub goto_target: Option<String>,
    pub exit_batch: bool,
}

pub struct ShellState {
    pub env_map: BTreeMap<String, (String, String)>,
    pub drive_dirs: HashMap<char, PathBuf>,
    pub cwd: PathBuf,
    pub dir_stack: Vec<PathBuf>,
    pub aliases: HashMap<String, String>,
    pub local_stack: Vec<LocalSnapshot>,
    pub history: Vec<String>,
    pub history_path: Option<PathBuf>,
    pub errorlevel: i32,
    pub echo_on: bool,
    pub delayed_expansion: bool,
    pub extensions: bool,
    pub prompt: String,
    pub title: String,
    pub is_tty: bool,
    pub color_enabled: bool,
    pub cmd_cmdline: String,
    pub rng_state: u64,
    pub should_exit: bool,
    pub exit_code: i32,
    pub for_vars: HashMap<char, String>,
    pub batch_stack: Vec<BatchFrame>,
    pub windows_ver_cache: Option<String>,
    pub path_cache: HashMap<String, PathBuf>,
    pub path_cache_source: String,
    pub custom_bin_dir: Option<PathBuf>,
    pub console_ansi: String,
    pub config: AppConfig,
}

impl ShellState {
    pub fn new(cmd_cmdline: String, load_history: bool) -> Self {
        let mut env_map = BTreeMap::new();
        for (k, v) in env::vars() {
            env_map.insert(k.to_ascii_uppercase(), (k, v));
        }

        let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("C:\\"));
        let mut drive_dirs = HashMap::with_capacity(4);
        if let Some(d) = drive_letter_of(&cwd) {
            drive_dirs.insert(d, cwd.clone());
        }

        let is_tty = load_history
            && win32::is_tty_handle(win32::STD_OUTPUT_HANDLE)
            && win32::is_tty_handle(win32::STD_INPUT_HANDLE);
        let vt_ok = if is_tty { win32::enable_vt_mode() } else { false };

        let config = if load_history {
            AppConfig::load()
        } else {
            AppConfig::default()
        };
        let custom_bin_dir = AppConfig::bin_dir().filter(|p| p.is_dir());
        let console_ansi = crate::config::hex_pair_to_ansi(&config.console_color)
            .map(|(_, ansi)| ansi)
            .unwrap_or_default();

        let prompt = env_map
            .get("PROMPT")
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| config.prompt.clone());

        let history_path = AppConfig::history_path();
        let history = if load_history && config.persist_history {
            history_path
                .as_ref()
                .and_then(|p| fs::read_to_string(p).ok())
                .map(|content| {
                    content
                        .lines()
                        .filter(|l| !l.is_empty())
                        .map(|l| l.to_string())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        let lt = win32::local_time();
        let seed = ((lt.year as u64) << 40)
            ^ ((lt.month as u64) << 32)
            ^ ((lt.day as u64) << 24)
            ^ ((lt.hour as u64) << 16)
            ^ ((lt.minute as u64) << 8)
            ^ (lt.second as u64)
            ^ ((lt.millis as u64) << 20)
            ^ 0x9E37_79B9_7F4A_7C15;

        Self {
            env_map,
            drive_dirs,
            cwd,
            dir_stack: Vec::new(),
            aliases: HashMap::new(),
            local_stack: Vec::new(),
            history,
            history_path,
            errorlevel: 0,
            echo_on: true,
            delayed_expansion: false,
            extensions: true,
            prompt,
            title: "TermiFast".to_string(),
            is_tty,
            color_enabled: vt_ok && config.color,
            cmd_cmdline,
            rng_state: seed.max(1),
            should_exit: false,
            exit_code: 0,
            for_vars: HashMap::new(),
            batch_stack: Vec::new(),
            windows_ver_cache: None,
            path_cache: HashMap::new(),
            path_cache_source: String::new(),
            custom_bin_dir,
            console_ansi,
            config,
        }
    }

    pub fn next_random(&mut self) -> u16 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x & 0x7FFF) as u16
    }

    pub fn get_env(&mut self, name: &str) -> Option<String> {
        let upper = name.to_ascii_uppercase();
        if let Some((_, val)) = self.env_map.get(&upper) {
            return Some(val.clone());
        }
        match upper.as_str() {
            "CD" => Some(self.cwd_display()),
            "ERRORLEVEL" => Some(self.errorlevel.to_string()),
            "RANDOM" => Some(self.next_random().to_string()),
            "DATE" => Some(format_cmd_date()),
            "TIME" => Some(format_cmd_time()),
            "CMDEXTVERSION" => Some(if self.extensions { "2" } else { "0" }.to_string()),
            "CMDCMDLINE" => Some(self.cmd_cmdline.clone()),
            "HIGHESTNUMANODENUMBER" => Some("0".to_string()),
            _ => None,
        }
    }

    pub fn set_env(&mut self, name: &str, value: String) {
        let upper = name.to_ascii_uppercase();
        if upper == "PROMPT" {
            self.prompt = value.clone();
        }
        if value.is_empty() {
            self.remove_env(name);
            return;
        }
        env::set_var(name, &value);
        self.env_map.insert(upper, (name.to_string(), value));
    }

    pub fn remove_env(&mut self, name: &str) {
        let upper = name.to_ascii_uppercase();
        if let Some((orig, _)) = self.env_map.remove(&upper) {
            env::remove_var(orig);
        } else {
            env::remove_var(name);
        }
        if upper == "PROMPT" {
            self.prompt = "$P$G".to_string();
        }
    }

    pub fn push_local(&mut self) {
        self.local_stack.push(LocalSnapshot {
            env: self.env_map.clone(),
            cwd: self.cwd.clone(),
            delayed_expansion: self.delayed_expansion,
            extensions: self.extensions,
        });
    }

    pub fn pop_local(&mut self) {
        if let Some(snap) = self.local_stack.pop() {
            for (_, (orig, _)) in &self.env_map {
                if !snap.env.contains_key(&orig.to_ascii_uppercase()) {
                    env::remove_var(orig);
                }
            }
            for (_, (orig, val)) in &snap.env {
                env::set_var(orig, val);
            }
            self.env_map = snap.env;
            if let Some((_, p)) = self.env_map.get("PROMPT") {
                self.prompt = p.clone();
            }
            let _ = self.set_cwd(&snap.cwd);
            self.delayed_expansion = snap.delayed_expansion;
            self.extensions = snap.extensions;
        }
    }

    pub fn set_cwd(&mut self, path: &Path) -> std::io::Result<()> {
        let abs = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.cwd.join(path)
        };
        let canonical = fs::canonicalize(&abs).map(strip_verbatim_prefix).unwrap_or(abs);
        env::set_current_dir(&canonical)?;
        if let Some(d) = drive_letter_of(&canonical) {
            self.drive_dirs.insert(d, canonical.clone());
        }
        self.cwd = canonical;
        Ok(())
    }

    pub fn cwd_display(&self) -> String {
        strip_verbatim_prefix(self.cwd.clone())
            .to_string_lossy()
            .into_owned()
    }

    pub fn resolve_path(&self, raw: &str) -> PathBuf {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() {
            return self.cwd.clone();
        }
        let p = Path::new(trimmed);
        if p.is_absolute() {
            p.to_path_buf()
        } else if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
            let d = trimmed.as_bytes()[0].to_ascii_uppercase() as char;
            self.drive_dirs
                .get(&d)
                .cloned()
                .unwrap_or_else(|| PathBuf::from(format!("{}:\\", d)))
        } else if trimmed.len() > 2
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':'
            && trimmed.as_bytes()[2] != b'\\'
            && trimmed.as_bytes()[2] != b'/'
        {
            let d = trimmed.as_bytes()[0].to_ascii_uppercase() as char;
            let base = self
                .drive_dirs
                .get(&d)
                .cloned()
                .unwrap_or_else(|| PathBuf::from(format!("{}:\\", d)));
            base.join(&trimmed[2..])
        } else {
            self.cwd.join(p)
        }
    }

    pub fn clear_autocomplete(&mut self) {
        self.history.clear();
        self.history.shrink_to_fit();
        self.path_cache.clear();
        self.path_cache_source.clear();
        if let Some(ref p) = self.history_path {
            let _ = fs::remove_file(p);
        }
    }

    pub fn record_history(&mut self, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.history.last().map(|s| s.as_str()) == Some(trimmed) {
            return;
        }
        self.history.push(trimmed.to_string());
        let max_h = self.config.max_history.max(10);
        if self.history.len() > max_h {
            let excess = self.history.len() - max_h;
            self.history.drain(0..excess);
        }
        if !self.config.persist_history {
            return;
        }
        if let Some(ref p) = self.history_path {
            let mut out = String::with_capacity(self.history.len() * 32);
            for h in &self.history {
                out.push_str(h);
                out.push('\n');
            }
            let _ = fs::write(p, out);
        }
    }

    pub fn get_windows_ver(&mut self) -> String {
        if let Some(ref v) = self.windows_ver_cache {
            return v.clone();
        }
        let v = win32::windows_version();
        self.windows_ver_cache = Some(v.clone());
        v
    }

    pub fn format_prompt(&mut self) -> String {
        let spec = self.prompt.clone();
        let mut out = String::with_capacity(64);
        let bytes = spec.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'$' && i + 1 < bytes.len() {
                i += 1;
                match bytes[i].to_ascii_uppercase() {
                    b'P' => out.push_str(&self.cwd_display()),
                    b'G' => out.push('>'),
                    b'L' => out.push('<'),
                    b'B' => out.push('|'),
                    b'Q' => out.push('='),
                    b'A' => out.push('&'),
                    b'C' => out.push('('),
                    b'F' => out.push(')'),
                    b'S' => out.push(' '),
                    b'E' => out.push('\x1B'),
                    b'H' => out.push('\x08'),
                    b'$' => out.push('$'),
                    b'_' => out.push('\n'),
                    b'N' => {
                        if let Some(d) = drive_letter_of(&self.cwd) {
                            out.push(d);
                        }
                    }
                    b'D' => out.push_str(&format_cmd_date()),
                    b'T' => out.push_str(&format_cmd_time()),
                    b'V' => {
                        let v = self.get_windows_ver();
                        out.push_str(&format!("TermiFast {} [Windows {}]", env!("CARGO_PKG_VERSION"), v));
                    }
                    b'+' => {
                        for _ in 0..self.dir_stack.len() {
                            out.push('+');
                        }
                    }
                    other => {
                        out.push('$');
                        out.push(other as char);
                    }
                }
            } else {
                out.push(bytes[i] as char);
            }
            i += 1;
        }
        out
    }

    pub fn search_path_executable(&mut self, cmd: &str) -> Option<PathBuf> {
        let trimmed = cmd.trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let pathext_raw = if cfg!(windows) {
            self.env_map
                .get("PATHEXT")
                .map(|(_, v)| v.as_str())
                .unwrap_or(".COM;.EXE;.BAT;.CMD;.VBS;.JS;.WSF;.MSC")
                .to_string()
        } else {
            String::new()
        };
        let exts: Vec<&str> = pathext_raw.split(';').filter(|s| !s.is_empty()).collect();

        let has_sep = if cfg!(windows) {
            trimmed.contains('\\') || trimmed.contains('/') || trimmed.contains(':')
        } else {
            trimmed.contains('/')
        };
        if has_sep {
            let normalized = if cfg!(windows) {
                trimmed.replace('/', "\\")
            } else {
                trimmed.to_string()
            };
            let p = self.resolve_path(&normalized);
            if p.is_file() {
                return Some(p);
            }
            for ext in &exts {
                let candidate = PathBuf::from(format!("{}{}", p.to_string_lossy(), ext));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            return None;
        }

        if let Some(found) = check_dir_for_exe(&self.cwd, trimmed, &exts) {
            return Some(found);
        }

        if let Some(ref bin) = self.custom_bin_dir {
            if let Some(found) = check_dir_for_exe(bin, trimmed, &exts) {
                return Some(found);
            }
        }

        let path_var = self
            .env_map
            .get("PATH")
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
            .to_string();
        if self.path_cache_source != path_var {
            self.path_cache.clear();
            self.path_cache_source = path_var.clone();
        }
        let key = trimmed.to_ascii_lowercase();
        if let Some(cached) = self.path_cache.get(&key) {
            if cached.is_file() {
                return Some(cached.clone());
            }
        }

        let path_sep = if cfg!(windows) { ';' } else { ':' };
        for dir in path_var.split(path_sep) {
            let dir = dir.trim().trim_matches('"');
            if dir.is_empty() {
                continue;
            }
            if let Some(found) = check_dir_for_exe(Path::new(dir), trimmed, &exts) {
                self.path_cache.insert(key, found.clone());
                return Some(found);
            }
        }
        None
    }

    pub fn color_code(&self, code: &str, text: &str) -> String {
        if self.color_enabled {
            if self.console_ansi.is_empty() {
                format!("\x1b[{}m{}\x1b[0m", code, text)
            } else {
                format!("\x1b[{}m{}\x1b[0m{}", code, text, self.console_ansi)
            }
        } else {
            text.to_string()
        }
    }
}

fn check_dir_for_exe(dir: &Path, name: &str, exts: &[&str]) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    let name_lower = name.to_ascii_lowercase();
    let has_known_ext = exts.iter().any(|e| name_lower.ends_with(&e.to_ascii_lowercase()));
    if !has_known_ext {
        for ext in exts {
            let candidate = dir.join(format!("{}{}", name, ext));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn drive_letter_of(path: &Path) -> Option<char> {
    let s = strip_verbatim_prefix(path.to_path_buf());
    let text = s.to_string_lossy();
    let b = text.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        Some(b[0].to_ascii_uppercase() as char)
    } else {
        None
    }
}

pub fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix("\\\\?\\UNC\\") {
        PathBuf::from(format!("\\\\{}", rest))
    } else if let Some(rest) = s.strip_prefix("\\\\?\\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

pub fn format_cmd_date() -> String {
    let lt = win32::local_time();
    let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let dow = days.get(lt.weekday as usize).copied().unwrap_or("Sun");
    format!("{} {:02}/{:02}/{:04}", dow, lt.month, lt.day, lt.year)
}

pub fn format_cmd_time() -> String {
    let lt = win32::local_time();
    let cs = lt.millis / 10;
    format!("{:2}:{:02}:{:02}.{:02}", lt.hour, lt.minute, lt.second, cs)
}
