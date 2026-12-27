use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::builtins::BUILTIN_NAMES;
use crate::state::ShellState;
use crate::win32::{self, KeyInput, RawConsoleGuard};

pub fn read_line(prompt: &str, state: &ShellState) -> Option<String> {
    if !state.is_tty {
        let _ = write!(io::stdout(), "{}", prompt);
        let _ = io::stdout().flush();
        let mut buf = String::new();
        let n = io::stdin().read_line(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        return Some(buf.trim_end_matches(&['\r', '\n'][..]).to_string());
    }

    let _guard = match RawConsoleGuard::enter() {
        Some(g) => g,
        None => {
            let _ = write!(io::stdout(), "{}", prompt);
            let _ = io::stdout().flush();
            let mut buf = String::new();
            let n = io::stdin().read_line(&mut buf).ok()?;
            if n == 0 {
                return None;
            }
            return Some(buf.trim_end_matches(&['\r', '\n'][..]).to_string());
        }
    };

    let mut line: Vec<char> = Vec::new();
    let mut cursor: usize = 0;
    let mut hist_idx: Option<usize> = None;
    let mut saved_draft = String::new();
    let mut tab_candidates: Vec<String> = Vec::new();
    let mut tab_idx: usize = 0;
    let mut search_mode = false;
    let mut search_query = String::new();

    redraw(prompt, &line, cursor, state, search_mode, &search_query);

    loop {
        let key = win32::read_key()?;
        match key {
            KeyInput::Enter => {
                if search_mode {
                    search_mode = false;
                    redraw(prompt, &line, cursor, state, false, "");
                    continue;
                }
                let _ = writeln!(io::stdout());
                let _ = io::stdout().flush();
                return Some(line.into_iter().collect());
            }
            KeyInput::Escape => {
                if search_mode {
                    search_mode = false;
                    search_query.clear();
                } else {
                    line.clear();
                    cursor = 0;
                    hist_idx = None;
                }
                tab_candidates.clear();
            }
            KeyInput::Ctrl('c') => {
                let _ = writeln!(io::stdout(), "^C");
                let _ = io::stdout().flush();
                return Some(String::new());
            }
            KeyInput::Ctrl('d') => {
                if line.is_empty() {
                    let _ = writeln!(io::stdout());
                    return None;
                }
                if cursor < line.len() {
                    line.remove(cursor);
                }
            }
            KeyInput::Ctrl('l') => {
                let _ = write!(io::stdout(), "\x1b[2J\x1b[H");
                win32::clear_screen();
            }
            KeyInput::Ctrl('r') => {
                search_mode = true;
                search_query.clear();
            }
            KeyInput::Ctrl('v') => {
                if let Some(clip) = win32::read_clipboard_text() {
                    for c in clip.chars() {
                        if c == '\r' || c == '\n' {
                            break;
                        }
                        if search_mode {
                            search_query.push(c);
                        } else {
                            line.insert(cursor, c);
                            cursor += 1;
                        }
                    }
                    if search_mode {
                        if let Some(hit) = reverse_search(&search_query, &state.history) {
                            line = hit.chars().collect();
                            cursor = line.len();
                        }
                    } else {
                        hist_idx = None;
                        tab_candidates.clear();
                    }
                }
            }
            KeyInput::Ctrl('a') | KeyInput::Home => {
                cursor = 0;
                tab_candidates.clear();
            }
            KeyInput::Ctrl('e') | KeyInput::End => {
                if cursor == line.len() {
                    if let Some(sugg) = find_suggestion(&line, state) {
                        line.extend(sugg.chars());
                    }
                }
                cursor = line.len();
                tab_candidates.clear();
            }
            KeyInput::Left => {
                if cursor > 0 {
                    cursor -= 1;
                }
                tab_candidates.clear();
            }
            KeyInput::Right => {
                if cursor < line.len() {
                    cursor += 1;
                } else if let Some(sugg) = find_suggestion(&line, state) {
                    line.extend(sugg.chars());
                    cursor = line.len();
                }
                tab_candidates.clear();
            }
            KeyInput::CtrlLeft => {
                while cursor > 0 && line[cursor - 1].is_whitespace() {
                    cursor -= 1;
                }
                while cursor > 0 && !line[cursor - 1].is_whitespace() {
                    cursor -= 1;
                }
                tab_candidates.clear();
            }
            KeyInput::CtrlRight => {
                while cursor < line.len() && !line[cursor].is_whitespace() {
                    cursor += 1;
                }
                while cursor < line.len() && line[cursor].is_whitespace() {
                    cursor += 1;
                }
                tab_candidates.clear();
            }
            KeyInput::Backspace => {
                if search_mode {
                    search_query.pop();
                    if let Some(hit) = reverse_search(&search_query, &state.history) {
                        line = hit.chars().collect();
                        cursor = line.len();
                    }
                } else if cursor > 0 {
                    cursor -= 1;
                    line.remove(cursor);
                }
                tab_candidates.clear();
            }
            KeyInput::CtrlBackspace => {
                let start = cursor;
                while cursor > 0 && line[cursor - 1].is_whitespace() {
                    cursor -= 1;
                }
                while cursor > 0 && !line[cursor - 1].is_whitespace() {
                    cursor -= 1;
                }
                line.drain(cursor..start);
                tab_candidates.clear();
            }
            KeyInput::Delete => {
                if cursor < line.len() {
                    line.remove(cursor);
                }
                tab_candidates.clear();
            }
            KeyInput::Up => {
                if !state.history.is_empty() {
                    let next_idx = match hist_idx {
                        None => {
                            saved_draft = line.iter().collect();
                            state.history.len() - 1
                        }
                        Some(0) => 0,
                        Some(i) => i - 1,
                    };
                    hist_idx = Some(next_idx);
                    line = state.history[next_idx].chars().collect();
                    cursor = line.len();
                }
                tab_candidates.clear();
            }
            KeyInput::Down => {
                if let Some(i) = hist_idx {
                    if i + 1 < state.history.len() {
                        hist_idx = Some(i + 1);
                        line = state.history[i + 1].chars().collect();
                    } else {
                        hist_idx = None;
                        line = saved_draft.chars().collect();
                    }
                    cursor = line.len();
                }
                tab_candidates.clear();
            }
            KeyInput::Tab | KeyInput::ShiftTab => {
                let reverse = matches!(key, KeyInput::ShiftTab);
                if tab_candidates.is_empty() {
                    let cur: String = line[..cursor].iter().collect();
                    tab_candidates = compute_completions(&cur, state);
                    tab_idx = 0;
                } else if !tab_candidates.is_empty() {
                    if reverse {
                        tab_idx = if tab_idx == 0 {
                            tab_candidates.len() - 1
                        } else {
                            tab_idx - 1
                        };
                    } else {
                        tab_idx = (tab_idx + 1) % tab_candidates.len();
                    }
                }
                if let Some(chosen) = tab_candidates.get(tab_idx) {
                    let cur_before: String = line[..cursor].iter().collect();
                    let prefix_len = token_start(&cur_before);
                    let tail: Vec<char> = line[cursor..].to_vec();
                    let mut new_line: Vec<char> = line[..prefix_len].to_vec();
                    new_line.extend(chosen.chars());
                    cursor = new_line.len();
                    new_line.extend(tail);
                    line = new_line;
                }
            }
            KeyInput::Char(c) => {
                if search_mode {
                    search_query.push(c);
                    if let Some(hit) = reverse_search(&search_query, &state.history) {
                        line = hit.chars().collect();
                        cursor = line.len();
                    }
                } else {
                    line.insert(cursor, c);
                    cursor += 1;
                    hist_idx = None;
                    tab_candidates.clear();
                }
            }
            _ => {}
        }
        redraw(prompt, &line, cursor, state, search_mode, &search_query);
    }
}

/// Smart token-by-token autocomplete suffix (per AUTOCOMPLETE.md):
/// 1. First predicts ONLY the command name being typed.
/// 2. After a space, predicts ONLY the next single subcommand/keyword/option.
/// 3. Never predicts free-form arguments for commands like `echo`, `cd`, `notepad.exe`, etc.
fn find_suggestion(line: &[char], state: &ShellState) -> Option<String> {
    if !state.config.autosuggest || line.is_empty() {
        return None;
    }
    let full: String = line.iter().collect();
    let trimmed_start = full.trim_start();
    if trimmed_start.is_empty() {
        return None;
    }

    let trailing_space = full.ends_with(' ');
    let tokens: Vec<&str> = trimmed_start.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    // Step 1: Typing the command name itself (single token, no trailing space)
    if tokens.len() == 1 && !trailing_space {
        let partial = tokens[0];
        let low = partial.to_ascii_lowercase();
        if low.is_empty() {
            return None;
        }
        // Prefer matching builtins first
        for &b in BUILTIN_NAMES {
            if b.len() > low.len() && b.starts_with(&low) {
                return Some(b[partial.len()..].to_string());
            }
        }
        // Then aliases
        for k in state.aliases.keys() {
            if k.len() > low.len() && k.starts_with(&low) {
                return Some(k[partial.len()..].to_string());
            }
        }
        // Then first word of recent history entries (skip executables like cmd.exe, never full sentence!)
        for h in state.history.iter().rev() {
            if let Some(cmd) = h.split_whitespace().next() {
                let cmd_low = cmd.to_ascii_lowercase();
                if cmd_low.ends_with(".exe")
                    || cmd_low.ends_with(".bat")
                    || cmd_low.ends_with(".cmd")
                    || cmd_low.ends_with(".ps1")
                {
                    continue;
                }
                if cmd.len() > partial.len() && cmd_low.starts_with(&low) {
                    return Some(cmd[partial.len()..].to_string());
                }
            }
        }
        return None;
    }

    // Step 2: After the command name, only predict structured keywords/flags/subcommands.
    let cmd = tokens[0].to_ascii_lowercase();
    if is_no_guess_command(&cmd) {
        return None;
    }

    let (arg_index, current_partial) = if trailing_space {
        (tokens.len(), "")
    } else {
        (tokens.len() - 1, tokens[tokens.len() - 1])
    };
    let prev_tok = if arg_index >= 2 {
        tokens[arg_index - 1].to_ascii_lowercase()
    } else {
        String::new()
    };
    let partial_low = current_partial.to_ascii_lowercase();

    let candidates = structured_subcommands(&cmd, arg_index, &prev_tok);
    for cand in candidates {
        if cand.len() > current_partial.len()
            && cand.to_ascii_lowercase().starts_with(&partial_low)
        {
            return Some(cand[current_partial.len()..].to_string());
        }
    }

    // Do NOT fall back to arbitrary free-form history arguments.
    None
}

/// Commands whose arguments are free-form text, paths, or external GUI apps (`echo`, `cd`, `notepad.exe`).
#[inline]
fn is_no_guess_command(cmd: &str) -> bool {
    if cmd.ends_with(".exe") || cmd.ends_with(".bat") || cmd.ends_with(".cmd") || cmd.ends_with(".ps1") {
        return true;
    }
    matches!(
        cmd,
        "echo" | "cd" | "chdir" | "sl" | "set-location" | "md" | "mkdir" | "title" | "prompt"
            | "write-host" | "write-output" | "write" | "write-error" | "write-warning"
            | "calc" | "math" | "rem" | "set" | "export" | "unset" | "alias" | "unalias"
            | "notepad" | "cat" | "type" | "gc" | "get-content" | "open" | "touch"
            | "pushd" | "where" | "which" | "ping" | "curl" | "wget" | "iwr"
    )
}

/// Known subcommands/flags/toggles (`on`, `off`, `toggle`, etc.) per command and token position.
fn structured_subcommands(cmd: &str, arg_index: usize, prev: &str) -> &'static [&'static str] {
    match cmd {
        "settings" | "config" => {
            if arg_index == 1 {
                &["list", "get", "set", "reset", "path"]
            } else if arg_index == 2 && (prev == "get" || prev == "set") {
                &[
                    "prompt",
                    "max_history",
                    "autosuggest",
                    "persist_history",
                    "color",
                    "title",
                    "startup_banner",
                ]
            } else if arg_index == 3
                && matches!(prev, "autosuggest" | "persist_history" | "color" | "startup_banner")
            {
                &["on", "off", "true", "false"]
            } else {
                &[]
            }
        }
        "fetch" | "neofetch" => &["--color", "--no-color"],
        "color" => &["0A", "0B", "0C", "0E", "0F", "reset", "/?"],
        "verify" => &["on", "off"],
        "dir" => &["/b", "/w", "/s", "/a", "/o:n", "/o:s", "/o:d", "/l", "/-c"],
        "ls" | "get-childitem" | "gci" => &["-Name", "-Force", "-Recurse"],
        "base64" => &["-d", "--decode"],
        "uuid" | "guid" => &["-u", "-n"],
        "xxd" | "hexdump" => &["-l"],
        "strings" => &["-n"],
        "head" | "tail" => &["-n"],
        "select-object" | "select" => &["-First", "-Last", "-Skip", "-Unique"],
        "find" => &["/i", "/n", "/c", "/v"],
        "sort" | "sort-object" => &["/r", "/unique", "/o"],
        "tree" => &["/f", "/a"],
        "xcopy" => &["/s", "/e", "/q", "/y", "/i"],
        "del" | "erase" => &["/f", "/s", "/q"],
        "rd" | "rmdir" => &["/s", "/q"],
        "more" => &["/c", "/s", "/t8"],
        "setlocal" => &[
            "enabledelayedexpansion",
            "disabledelayedexpansion",
            "enableextensions",
            "disableextensions",
        ],
        "doskey" => &["/macros", "/history"],
        "if" => &["not", "exist", "defined", "errorlevel", "/i"],
        "for" => &["/l", "/d", "/r"],
        "yes" => &["-n"],
        "sleep" | "start-sleep" => &["-s", "-ms"],
        "timeout" => &["/t"],
        "help" | "man" | "get-help" | "get-command" | "gcm" => BUILTIN_NAMES,
        _ => &[],
    }
}

fn reverse_search(query: &str, history: &[String]) -> Option<String> {
    if query.is_empty() {
        return None;
    }
    let q = query.to_ascii_lowercase();
    history
        .iter()
        .rev()
        .find(|h| h.to_ascii_lowercase().contains(&q))
        .cloned()
}

fn token_start(before: &str) -> usize {
    let mut in_quotes = false;
    let mut last_ws = 0;
    for (i, c) in before.char_indices() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && c.is_whitespace() {
            last_ws = i + c.len_utf8();
        }
    }
    last_ws
}

fn compute_completions(before_cursor: &str, state: &ShellState) -> Vec<String> {
    let start = token_start(before_cursor);
    let token = &before_cursor[start..];
    let token_clean = token.trim_start_matches('"');
    let is_first_word = before_cursor[..start].trim().is_empty();

    let mut matches = Vec::new();
    let has_sep = token_clean.contains('\\') || token_clean.contains('/');

    if is_first_word && !has_sep {
        let lower = token_clean.to_ascii_lowercase();
        for &b in BUILTIN_NAMES {
            if b.starts_with(&lower) {
                matches.push(b.to_string());
            }
        }
        for k in state.aliases.keys() {
            if k.starts_with(&lower) && !matches.contains(k) {
                matches.push(k.clone());
            }
        }
    }

    // Complete file/directory paths
    let (search_dir, prefix_part, display_prefix) = if let Some(sep) = token_clean.rfind(['\\', '/']) {
        let d_part = &token_clean[..=sep];
        let name_part = &token_clean[sep + 1..];
        (state.resolve_path(d_part), name_part.to_ascii_lowercase(), d_part.to_string())
    } else {
        (state.cwd.clone(), token_clean.to_ascii_lowercase(), String::new())
    };

    if let Ok(rd) = fs::read_dir(&search_dir) {
        let mut path_hits = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.to_ascii_lowercase().starts_with(&prefix_part) {
                let mut candidate = format!("{}{}", display_prefix, name);
                if Path::new(&e.path()).is_dir() && !candidate.ends_with('\\') {
                    candidate.push('\\');
                }
                if candidate.contains(' ') {
                    candidate = format!("\"{}\"", candidate);
                }
                path_hits.push(candidate);
            }
        }
        path_hits.sort();
        matches.extend(path_hits);
    }

    matches.dedup();
    matches
}

fn redraw(
    prompt: &str,
    line: &[char],
    cursor: usize,
    state: &ShellState,
    search_mode: bool,
    search_query: &str,
) {
    let text: String = line.iter().collect();
    let suggestion = if !search_mode && cursor == line.len() {
        find_suggestion(line, state)
    } else {
        None
    };

    let mut out = io::stdout();
    let _ = write!(out, "\r\x1b[2K");
    if search_mode {
        let _ = write!(out, "(reverse-i-search)`{}`: {}", search_query, text);
    } else {
        let _ = write!(out, "{}{}", prompt, text);
        if let Some(ref ghost) = suggestion {
            if state.color_enabled {
                let _ = write!(out, "\x1b[90m{}\x1b[0m", ghost);
            }
        }
    }
    let tail_len = line.len().saturating_sub(cursor)
        + suggestion.as_ref().map(|g| g.chars().count()).unwrap_or(0);
    if tail_len > 0 && !search_mode {
        let _ = write!(out, "\x1b[{}D", tail_len);
    }
    let _ = out.flush();
}
