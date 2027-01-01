use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub prompt: String,
    pub max_history: usize,
    pub autosuggest: bool,
    pub color: bool,
    pub console_color: String,
    pub dir_color: String,
    pub title: String,
    pub startup_banner: bool,
    pub persist_history: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            prompt: "$P$G".to_string(),
            max_history: 1000,
            autosuggest: true,
            color: true,
            console_color: "default".to_string(),
            dir_color: "blue".to_string(),
            title: "TermiFast".to_string(),
            startup_banner: true,
            persist_history: true,
        }
    }
}

impl AppConfig {
    pub fn app_dir() -> Option<PathBuf> {
        #[cfg(windows)]
        {
            std::env::var_os("LOCALAPPDATA")
                .map(|l| PathBuf::from(l).join("TermiFast"))
                .or_else(|| {
                    std::env::var_os("USERPROFILE")
                        .map(|u| PathBuf::from(u).join("AppData").join("Local").join("TermiFast"))
                })
        }
        #[cfg(not(windows))]
        {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(|x| PathBuf::from(x).join("termifast"))
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("termifast")))
        }
    }

    pub fn cache_dir() -> Option<PathBuf> {
        Self::app_dir().map(|d| d.join("cache"))
    }

    pub fn bin_dir() -> Option<PathBuf> {
        Self::app_dir().map(|d| d.join("bin"))
    }

    pub fn history_path() -> Option<PathBuf> {
        Self::cache_dir().map(|d| d.join("history.txt"))
    }

    pub fn config_path() -> Option<PathBuf> {
        Self::app_dir().map(|d| d.join("settings.cfg"))
    }

    pub fn ensure_dirs() {
        if let Some(d) = Self::app_dir() {
            let _ = fs::create_dir_all(&d);
        }
        if let Some(d) = Self::cache_dir() {
            let _ = fs::create_dir_all(&d);
        }
        if let Some(d) = Self::bin_dir() {
            let _ = fs::create_dir_all(&d);
        }
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Some(path) = Self::config_path() else {
            return cfg;
        };
        let Ok(content) = fs::read_to_string(path) else {
            return cfg;
        };
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                match key.as_str() {
                    "prompt" => cfg.prompt = val.to_string(),
                    "max_history" => {
                        if let Ok(n) = val.parse::<usize>() {
                            cfg.max_history = n.max(10).min(100_000);
                        }
                    }
                    "autosuggest" => cfg.autosuggest = parse_bool(val),
                    "color" => cfg.color = parse_bool(val),
                    "console_color" => cfg.console_color = val.to_string(),
                    "dir_color" => cfg.dir_color = val.to_string(),
                    "title" => cfg.title = val.to_string(),
                    "startup_banner" => cfg.startup_banner = parse_bool(val),
                    "persist_history" => cfg.persist_history = parse_bool(val),
                    _ => {}
                }
            }
        }
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        Self::ensure_dirs();
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        let content = format!(
            "# TermiFast Configuration\n\
             prompt={}\n\
             max_history={}\n\
             autosuggest={}\n\
             color={}\n\
             console_color={}\n\
             dir_color={}\n\
             title={}\n\
             startup_banner={}\n\
             persist_history={}\n",
            self.prompt,
            self.max_history,
            self.autosuggest,
            self.color,
            self.console_color,
            self.dir_color,
            self.title,
            self.startup_banner,
            self.persist_history,
        );
        fs::write(path, content)
    }
}

pub fn parse_bool(s: &str) -> bool {
    matches!(
        s.to_ascii_lowercase().as_str(),
        "1" | "true" | "on" | "yes" | "enable" | "enabled"
    )
}

pub fn resolve_dir_ansi(spec: &str) -> Option<String> {
    let low = spec.trim().to_ascii_lowercase();
    match low.as_str() {
        "" | "default" | "none" | "off" | "reset" => None,
        "blue" => Some("1;34".to_string()),
        "cyan" => Some("1;36".to_string()),
        "green" => Some("1;32".to_string()),
        "yellow" => Some("1;33".to_string()),
        "red" => Some("1;31".to_string()),
        "magenta" | "purple" => Some("1;35".to_string()),
        "white" => Some("1;37".to_string()),
        "gray" | "grey" => Some("90".to_string()),
        _ => {
            if low.chars().all(|c| c.is_ascii_digit() || c == ';') {
                Some(low)
            } else {
                Some("1;34".to_string())
            }
        }
    }
}

pub fn hex_pair_to_ansi(spec: &str) -> Option<(u16, String)> {
    let s = spec.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("default") || s.eq_ignore_ascii_case("reset") {
        return None;
    }
    let (bg, fg) = if s.len() == 1 {
        (0u16, u16::from_str_radix(s, 16).ok()?)
    } else if s.len() == 2 {
        let b = u16::from_str_radix(&s[0..1], 16).ok()?;
        let f = u16::from_str_radix(&s[1..2], 16).ok()?;
        if b == f {
            return None;
        }
        (b, f)
    } else {
        return None;
    };
    let fg_code = match fg & 0xF {
        0 => 30, 1 => 34, 2 => 32, 3 => 36, 4 => 31, 5 => 35, 6 => 33, 7 => 37,
        8 => 90, 9 => 94, 10 => 92, 11 => 96, 12 => 91, 13 => 95, 14 => 93, _ => 97,
    };
    let bg_code = match bg & 0xF {
        0 => 40, 1 => 44, 2 => 42, 3 => 46, 4 => 41, 5 => 45, 6 => 43, 7 => 47,
        8 => 100, 9 => 104, 10 => 102, 11 => 106, 12 => 101, 13 => 105, 14 => 103, _ => 107,
    };
    Some(((bg << 4) | fg, format!("\x1b[{};{}m", bg_code, fg_code)))
}
