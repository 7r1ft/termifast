use std::path::Path;

use crate::state::ShellState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainOp {
    Always, // &
    And,    // &&
    Or,     // ||
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedirectKind {
    Stdin,        // <
    StdoutTrunc,  // > / 1>
    StdoutAppend, // >> / 1>>
    StderrTrunc,  // 2>
    StderrAppend, // 2>>
    StderrToOut,  // 2>&1
    StdoutToErr,  // 1>&2
}

#[derive(Debug, Clone)]
pub struct Redirect {
    pub kind: RedirectKind,
    pub target: String,
}

#[derive(Debug, Clone)]
pub struct ParsedCommand {
    pub raw: String,
    pub suppress_echo: bool,
    pub redirects: Vec<Redirect>,
}

#[derive(Debug, Clone)]
pub struct Pipeline {
    pub stages: Vec<ParsedCommand>,
}

#[derive(Debug, Clone)]
pub struct ChainEntry {
    pub op: ChainOp,
    pub pipeline: Pipeline,
}

/// Expand `%VAR%`, `%VAR:old=new%`, `%VAR:~off,len%`, batch args `%0`..`%9`,
/// `%*`, `%~...`, and `for` variables `%i` / `%%i`.
pub fn expand_percent_vars(input: &str, state: &mut ShellState, in_batch: bool) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        if chars[i] != '%' {
            out.push(chars[i]);
            i += 1;
            continue;
        }

        // Check `%%`
        if i + 1 < len && chars[i + 1] == '%' {
            if in_batch {
                // In batch files, %% is an escaped literal %, unless followed by a for-var
                if i + 2 < len && chars[i + 2] == '~' {
                    if let Some((val, consumed)) =
                        expand_modifier(&chars[i + 2..], state, true)
                    {
                        out.push_str(&val);
                        i += 2 + consumed;
                        continue;
                    }
                }
                if i + 2 < len && state.for_vars.contains_key(&chars[i + 2]) {
                    out.push_str(state.for_vars.get(&chars[i + 2]).unwrap());
                    i += 3;
                    continue;
                }
            }
            out.push('%');
            i += 2;
            continue;
        }

        // Batch / FOR modifier `%~...`
        if i + 1 < len && chars[i + 1] == '~' {
            if let Some((val, consumed)) = expand_modifier(&chars[i + 1..], state, false) {
                out.push_str(&val);
                i += 1 + consumed;
                continue;
            }
        }

        // `%*` all batch arguments
        if i + 1 < len && chars[i + 1] == '*' {
            if let Some(frame) = state.batch_stack.last() {
                if frame.args.len() > 1 {
                    out.push_str(&frame.args[1..].join(" "));
                }
                i += 2;
                continue;
            }
        }

        // `%0`..`%9` batch arguments
        if i + 1 < len && chars[i + 1].is_ascii_digit() {
            let idx = (chars[i + 1] as u8 - b'0') as usize;
            if let Some(frame) = state.batch_stack.last() {
                if let Some(arg) = frame.args.get(idx) {
                    out.push_str(arg);
                }
                i += 2;
                continue;
            }
        }

        // Interactive FOR variable `%i`
        if !in_batch && i + 1 < len && chars[i + 1].is_ascii_alphabetic() {
            let is_single_var = i + 2 >= len || chars[i + 2] != '%';
            if is_single_var {
                if let Some(val) = state.for_vars.get(&chars[i + 1]) {
                    out.push_str(val);
                    i += 2;
                    continue;
                }
            }
        }

        // Named variable `%NAME%`, `%NAME:~off,len%`, `%NAME:old=new%`
        if let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '%') {
            let expr: String = chars[i + 1..i + 1 + end_rel].iter().collect();
            if !expr.is_empty() {
                if let Some(val) = eval_var_expr(&expr, state) {
                    out.push_str(&val);
                } else if in_batch {
                    // In batch scripts, undefined %VAR% expands to empty string
                } else {
                    // Interactive CMD leaves undefined %VAR% literal
                    out.push('%');
                    out.push_str(&expr);
                    out.push('%');
                }
                i += end_rel + 2;
                continue;
            }
        }

        out.push('%');
        i += 1;
    }

    out
}

/// Expand `!VAR!` delayed expansion variables.
pub fn expand_delayed_vars(input: &str, state: &mut ShellState) -> String {
    if !state.delayed_expansion || !input.contains('!') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len() + 8);
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;
    while i < len {
        if chars[i] == '!' {
            if let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '!') {
                let expr: String = chars[i + 1..i + 1 + end_rel].iter().collect();
                if !expr.is_empty() {
                    if let Some(val) = eval_var_expr(&expr, state) {
                        out.push_str(&val);
                    }
                    i += end_rel + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn eval_var_expr(expr: &str, state: &mut ShellState) -> Option<String> {
    if let Some(colon_pos) = expr.find(':') {
        let name = &expr[..colon_pos];
        let mod_spec = &expr[colon_pos + 1..];
        let val = state.get_env(name)?;
        if let Some(slice_spec) = mod_spec.strip_prefix('~') {
            return Some(apply_substring(&val, slice_spec));
        }
        if let Some(eq_pos) = mod_spec.find('=') {
            let old = &mod_spec[..eq_pos];
            let new = &mod_spec[eq_pos + 1..];
            if old.is_empty() {
                return Some(val);
            }
            // Case-insensitive replace (exact CMD behavior)
            if let Some(star_rest) = old.strip_prefix('*') {
                if let Some(pos) = val
                    .to_ascii_lowercase()
                    .find(&star_rest.to_ascii_lowercase())
                {
                    return Some(format!("{}{}", new, &val[pos + star_rest.len()..]));
                }
                return Some(val);
            }
            return Some(replace_case_insensitive(&val, old, new));
        }
        return Some(val);
    }
    state.get_env(expr)
}

fn apply_substring(val: &str, spec: &str) -> String {
    let chars: Vec<char> = val.chars().collect();
    let len = chars.len() as isize;
    let mut parts = spec.split(',');
    let start_raw: isize = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let start = if start_raw < 0 {
        (len + start_raw).max(0) as usize
    } else {
        (start_raw as usize).min(chars.len())
    };

    if let Some(count_str) = parts.next() {
        let count_raw: isize = count_str.trim().parse().unwrap_or(len);
        let end = if count_raw < 0 {
            (len + count_raw).max(start as isize) as usize
        } else {
            (start + count_raw as usize).min(chars.len())
        };
        chars[start..end].iter().collect()
    } else {
        chars[start..].iter().collect()
    }
}

fn replace_case_insensitive(text: &str, old: &str, new: &str) -> String {
    let text_lower = text.to_ascii_lowercase();
    let old_lower = old.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    while let Some(found) = text_lower[pos..].find(&old_lower) {
        out.push_str(&text[pos..pos + found]);
        out.push_str(new);
        pos += found + old_lower.len();
    }
    out.push_str(&text[pos..]);
    out
}

/// Expand `%~f1`, `%~d1`, `%~p1`, `%~n1`, `%~x1`, `%~nx1`, `%~dp0`, `%~z1`, etc.
fn expand_modifier(slice: &[char], state: &ShellState, _is_for_batch: bool) -> Option<(String, usize)> {
    // slice starts with '~'
    let mut i = 1;
    let mut flags = String::new();
    while i < slice.len() {
        let c = slice[i].to_ascii_lowercase();
        if matches!(c, 'f' | 'd' | 'p' | 'n' | 'x' | 's' | 'a' | 't' | 'z') {
            flags.push(c);
            i += 1;
        } else {
            break;
        }
    }
    if i >= slice.len() {
        return None;
    }
    let var_ch = slice[i];
    let raw_val = if var_ch.is_ascii_digit() {
        let idx = (var_ch as u8 - b'0') as usize;
        state.batch_stack.last()?.args.get(idx)?.clone()
    } else if var_ch.is_ascii_alphabetic() {
        state.for_vars.get(&var_ch)?.clone()
    } else {
        return None;
    };

    let unquoted = raw_val.trim_matches('"').to_string();
    if flags.is_empty() {
        return Some((unquoted, i + 1));
    }

    let abs = state.resolve_path(&unquoted);
    let abs_str = abs.to_string_lossy().into_owned();
    let path = Path::new(&abs_str);
    let mut out = String::new();

    if flags.contains('z') {
        let sz = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        out.push_str(&sz.to_string());
    } else if flags.contains('f') {
        out.push_str(&abs_str);
    } else {
        if flags.contains('d') {
            if abs_str.len() >= 2 && abs_str.as_bytes()[1] == b':' {
                out.push_str(&abs_str[..2]);
            }
        }
        if flags.contains('p') {
            let parent = path
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let p_no_drive = if parent.len() >= 2 && parent.as_bytes()[1] == b':' {
                &parent[2..]
            } else {
                parent.as_str()
            };
            out.push_str(p_no_drive);
            if !out.ends_with('\\') && !out.ends_with('/') {
                out.push('\\');
            }
        }
        if flags.contains('n') {
            if let Some(stem) = path.file_stem() {
                out.push_str(&stem.to_string_lossy());
            }
        }
        if flags.contains('x') {
            if let Some(ext) = path.extension() {
                out.push('.');
                out.push_str(&ext.to_string_lossy());
            }
        }
    }

    Some((out, i + 1))
}

/// Split a command line into `&&`, `||`, `&` chain entries, respecting quotes,
/// parentheses, and `^` escapes.
pub fn parse_line(line: &str) -> Vec<ChainEntry> {
    let mut entries = Vec::new();
    let mut current = String::new();
    let mut current_op = ChainOp::Always;

    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_quotes = false;
    let mut paren_depth: usize = 0;

    while i < len {
        let c = chars[i];
        if c == '^' && !in_quotes && i + 1 < len {
            current.push(c);
            current.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '"' {
            in_quotes = !in_quotes;
            current.push(c);
            i += 1;
            continue;
        }
        if !in_quotes {
            if c == '(' {
                paren_depth += 1;
                current.push(c);
                i += 1;
                continue;
            }
            if c == ')' && paren_depth > 0 {
                paren_depth -= 1;
                current.push(c);
                i += 1;
                continue;
            }
            if paren_depth == 0 {
                if c == '&' {
                    // Don't split redirections like 2>&1 or 1>&2
                    let prev_gt = current.trim_end().ends_with('>');
                    if !prev_gt {
                        let trimmed = current.trim().to_string();
                        if !trimmed.is_empty() {
                            entries.push(ChainEntry {
                                op: current_op,
                                pipeline: parse_pipeline(&trimmed),
                            });
                        }
                        current.clear();
                        if i + 1 < len && chars[i + 1] == '&' {
                            current_op = ChainOp::And;
                            i += 2;
                        } else {
                            current_op = ChainOp::Always;
                            i += 1;
                        }
                        continue;
                    }
                } else if c == '|' && i + 1 < len && chars[i + 1] == '|' {
                    let trimmed = current.trim().to_string();
                    if !trimmed.is_empty() {
                        entries.push(ChainEntry {
                            op: current_op,
                            pipeline: parse_pipeline(&trimmed),
                        });
                    }
                    current.clear();
                    current_op = ChainOp::Or;
                    i += 2;
                    continue;
                }
            }
        }
        current.push(c);
        i += 1;
    }

    let trimmed = current.trim().to_string();
    if !trimmed.is_empty() {
        entries.push(ChainEntry {
            op: current_op,
            pipeline: parse_pipeline(&trimmed),
        });
    }

    entries
}

fn parse_pipeline(segment: &str) -> Pipeline {
    let mut stages = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = segment.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_quotes = false;
    let mut paren_depth: usize = 0;

    while i < len {
        let c = chars[i];
        if c == '^' && !in_quotes && i + 1 < len {
            current.push(c);
            current.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '"' {
            in_quotes = !in_quotes;
            current.push(c);
            i += 1;
            continue;
        }
        if !in_quotes {
            if c == '(' {
                paren_depth += 1;
            } else if c == ')' && paren_depth > 0 {
                paren_depth -= 1;
            } else if c == '|' && paren_depth == 0 {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    stages.push(parse_single_command(trimmed));
                }
                current.clear();
                i += 1;
                continue;
            }
        }
        current.push(c);
        i += 1;
    }

    let trimmed = current.trim();
    if !trimmed.is_empty() {
        stages.push(parse_single_command(trimmed));
    }

    Pipeline { stages }
}

pub fn parse_single_command(raw_in: &str) -> ParsedCommand {
    let mut s = raw_in.trim();
    let mut suppress_echo = false;
    while let Some(rest) = s.strip_prefix('@') {
        suppress_echo = true;
        s = rest.trim_start();
    }

    // Do not strip redirections inside `if`/`for`/`echo`? Actually redirections
    // apply outside quotes & outside parenthesized blocks.
    let mut out = String::with_capacity(s.len());
    let mut redirects = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_quotes = false;
    let mut paren_depth: usize = 0;

    // Check if the command is `if`, `for`, or `rem` — leave their inner syntax untouched
    let first_word = s
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_compound = matches!(first_word.as_str(), "if" | "for" | "rem") || s.starts_with("::");
    if is_compound || s.starts_with('(') {
        return ParsedCommand {
            raw: s.to_string(),
            suppress_echo,
            redirects,
        };
    }

    while i < len {
        let c = chars[i];
        if c == '^' && !in_quotes && i + 1 < len {
            out.push(c);
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '"' {
            in_quotes = !in_quotes;
            out.push(c);
            i += 1;
            continue;
        }
        if !in_quotes {
            if c == '(' {
                paren_depth += 1;
                out.push(c);
                i += 1;
                continue;
            }
            if c == ')' && paren_depth > 0 {
                paren_depth -= 1;
                out.push(c);
                i += 1;
                continue;
            }
            if paren_depth == 0 {
                // Check `2>&1`, `1>&2`, `2>>`, `2>`, `1>>`, `1>`, `>>`, `>`, `<`
                if (c == '2' || c == '1')
                    && i + 1 < len
                    && chars[i + 1] == '>'
                    && (i == 0 || chars[i - 1].is_whitespace())
                {
                    if i + 3 < len && chars[i + 2] == '&' {
                        if c == '2' && chars[i + 3] == '1' {
                            redirects.push(Redirect {
                                kind: RedirectKind::StderrToOut,
                                target: String::new(),
                            });
                            i += 4;
                            continue;
                        } else if c == '1' && chars[i + 3] == '2' {
                            redirects.push(Redirect {
                                kind: RedirectKind::StdoutToErr,
                                target: String::new(),
                            });
                            i += 4;
                            continue;
                        }
                    }
                    let append = i + 2 < len && chars[i + 2] == '>';
                    let next_idx = if append { i + 3 } else { i + 2 };
                    let (target, consumed) = read_redirect_target(&chars[next_idx..]);
                    let kind = match (c, append) {
                        ('2', true) => RedirectKind::StderrAppend,
                        ('2', false) => RedirectKind::StderrTrunc,
                        (_, true) => RedirectKind::StdoutAppend,
                        (_, false) => RedirectKind::StdoutTrunc,
                    };
                    redirects.push(Redirect { kind, target });
                    i = next_idx + consumed;
                    continue;
                }
                if c == '>' {
                    let append = i + 1 < len && chars[i + 1] == '>';
                    let next_idx = if append { i + 2 } else { i + 1 };
                    let (target, consumed) = read_redirect_target(&chars[next_idx..]);
                    redirects.push(Redirect {
                        kind: if append {
                            RedirectKind::StdoutAppend
                        } else {
                            RedirectKind::StdoutTrunc
                        },
                        target,
                    });
                    i = next_idx + consumed;
                    continue;
                }
                if c == '<' {
                    let (target, consumed) = read_redirect_target(&chars[i + 1..]);
                    redirects.push(Redirect {
                        kind: RedirectKind::Stdin,
                        target,
                    });
                    i = i + 1 + consumed;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }

    ParsedCommand {
        raw: out.trim().to_string(),
        suppress_echo,
        redirects,
    }
}

fn read_redirect_target(chars: &[char]) -> (String, usize) {
    let mut i = 0;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    let mut target = String::new();
    let mut in_quotes = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            in_quotes = !in_quotes;
            i += 1;
            continue;
        }
        if !in_quotes && (c.is_whitespace() || c == '>' || c == '<') {
            break;
        }
        target.push(c);
        i += 1;
    }
    (target, i)
}

/// Split a command string into `(command_name, raw_args_str)` while respecting quotes
/// and CMD punctuation like `echo.`, `cd..`, `cd\`.
pub fn split_command_and_args(raw: &str) -> (&str, &str) {
    let s = raw.trim_start();
    if s.is_empty() {
        return ("", "");
    }
    if s.starts_with('"') {
        if let Some(end) = s[1..].find('"') {
            let cmd = &s[1..1 + end];
            let rest = s[2 + end..].trim_start();
            return (cmd, rest);
        }
        return (&s[1..], "");
    }

    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            return (&s[..i], s[i..].trim_start());
        }
        // Special CMD glued delimiters like `echo.`, `echo/`, `cd..`, `cd\`
        if i > 0 && (b == b'.' || b == b'\\' || b == b'/') {
            let head = &s[..i].to_ascii_lowercase();
            if matches!(head.as_str(), "echo" | "cd" | "chdir" | "dir" | "cls" | "type") {
                return (&s[..i], &s[i..]);
            }
        }
        i += 1;
    }
    (s, "")
}

/// Tokenize CMD arguments, stripping quotes and unescaping `^`.
pub fn tokenize_args(args: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = args.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_quotes = false;
    let mut had_token = false;

    while i < len {
        let c = chars[i];
        if c == '^' && !in_quotes && i + 1 < len {
            cur.push(chars[i + 1]);
            had_token = true;
            i += 2;
            continue;
        }
        if c == '"' {
            in_quotes = !in_quotes;
            had_token = true;
            i += 1;
            continue;
        }
        if !in_quotes && c.is_whitespace() {
            if had_token || !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
                had_token = false;
            }
            i += 1;
            continue;
        }
        cur.push(c);
        had_token = true;
        i += 1;
    }
    if had_token || !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

/// Unescape `^` outside double quotes for `echo` and similar raw-text commands.
pub fn unescape_carets(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut in_quotes = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            in_quotes = !in_quotes;
            out.push(c);
            i += 1;
        } else if c == '^' && !in_quotes && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            i += 2;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Simple wildcard matcher for CMD `*` and `?` (case-insensitive).
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
