mod builtins;
mod config;
mod executor;
mod line_editor;
mod parser;
mod state;
mod win32;

use std::env;
use std::path::Path;

use state::ShellState;

fn main() {
    win32::install_ctrl_c_handler();

    let raw_args: Vec<String> = env::args().collect();
    let is_one_shot = raw_args
        .iter()
        .skip(1)
        .any(|a| a.eq_ignore_ascii_case("/c"));
    let cmd_cmdline = raw_args.join(" ");
    let mut state = ShellState::new(cmd_cmdline, !is_one_shot);

    let mut i = 1;
    let mut exec_and_exit = false;
    let mut exec_and_keep = false;
    let mut cmd_string: Option<String> = None;

    while i < raw_args.len() {
        let arg = &raw_args[i];
        let low = arg.to_ascii_lowercase();
        if low == "/c" {
            exec_and_exit = true;
            cmd_string = Some(raw_args[i + 1..].join(" "));
            break;
        } else if low == "/k" {
            exec_and_keep = true;
            cmd_string = Some(raw_args[i + 1..].join(" "));
            break;
        } else if low == "/q" {
            state.echo_on = false;
        } else if low == "/v:on" {
            state.delayed_expansion = true;
        } else if low == "/v:off" {
            state.delayed_expansion = false;
        } else if low == "/e:on" {
            state.extensions = true;
        } else if low == "/e:off" {
            state.extensions = false;
        } else if low == "/s" || low == "/d" || low == "/a" || low == "/u" {
        } else if low == "/?" || low == "--help" || low == "-h" {
            println!("TermiFast [Version {}] — Fast Rust replacement for cmd.exe", env!("CARGO_PKG_VERSION"));
            println!("\nUsage: termifast [/C command] [/K command] [/Q] [/V:ON|OFF] [/E:ON|OFF] [script.bat ...]");
            return;
        } else {
            let p = Path::new(arg);
            if p.is_file() {
                let code = executor::execute_script_file(p, &raw_args[i + 1..], &mut state);
                std::process::exit(code);
            }
            cmd_string = Some(raw_args[i..].join(" "));
            exec_and_exit = true;
            break;
        }
        i += 1;
    }

    if let Some(cmd) = cmd_string {
        let trimmed = cmd.trim();
        let unquoted = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
            &trimmed[1..trimmed.len() - 1]
        } else {
            trimmed
        };
        let code = executor::execute_line(unquoted, &mut state, false);
        if exec_and_exit && !exec_and_keep {
            std::process::exit(if state.should_exit {
                state.exit_code
            } else {
                code
            });
        }
        if state.should_exit {
            std::process::exit(state.exit_code);
        }
    }

    if state.is_tty {
        if !exec_and_keep {
            if let Some(home) = state.get_env("USERPROFILE").or_else(|| state.get_env("HOME")) {
                let _ = state.set_cwd(Path::new(&home));
            }
        }
        win32::set_console_title(&state.config.title);
        if !state.console_ansi.is_empty() && state.color_enabled {
            print!("{}", state.console_ansi);
        }
        if state.config.startup_banner {
            let ver = state.get_windows_ver();
            let os_label = if cfg!(windows) { "Windows" } else { "Linux" };
            println!(
                "TermiFast [Version {}]  ({} {})",
                env!("CARGO_PKG_VERSION"),
                os_label,
                ver
            );
            println!("Fast native Rust Command Prompt. Type HELP for commands, EXIT to quit.\n");
        }
    }

    loop {
        if state.should_exit {
            break;
        }
        let raw_prompt = state.format_prompt();
        let display_prompt = if state.color_enabled {
            if state.console_ansi.is_empty() {
                format!("\x1b[1;36m{}\x1b[0m", raw_prompt)
            } else {
                format!("{}{}", state.console_ansi, raw_prompt)
            }
        } else {
            raw_prompt
        };
        let line = match line_editor::read_line(&display_prompt, &state) {
            Some(l) => l,
            None => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        state.record_history(&line);
        let code = executor::execute_line(&line, &mut state, false);
        state.errorlevel = code;
    }

    std::process::exit(state.exit_code);
}
