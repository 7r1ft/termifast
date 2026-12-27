use std::fs;
use std::io::{self, Read, Write};
use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::parser::{tokenize_args, unescape_carets};
use crate::state::{format_cmd_date, format_cmd_time, ShellState};
use crate::win32;

pub fn cmd_echo(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    if args_raw.is_empty() {
        let _ = writeln!(stdout, "ECHO is {}.", if state.echo_on { "on" } else { "off" });
        return 0;
    }
    // `echo.` or `echo/` prints a blank line (or text immediately after)
    if args_raw == "." || args_raw == "/" || args_raw == ":" || args_raw == ";" || args_raw == "+" {
        let _ = writeln!(stdout);
        return 0;
    }
    if let Some(rest) = args_raw.strip_prefix('.') {
        let _ = writeln!(stdout, "{}", unescape_carets(rest));
        return 0;
    }
    let trimmed = args_raw.trim();
    if trimmed.eq_ignore_ascii_case("on") {
        state.echo_on = true;
        return 0;
    }
    if trimmed.eq_ignore_ascii_case("off") {
        state.echo_on = false;
        return 0;
    }
    let _ = writeln!(stdout, "{}", unescape_carets(args_raw));
    0
}

pub fn cmd_cls(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    if state.color_enabled {
        let _ = write!(stdout, "\x1b[2J\x1b[H");
        let _ = stdout.flush();
    }
    win32::clear_screen();
    0
}

pub fn cmd_exit(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut exit_batch_only = false;
    let mut code = state.errorlevel;
    for t in tokens {
        if t.eq_ignore_ascii_case("/b") {
            exit_batch_only = true;
        } else if let Ok(n) = t.parse::<i32>() {
            code = n;
        }
    }
    if exit_batch_only {
        if let Some(frame) = state.batch_stack.last_mut() {
            frame.exit_batch = true;
            return code;
        }
    }
    state.should_exit = true;
    state.exit_code = code;
    code
}

pub fn cmd_set(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.is_empty() {
        for (_, (orig, val)) in &state.env_map {
            let _ = writeln!(stdout, "{}={}", orig, val);
        }
        return 0;
    }

    let lower = trimmed.to_ascii_lowercase();
    // `set /a expr` — arithmetic evaluation
    if lower.starts_with("/a") && (trimmed.len() == 2 || trimmed.as_bytes()[2].is_ascii_whitespace()) {
        let expr = trimmed[2..].trim().trim_matches('"');
        match eval_set_a(expr, state) {
            Ok(val) => {
                // In interactive mode (outside batch), CMD prints the result
                if state.batch_stack.is_empty() {
                    let _ = writeln!(stdout, "{}", val);
                }
                return 0;
            }
            Err(msg) => {
                let _ = writeln!(stderr, "{}", msg);
                return 1;
            }
        }
    }

    // `set /p var=prompt`
    if lower.starts_with("/p") && (trimmed.len() == 2 || trimmed.as_bytes()[2].is_ascii_whitespace()) {
        let rest = trimmed[2..].trim().trim_matches('"');
        if let Some(eq) = rest.find('=') {
            let var = rest[..eq].trim();
            let prompt_text = &rest[eq + 1..];
            let _ = write!(stdout, "{}", prompt_text);
            let _ = stdout.flush();
            let mut input = String::new();
            if io::stdin().read_line(&mut input).is_ok() {
                let val = input.trim_end_matches(&['\r', '\n'][..]).to_string();
                if val.is_empty() {
                    state.remove_env(var);
                } else {
                    state.set_env(var, val);
                }
                return 0;
            }
            return 1;
        }
        let _ = writeln!(stderr, "The syntax of the command is incorrect.");
        return 1;
    }

    // `set "VAR=value"` or `set VAR=value`
    let unquoted = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    if let Some(eq) = unquoted.find('=') {
        let name = unquoted[..eq].trim();
        let val = &unquoted[eq + 1..];
        if name.is_empty() {
            let _ = writeln!(stderr, "The syntax of the command is incorrect.");
            return 1;
        }
        if val.is_empty() {
            state.remove_env(name);
        } else {
            state.set_env(name, val.to_string());
        }
        return 0;
    }

    // Prefix query: `set PA`
    let prefix = unquoted.to_ascii_uppercase();
    let mut found = false;
    for (up, (orig, val)) in &state.env_map {
        if up.starts_with(&prefix) {
            let _ = writeln!(stdout, "{}={}", orig, val);
            found = true;
        }
    }
    if !found {
        let _ = writeln!(stderr, "Environment variable {} not defined", unquoted);
        return 1;
    }
    0
}

// --- CMD `set /a` recursive-descent arithmetic evaluator ---
fn eval_set_a(expr: &str, state: &mut ShellState) -> Result<i64, String> {
    let mut last_val = 0i64;
    for part in expr.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        // Check compound assignment: var =, +=, -=, *=, /=, %=, &=, |=, ^=, <<=, >>=
        let assign_ops = [
            "<<=", ">>=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "=",
        ];
        let mut assigned = false;
        for op in assign_ops {
            if let Some(pos) = part.find(op) {
                // Ensure it's not `==`
                if op == "=" && part.as_bytes().get(pos + 1) == Some(&b'=') {
                    continue;
                }
                let lhs = part[..pos].trim();
                if !lhs.is_empty() && lhs.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    let rhs_str = part[pos + op.len()..].trim();
                    let rhs = eval_arith(rhs_str, state)?;
                    let cur = state
                        .get_env(lhs)
                        .and_then(|s| parse_cmd_int(s.trim()))
                        .unwrap_or(0);
                    let res = match op {
                        "=" => rhs,
                        "+=" => cur.wrapping_add(rhs),
                        "-=" => cur.wrapping_sub(rhs),
                        "*=" => cur.wrapping_mul(rhs),
                        "/=" => {
                            if rhs == 0 {
                                return Err("Divide by zero error.".into());
                            }
                            cur / rhs
                        }
                        "%=" => {
                            if rhs == 0 {
                                return Err("Divide by zero error.".into());
                            }
                            cur % rhs
                        }
                        "&=" => cur & rhs,
                        "|=" => cur | rhs,
                        "^=" => cur ^ rhs,
                        "<<=" => cur.wrapping_shl(rhs as u32),
                        ">>=" => cur.wrapping_shr(rhs as u32),
                        _ => rhs,
                    };
                    state.set_env(lhs, res.to_string());
                    last_val = res;
                    assigned = true;
                    break;
                }
            }
        }
        if !assigned {
            last_val = eval_arith(part, state)?;
        }
    }
    Ok(last_val)
}

fn parse_cmd_int(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else if s.len() > 1 && s.starts_with('0') && s.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        i64::from_str_radix(&s[1..], 8).ok()
    } else {
        s.parse::<i64>().ok()
    }
}

struct ArithParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    state: &'a mut ShellState,
}

impl<'a> ArithParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_bitor(&mut self) -> Result<i64, String> {
        let mut left = self.parse_bitxor()?;
        while self.peek() == Some(b'|') {
            self.pos += 1;
            left |= self.parse_bitxor()?;
        }
        Ok(left)
    }

    fn parse_bitxor(&mut self) -> Result<i64, String> {
        let mut left = self.parse_bitand()?;
        while self.peek() == Some(b'^') {
            self.pos += 1;
            left ^= self.parse_bitand()?;
        }
        Ok(left)
    }

    fn parse_bitand(&mut self) -> Result<i64, String> {
        let mut left = self.parse_shift()?;
        while self.peek() == Some(b'&') {
            self.pos += 1;
            left &= self.parse_shift()?;
        }
        Ok(left)
    }

    fn parse_shift(&mut self) -> Result<i64, String> {
        let mut left = self.parse_add()?;
        loop {
            self.skip_ws();
            if self.pos + 1 < self.bytes.len() && &self.bytes[self.pos..self.pos + 2] == b"<<" {
                self.pos += 2;
                let r = self.parse_add()?;
                left = left.wrapping_shl(r as u32);
            } else if self.pos + 1 < self.bytes.len() && &self.bytes[self.pos..self.pos + 2] == b">>" {
                self.pos += 2;
                let r = self.parse_add()?;
                left = left.wrapping_shr(r as u32);
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<i64, String> {
        let mut left = self.parse_mul()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    left = left.wrapping_add(self.parse_mul()?);
                }
                Some(b'-') => {
                    self.pos += 1;
                    left = left.wrapping_sub(self.parse_mul()?);
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<i64, String> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    left = left.wrapping_mul(self.parse_unary()?);
                }
                Some(b'/') => {
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    if r == 0 {
                        return Err("Divide by zero error.".into());
                    }
                    left /= r;
                }
                Some(b'%') => {
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    if r == 0 {
                        return Err("Divide by zero error.".into());
                    }
                    left %= r;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<i64, String> {
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            Some(b'~') => {
                self.pos += 1;
                Ok(!self.parse_unary()?)
            }
            Some(b'!') => {
                self.pos += 1;
                Ok(if self.parse_unary()? == 0 { 1 } else { 0 })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<i64, String> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return Err("Missing operand.".into());
        }
        if self.bytes[self.pos] == b'(' {
            self.pos += 1;
            let v = self.parse_bitor()?;
            if self.peek() == Some(b')') {
                self.pos += 1;
            } else {
                return Err("Missing operator.".into());
            }
            return Ok(v);
        }
        let start = self.pos;
        if self.bytes[self.pos].is_ascii_digit() {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphanumeric() {
                self.pos += 1;
            }
            let tok = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
            parse_cmd_int(tok).ok_or_else(|| "Invalid number.".into())
        } else if self.bytes[self.pos].is_ascii_alphabetic() || self.bytes[self.pos] == b'_' {
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
            {
                self.pos += 1;
            }
            let name = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
            Ok(self
                .state
                .get_env(name)
                .and_then(|s| parse_cmd_int(s.trim()))
                .unwrap_or(0))
        } else {
            Err("Invalid expression.".into())
        }
    }
}

fn eval_arith(expr: &str, state: &mut ShellState) -> Result<i64, String> {
    let mut p = ArithParser {
        bytes: expr.as_bytes(),
        pos: 0,
        state,
    };
    p.parse_bitor()
}

pub fn cmd_setlocal(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    state.push_local();
    for tok in tokenize_args(args_raw) {
        match tok.to_ascii_lowercase().as_str() {
            "enabledelayedexpansion" => state.delayed_expansion = true,
            "disabledelayedexpansion" => state.delayed_expansion = false,
            "enableextensions" => state.extensions = true,
            "disableextensions" => state.extensions = false,
            _ => {}
        }
    }
    0
}

pub fn cmd_endlocal(
    _args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    state.pop_local();
    0
}

pub fn cmd_path(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.is_empty() {
        let p = state.get_env("PATH").unwrap_or_default();
        if p.is_empty() {
            let _ = writeln!(stdout, "No Path");
        } else {
            let _ = writeln!(stdout, "PATH={}", p);
        }
        return 0;
    }
    if trimmed == ";" {
        state.remove_env("PATH");
        return 0;
    }
    let val = trimmed.strip_prefix('=').unwrap_or(trimmed).trim();
    state.set_env("PATH", val.to_string());
    0
}

pub fn cmd_prompt(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let val = if args_raw.trim().is_empty() {
        "$P$G".to_string()
    } else {
        args_raw.to_string()
    };
    state.prompt = val.clone();
    state.set_env("PROMPT", val);
    0
}

pub fn cmd_title(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    state.title = args_raw.to_string();
    win32::set_console_title(args_raw);
    0
}

fn hex_to_ansi_fg(n: u16) -> u8 {
    match n & 0xF {
        0 => 30,
        1 => 34,
        2 => 32,
        3 => 36,
        4 => 31,
        5 => 35,
        6 => 33,
        7 => 37,
        8 => 90,
        9 => 94,
        10 => 92,
        11 => 96,
        12 => 91,
        13 => 95,
        14 => 93,
        _ => 97,
    }
}

pub fn cmd_color(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed == "/?" {
        let _ = writeln!(
            stdout,
            "Sets console foreground and background colors.\n\n\
             COLOR [attr]   (two hex digits: BG FG, or one digit: FG, or none to reset)\n\n\
                 0 = Black       8 = Gray\n\
                 1 = Blue        9 = Light Blue\n\
                 2 = Green       A = Light Green\n\
                 3 = Aqua        B = Light Aqua\n\
                 4 = Red         C = Light Red\n\
                 5 = Purple      D = Light Purple\n\
                 6 = Yellow      E = Light Yellow\n\
                 7 = White       F = Bright White\n\n\
             Example: COLOR 0A"
        );
        return 0;
    }
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("reset") {
        if state.color_enabled {
            let _ = write!(stdout, "\x1b[0m");
            let _ = stdout.flush();
        }
        return 0;
    }
    let (bg, fg) = if trimmed.len() == 1 {
        match u16::from_str_radix(trimmed, 16) {
            Ok(f) => (0u16, f),
            Err(_) => {
                let _ = writeln!(stderr, "Invalid color attribute. Use COLOR /? for help.");
                return 1;
            }
        }
    } else if trimmed.len() == 2 {
        match (
            u16::from_str_radix(&trimmed[0..1], 16),
            u16::from_str_radix(&trimmed[1..2], 16),
        ) {
            (Ok(b), Ok(f)) if b != f => (b, f),
            _ => {
                let _ = writeln!(stderr, "Invalid color attribute. BG and FG cannot match.");
                return 1;
            }
        }
    } else {
        let _ = writeln!(stderr, "Invalid color attribute. Use COLOR /? for help.");
        return 1;
    };

    if state.color_enabled {
        let _ = write!(
            stdout,
            "\x1b[{};{}m",
            hex_to_ansi_fg(bg) + 10,
            hex_to_ansi_fg(fg)
        );
        let _ = stdout.flush();
    } else {
        let _ = win32::set_console_color_attr((bg << 4) | fg);
    }
    0
}

pub fn cmd_date(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{}", format_cmd_date());
    0
}

pub fn cmd_time(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{}", format_cmd_time());
    0
}

pub fn cmd_ver(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let v = state.get_windows_ver();
    let _ = writeln!(
        stdout,
        "\nTermiFast [Version {}]  (Windows {})",
        env!("CARGO_PKG_VERSION"),
        v
    );
    0
}

pub fn cmd_vol(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    let drive = if trimmed.is_empty() {
        crate::state::drive_letter_of(&state.cwd).unwrap_or('C')
    } else {
        trimmed.as_bytes()[0].to_ascii_uppercase() as char
    };
    let root = format!("{}:\\", drive);
    match win32::get_volume_info(&root) {
        Some((label, serial, fs_name)) => {
            if label.is_empty() {
                let _ = writeln!(stdout, " Volume in drive {} has no label.", drive);
            } else {
                let _ = writeln!(stdout, " Volume in drive {} is {}", drive, label);
            }
            let _ = writeln!(
                stdout,
                " Volume Serial Number is {:04X}-{:04X} ({})",
                (serial >> 16) & 0xFFFF,
                serial & 0xFFFF,
                fs_name
            );
            0
        }
        None => {
            let _ = writeln!(stderr, "The system cannot find the drive specified.");
            1
        }
    }
}

pub fn cmd_chcp(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.is_empty() {
        let _ = writeln!(stdout, "Active code page: {}", win32::get_output_cp());
        return 0;
    }
    match trimmed.parse::<u32>() {
        Ok(cp) if win32::set_code_page(cp) => {
            let _ = writeln!(stdout, "Active code page: {}", cp);
            0
        }
        _ => {
            let _ = writeln!(stderr, "Invalid code page");
            1
        }
    }
}

pub fn cmd_pushd(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.is_empty() {
        for d in state.dir_stack.iter().rev() {
            let _ = writeln!(stdout, "{}", d.to_string_lossy());
        }
        return 0;
    }
    let prev = state.cwd.clone();
    let target = state.resolve_path(trimmed);
    if !target.is_dir() {
        let _ = writeln!(stderr, "The system cannot find the path specified.");
        return 1;
    }
    if let Err(e) = state.set_cwd(&target) {
        let _ = writeln!(stderr, "{}", e);
        return 1;
    }
    state.dir_stack.push(prev);
    0
}

pub fn cmd_popd(
    _args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    if let Some(prev) = state.dir_stack.pop() {
        let _ = state.set_cwd(&prev);
    }
    0
}

pub fn cmd_dirs(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{}", state.cwd_display());
    for d in state.dir_stack.iter().rev() {
        let _ = writeln!(stdout, "{}", d.to_string_lossy());
    }
    0
}

pub fn cmd_doskey(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let trimmed = args_raw.trim();
    if trimmed.eq_ignore_ascii_case("/macros") {
        let mut keys: Vec<_> = state.aliases.keys().collect();
        keys.sort();
        for k in keys {
            let _ = writeln!(stdout, "{}={}", k, state.aliases[k]);
        }
        return 0;
    }
    if trimmed.eq_ignore_ascii_case("/history") {
        for h in &state.history {
            let _ = writeln!(stdout, "{}", h);
        }
        return 0;
    }
    if let Some(eq) = trimmed.find('=') {
        let name = trimmed[..eq].trim().to_ascii_lowercase();
        let val = trimmed[eq + 1..].trim();
        if val.is_empty() {
            state.aliases.remove(&name);
        } else {
            state.aliases.insert(name, val.to_string());
        }
        return 0;
    }
    0
}

pub fn cmd_pause(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = write!(stdout, "Press any key to continue . . . ");
    let _ = stdout.flush();
    let _guard = win32::RawConsoleGuard::enter();
    let _ = win32::read_key();
    let _ = writeln!(stdout);
    0
}

pub fn cmd_more(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut clear_page = false;
    let mut squeeze_blanks = false;
    let mut tab_size = 8usize;
    let mut start_line = 0usize;
    let mut files = Vec::new();

    for t in tokens {
        let low = t.to_ascii_lowercase();
        if low == "/?" {
            let _ = writeln!(
                stdout,
                "Displays output one screen at a time.\n\nMORE [/C] [/S] [/Tn] [+n] [files]\n\n  /C   Clear screen before displaying page\n  /S   Squeeze multiple blank lines into a single line\n  /Tn  Expand tabs to n spaces (default 8)\n  +n   Start displaying at line n"
            );
            return 0;
        } else if low == "/c" {
            clear_page = true;
        } else if low == "/s" {
            squeeze_blanks = true;
        } else if low == "/e" || low == "/p" {
            // accepted compatibility flags
        } else if let Some(n) = low.strip_prefix("/t") {
            tab_size = n.parse().unwrap_or(8).max(1);
        } else if let Some(n) = low.strip_prefix('+') {
            start_line = n.parse::<usize>().unwrap_or(1).saturating_sub(1);
        } else {
            files.push(t);
        }
    }

    let raw_content = if !files.is_empty() {
        let mut buf = String::new();
        for t in files {
            let p = state.resolve_path(&t);
            match fs::read_to_string(&p) {
                Ok(s) => buf.push_str(&s),
                Err(_) => {
                    let _ = writeln!(stderr, "Cannot access file {}", t);
                    return 1;
                }
            }
        }
        buf
    } else if let Some(d) = stdin_data {
        String::from_utf8_lossy(d).into_owned()
    } else {
        let mut buf = String::new();
        let _ = io::stdin().read_to_string(&mut buf);
        buf
    };

    let tab_spaces = " ".repeat(tab_size);
    let mut lines: Vec<String> = Vec::new();
    let mut prev_blank = false;
    for l in raw_content.lines().skip(start_line) {
        let is_blank = l.trim().is_empty();
        if squeeze_blanks && is_blank && prev_blank {
            continue;
        }
        prev_blank = is_blank;
        if l.contains('\t') {
            lines.push(l.replace('\t', &tab_spaces));
        } else {
            lines.push(l.to_string());
        }
    }

    if !state.is_tty {
        for l in &lines {
            let _ = writeln!(stdout, "{}", l);
        }
        return 0;
    }

    if clear_page {
        let _ = write!(stdout, "\x1b[2J\x1b[H");
        win32::clear_screen();
    }

    let (_, rows) = win32::console_size();
    let page = rows.saturating_sub(2).max(10);
    for (i, line) in lines.iter().enumerate() {
        let _ = writeln!(stdout, "{}", line);
        if (i + 1) % page == 0 && i + 1 < lines.len() {
            let pct = ((i + 1) * 100) / lines.len().max(1);
            let _ = write!(stdout, "-- More ({}%) --", pct);
            let _ = stdout.flush();
            if let Some(_g) = win32::RawConsoleGuard::enter() {
                if let Some(k) = win32::read_key() {
                    let _ = write!(stdout, "\r                  \r");
                    if matches!(k, win32::KeyInput::Char('q') | win32::KeyInput::Char('Q') | win32::KeyInput::Ctrl('c')) {
                        break;
                    }
                    if clear_page {
                        let _ = write!(stdout, "\x1b[2J\x1b[H");
                        win32::clear_screen();
                    }
                }
            } else {
                let _ = writeln!(stdout);
            }
        }
    }
    0
}

pub fn cmd_choice(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut choices = "YN".to_string();
    let mut hide = false;
    let mut case_sensitive = false;
    let mut msg = String::new();
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "/c" => {
                i += 1;
                if let Some(c) = tokens.get(i) {
                    choices = c.clone();
                }
            }
            "/n" => hide = true,
            "/cs" => case_sensitive = true,
            "/m" => {
                i += 1;
                if let Some(m) = tokens.get(i) {
                    msg = m.clone();
                }
            }
            "/?" => {
                let _ = writeln!(stdout, "CHOICE [/C choices] [/N] [/CS] [/M text]");
                return 0;
            }
            _ => {}
        }
        i += 1;
    }
    if !msg.is_empty() {
        let _ = write!(stdout, "{} ", msg);
    }
    if !hide {
        let list: Vec<String> = choices.chars().map(|c| c.to_string()).collect();
        let _ = write!(stdout, "[{}]?", list.join(","));
    }
    let _ = stdout.flush();

    let _guard = win32::RawConsoleGuard::enter();
    loop {
        match win32::read_key() {
            Some(win32::KeyInput::Char(ch)) => {
                let idx = choices.chars().position(|c| {
                    if case_sensitive {
                        c == ch
                    } else {
                        c.eq_ignore_ascii_case(&ch)
                    }
                });
                if let Some(pos) = idx {
                    let _ = writeln!(stdout, "{}", ch);
                    return (pos + 1) as i32;
                }
            }
            Some(win32::KeyInput::Ctrl('c')) => {
                let _ = writeln!(stdout, "^C");
                return 0;
            }
            None => {
                let _ = writeln!(stderr, "Input aborted.");
                return 255;
            }
            _ => {}
        }
    }
}

pub fn cmd_clip(
    _args_raw: &str,
    _state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let data = if let Some(d) = stdin_data {
        d.to_vec()
    } else {
        let mut buf = Vec::new();
        let _ = io::stdin().read_to_end(&mut buf);
        buf
    };
    match Command::new("clip")
        .stdin(std::process::Stdio::piped())
        .spawn()
    {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&data);
            }
            child.wait().ok().and_then(|s| s.code()).unwrap_or(0)
        }
        Err(e) => {
            let _ = writeln!(stderr, "CLIP failed: {}", e);
            1
        }
    }
}

pub fn cmd_uptime(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let mut s = win32::uptime_secs();
    let d = s / 86_400;
    s %= 86_400;
    let h = s / 3600;
    s %= 3600;
    let m = s / 60;
    s %= 60;
    let _ = writeln!(stdout, "Uptime: {}d {}h {}m {}s", d, h, m, s);
    0
}

pub fn cmd_mem(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    if let Some((used, total, pct)) = win32::memory_info() {
        let u_mb = used / (1024 * 1024);
        let t_mb = total / (1024 * 1024);
        let f_mb = t_mb.saturating_sub(u_mb);
        let _ = writeln!(stdout, "Total Memory: {} MB", t_mb);
        let _ = writeln!(stdout, "Used Memory:  {} MB ({}%)", u_mb, pct);
        let _ = writeln!(stdout, "Free Memory:  {} MB", f_mb);
        0
    } else {
        1
    }
}

pub fn cmd_systeminfo(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    if !args_raw.trim().is_empty() {
        // Delegate flags like /fo csv to Windows systeminfo.exe
        if let Ok(out) = Command::new("systeminfo").args(tokenize_args(args_raw)).output() {
            let _ = stdout.write_all(&out.stdout);
            let _ = stderr.write_all(&out.stderr);
            return out.status.code().unwrap_or(0);
        }
    }
    let (edition, display, build) = win32::os_info();
    let (cpu, cores, arch) = win32::cpu_info();
    let _ = writeln!(stdout, "Host Name:                 {}", win32::computer_name());
    let _ = writeln!(stdout, "OS Name:                   {}", edition);
    let _ = writeln!(stdout, "OS Version:                10.0.{} {}", build, display);
    let _ = writeln!(stdout, "System Type:               {}", arch);
    let _ = writeln!(stdout, "Processor(s):              {} ({} cores)", cpu, cores);
    if let Some((used, total, pct)) = win32::memory_info() {
        let _ = writeln!(stdout, "Total Physical Memory:     {} MB", total / (1024 * 1024));
        let _ = writeln!(stdout, "Available Physical Memory: {} MB ({}% used)", total.saturating_sub(used) / (1024 * 1024), pct);
    }
    let _ = writeln!(stdout, "User Name:                 {}", state.get_env("USERNAME").unwrap_or_default());
    let _ = writeln!(stdout, "Shell:                     TermiFast {}", env!("CARGO_PKG_VERSION"));
    0
}

pub fn cmd_verify(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let t = args_raw.trim();
    if t.is_empty() {
        let _ = writeln!(stdout, "VERIFY is off.");
    }
    0
}

pub fn cmd_sort(
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut reverse = false;
    let mut unique = false;
    let mut col = 0usize;
    let mut out_file: Option<String> = None;
    let mut input_files = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        let low = tokens[i].to_ascii_lowercase();
        if low == "/r" {
            reverse = true;
        } else if low == "/unique" {
            unique = true;
        } else if let Some(n) = low.strip_prefix("/+") {
            col = n.parse::<usize>().unwrap_or(1).saturating_sub(1);
        } else if low == "/o" {
            i += 1;
            if let Some(f) = tokens.get(i) {
                out_file = Some(f.clone());
            }
        } else {
            input_files.push(tokens[i].clone());
        }
        i += 1;
    }

    let content = if !input_files.is_empty() {
        let mut s = String::new();
        for f in input_files {
            match fs::read_to_string(state.resolve_path(&f)) {
                Ok(c) => s.push_str(&c),
                Err(e) => {
                    let _ = writeln!(stderr, "{}", e);
                    return 1;
                }
            }
        }
        s
    } else if let Some(d) = stdin_data {
        String::from_utf8_lossy(d).into_owned()
    } else {
        let mut s = String::new();
        let _ = io::stdin().read_to_string(&mut s);
        s
    };

    let mut lines: Vec<&str> = content.lines().collect();
    lines.sort_by(|a, b| {
        let ka = a.get(col..).unwrap_or("").to_ascii_lowercase();
        let kb = b.get(col..).unwrap_or("").to_ascii_lowercase();
        let ord = ka.cmp(&kb);
        if reverse { ord.reverse() } else { ord }
    });
    if unique {
        lines.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    }

    let joined = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };

    if let Some(of) = out_file {
        if let Err(e) = fs::write(state.resolve_path(&of), joined) {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    } else {
        let _ = write!(stdout, "{}", joined);
    }
    0
}

pub fn cmd_timeout(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut secs: Option<i64> = None;
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("/t") {
            i += 1;
            secs = tokens.get(i).and_then(|s| s.parse().ok());
        } else if tokens[i].eq_ignore_ascii_case("/nobreak") {
            // handled simply
        } else if secs.is_none() {
            secs = tokens[i].parse().ok();
        }
        i += 1;
    }
    match secs {
        Some(n) if n >= 0 => {
            if n > 0 {
                let _ = writeln!(stdout, "Waiting for {} seconds...", n);
                thread::sleep(Duration::from_secs(n as u64));
            }
            0
        }
        _ => {
            let _ = writeln!(stderr, "ERROR: Invalid syntax. Default option is not allowed more than '1' time(s).");
            1
        }
    }
}

pub fn cmd_start(
    args_raw: &str,
    state: &mut ShellState,
    _stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let tokens = tokenize_args(args_raw);
    let mut wait = false;
    let mut work_dir = state.cwd.clone();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].to_ascii_lowercase().as_str() {
            "/wait" | "/w" => wait = true,
            "/b" | "/min" | "/max" | "/i" => {}
            "/d" => {
                i += 1;
                if let Some(d) = tokens.get(i) {
                    work_dir = state.resolve_path(d);
                }
            }
            _ => {
                // Skip optional title argument if first non-flag token is quoted & there are more args
                rest.push(tokens[i].clone());
            }
        }
        i += 1;
    }
    if rest.is_empty() {
        // Spawn a new termifast window if possible
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).current_dir(&work_dir).spawn();
            return 0;
        }
        return 1;
    }
    let target = &rest[0];
    let cmd_args = &rest[1..];
    // For URLs or shell-associated files, delegate to cmd /c start
    let mut child = if target.contains("://") || !state.search_path_executable(target).is_some() {
        let mut c = Command::new("cmd");
        c.args(["/c", "start", ""]).arg(target).args(cmd_args).current_dir(&work_dir);
        c
    } else {
        let exe = state.search_path_executable(target).unwrap();
        let mut c = Command::new(exe);
        c.args(cmd_args).current_dir(&work_dir);
        c
    };

    match child.spawn() {
        Ok(mut c) => {
            if wait {
                c.wait().ok().and_then(|s| s.code()).unwrap_or(0)
            } else {
                0
            }
        }
        Err(e) => {
            let _ = writeln!(stderr, "Failed to start '{}': {}", target, e);
            1
        }
    }
}

pub fn cmd_assoc(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    if let Ok(out) = Command::new("cmd").args(["/c", "assoc", args_raw]).output() {
        let _ = stdout.write_all(&out.stdout);
        let _ = stderr.write_all(&out.stderr);
        out.status.code().unwrap_or(0)
    } else {
        1
    }
}

pub fn cmd_ftype(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    if let Ok(out) = Command::new("cmd").args(["/c", "ftype", args_raw]).output() {
        let _ = stdout.write_all(&out.stdout);
        let _ = stderr.write_all(&out.stderr);
        out.status.code().unwrap_or(0)
    } else {
        1
    }
}

pub fn cmd_whoami(
    _args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let user = state.get_env("USERNAME").unwrap_or_else(|| "user".into());
    let domain = state
        .get_env("USERDOMAIN")
        .unwrap_or_else(win32::computer_name);
    let _ = writeln!(stdout, "{}\\{}", domain.to_ascii_lowercase(), user.to_ascii_lowercase());
    0
}

pub fn cmd_hostname(
    _args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let _ = writeln!(stdout, "{}", win32::computer_name());
    0
}

pub fn cmd_help(
    args_raw: &str,
    _state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let topic = args_raw.trim().to_ascii_lowercase();
    if !topic.is_empty() {
        let msg = match topic.as_str() {
            "dir" => "DIR [path][pattern] [/A[:]attrs] [/B] [/L] [/O[:]order] [/S] [/W] [/-C]",
            "cd" | "chdir" => "CD [/D] [drive:][path]   — Change or display current directory.",
            "copy" => "COPY [/Y] source[+source2] [dest]   — Copy or concatenate files.",
            "move" => "MOVE [/Y] source destination   — Move or rename files.",
            "del" | "erase" => "DEL [/F] [/S] [/Q] names   — Delete one or more files.",
            "md" | "mkdir" => "MKDIR [drive:]path   — Create directories (including parents).",
            "rd" | "rmdir" => "RMDIR [/S] [/Q] [drive:]path   — Remove directory tree.",
            "set" => "SET [var=[value]] | SET /A expr | SET /P var=prompt",
            "if" => "IF [NOT] EXIST|DEFINED|ERRORLEVEL|str1==str2 cmd [ELSE cmd2]",
            "for" => "FOR [/D|/R|/L|/F] %var IN (set) DO command",
            "find" => "FIND [/V] [/C] [/N] [/I] \"string\" [file...]",
            "where" | "which" => "WHERE [/Q] pattern...   — Locate executables in PATH.",
            "doskey" => "DOSKEY name=macro | /MACROS | /HISTORY",
            _ => "Use HELP with no arguments for the full list of commands.",
        };
        let _ = writeln!(stdout, "{}", msg);
        return 0;
    }

    let entries: &[(&str, &str)] = &[
        ("ASSOC", "Display or modify file extension associations"),
        ("ATTRIB", "Display or change file attributes (+R/-R +H/-H +S/-S +A/-A)"),
        ("CALL", "Call one batch program or :label subroutine from another"),
        ("CD / CHDIR", "Display or change the current directory (/D for drive)"),
        ("CHCP", "Display or set the active console code page"),
        ("CHOICE", "Prompt user to choose from a list of single-key choices"),
        ("CLIP", "Redirect output from a command to the Windows clipboard"),
        ("CLS / CLEAR", "Clear the screen"),
        ("COLOR", "Set console colors safely (COLOR 0A, COLOR /?, COLOR to reset)"),
        ("COPY", "Copy or concatenate files"),
        ("DATE", "Display the current date"),
        ("DEL / ERASE", "Delete one or more files (/F /S /Q)"),
        ("DIR", "Display files and directories (/B /W /S /A /O /L /-C)"),
        ("DIRS", "Display the pushd/popd directory stack"),
        ("DOSKEY", "Define command aliases/macros or show history"),
        ("ECHO", "Display messages or toggle command echoing (ON/OFF)"),
        ("ENDLOCAL", "End localization of environment changes in a batch file"),
        ("EXIT", "Quit TermiFast or exit current batch subroutine (/B)"),
        ("FC", "Compare two files (/B binary, /C ignore case)"),
        ("FETCH/NEOFETCH", "Display system info and ASCII logo (instant, native)"),
        ("FIND", "Search for a text string in files or piped input (/I /N /C /V)"),
        ("FOR", "Run a command for each item (/D /R /L /F)"),
        ("FTYPE", "Display or modify file types used in associations"),
        ("GOTO", "Jump to a labeled line in a batch script (:eof to exit)"),
        ("HELP", "Show this help message or help for a specific command"),
        ("HOSTNAME", "Display the computer hostname"),
        ("IF", "Conditional execution (EXIST, DEFINED, ERRORLEVEL, ==, ELSE)"),
        ("MD / MKDIR", "Create directories including intermediate parents"),
        ("MEM", "Display total, used, and free physical memory"),
        ("MKLINK", "Create symbolic links (/D /J) and hard links (/H)"),
        ("MORE", "Display output one screen at a time (/C /S /Tn +n)"),
        ("MOVE", "Move or rename files and directories"),
        ("PATH", "Display or set the executable search path"),
        ("PAUSE", "Suspend execution and wait for a key press"),
        ("POPD", "Restore the directory saved by PUSHD"),
        ("PROMPT", "Change the command prompt ($P $G $T $D $N $V $+ etc.)"),
        ("PUSHD", "Save current directory and change to a new one"),
        ("RD / RMDIR", "Remove directories (/S recursive, /Q quiet)"),
        ("REM", "Record comments in batch scripts"),
        ("REN / RENAME", "Rename a file or directory"),
        ("SET", "Display, set, remove variables, /A math, /P input"),
        ("SETLOCAL", "Begin localization of environment changes"),
        ("SHIFT", "Shift batch parameter positions (%1..%9)"),
        ("SORT", "Sort input lines (/R /+n /UNIQUE /O)"),
        ("START", "Start a separate window or launch a program/URL"),
        ("SYSTEMINFO", "Display fast native OS, CPU, and memory summary"),
        ("TIME", "Display the current time"),
        ("TIMEOUT", "Pause execution for N seconds (/T N)"),
        ("TITLE", "Set the window title"),
        ("TREE", "Graphically display folder structure (/F files, /A ASCII)"),
        ("TYPE", "Display the contents of text files"),
        ("UPTIME", "Display system uptime since last boot"),
        ("VER", "Display TermiFast and Windows version"),
        ("VERIFY", "Display or toggle disk write verification"),
        ("VOL", "Display disk volume label and serial number"),
        ("WHERE / WHICH", "Locate files in PATH matching a pattern"),
        ("WHOAMI", "Display current domain and username"),
        ("XCOPY", "Fast recursive copy of files and directory trees (/S /E /Q)"),
    ];
    let _ = writeln!(stdout, "TermiFast — Fast Rust Alternative to Windows Command Prompt & PowerShell\n");
    for (cmd, desc) in entries {
        let _ = writeln!(stdout, "{:<16}{}", cmd, desc);
    }
    let _ = writeln!(
        stdout,
        "\nPowerShell & Unix aliases (native fast Rust):\n\
         ls/gci, pwd/gl, sl, cat/gc, sc/ac, cp/cpi, mv/mi, rm/ri, ni/touch, rni, gi,\n\
         test-path, resolve-path, split-path, join-path, select-string/sls/grep,\n\
         select-object/select, head, tail, uniq, wc/measure-object, tee, write-host,\n\
         get-date, get-random, get-psdrive, get-process/ps, stop-process/kill,\n\
         get-service, get-filehash, get-clipboard, get-command, get-variable, set-alias,\n\
         get-history, start-sleep/sleep, measure-command, curl/iwr/wget, ./script.ps1\n\
         (Any other Verb-Noun cmdlet automatically delegates to pwsh/powershell.)"
    );
    0
}
