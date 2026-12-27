//! Lightweight persistent settings stored in `%LOCALAPPDATA%\TermiFast\settings.cfg`.

use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub prompt: String,
    pub max_history: usize,
    pub autosuggest: bool,
    pub color: bool,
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
            title: "TermiFast".to_string(),
            startup_banner: true,
            persist_history: true,
        }
    }
}

impl AppConfig {
    /// Root folder: `%LOCALAPPDATA%\TermiFast`
    pub fn app_dir() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA")
            .map(|l| PathBuf::from(l).join("TermiFast"))
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|u| PathBuf::from(u).join("AppData").join("Local").join("TermiFast"))
            })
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
             title={}\n\
             startup_banner={}\n\
             persist_history={}\n",
            self.prompt,
            self.max_history,
            self.autosuggest,
            self.color,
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
