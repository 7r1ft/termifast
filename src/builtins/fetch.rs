use std::io::Write;

use crate::state::{drive_letter_of, ShellState};
use crate::win32;

/// Colored Windows 7 4-pane wavy flag (Red, Green, Blue, Yellow via 24-bit RGB).
fn render_win7_logo(no_color: bool) -> Vec<String> {
    let r = if no_color { "" } else { "\x1b[38;2;242;80;34m" };   // Red
    let g = if no_color { "" } else { "\x1b[38;2;127;186;0m" };   // Green
    let b = if no_color { "" } else { "\x1b[38;2;0;164;239m" };   // Blue
    let y = if no_color { "" } else { "\x1b[38;2;255;185;0m" };   // Yellow
    let rst = if no_color { "" } else { "\x1b[0m" };
    vec![
        format!("        {r},.=:!!t3Z3z.,{rst}                "),
        format!("       {r}:tt:::tt333EE3{rst}                "),
        format!("       {r}Et:::ztt33EEEL{rst} {g}@Ee.,      ..,{rst} "),
        format!("      {r};tt:::tt333EE7{rst} {g};EEEEEEttttt33#{rst} "),
        format!("     {r}:Et:::zt333EEQ.{rst} {g}$EEEEEttttt33QL{rst} "),
        format!("     {r}it::::tt333EEF{rst} {g}@EEEEEEttttt33F{rst}  "),
        format!("    {r};3=*^```\"*4EEV{rst} {g}:EEEEEEttttt33@.{rst}  "),
        format!("    {b},.=::::!t=.,{rst} ` {g}@EEEEEEttttt33QF{rst}  "),
        format!("   {b};::::::::zt33){rst}   {g}\"4EEEtttji3P*{rst}    "),
        format!("  {b}:t::::::::tt33.{rst}{y}:Z3z..  `` ,..g.{rst}    "),
        format!("  {b}i::::::::zt33F{rst} {y}AEEEtttt::::ztF{rst}     "),
        format!(" {b};:::::::::t33V{rst} {y};EEEttttt::::t3{rst}      "),
        format!(" {b}E::::::::zt33L{rst} {y}@EEEtttt::::z3F{rst}      "),
        format!("{b}{{3=*^```\"*4E3){rst} {y};EEEtttt:::::tZ`{rst}      "),
        format!("             ` {y}:EEEEtttt::::z7{rst}       "),
        format!("                 {y}\"VEzjt:;;z>*`{rst}       "),
    ]
}

/// Clean, symmetric Windows 8 / 8.1 angled Metro 4-pane logo (36 columns wide).
fn render_win8_logo(no_color: bool) -> Vec<String> {
    let c = if no_color { "" } else { "\x1b[38;2;0;173;239m" };
    let rst = if no_color { "" } else { "\x1b[0m" };
    vec![
        format!("                                     "),
        format!("                             {c}.-####.{rst} "),
        format!("                     {c}.-####  ######.{rst} "),
        format!("             {c}.-####  ######  ######.{rst} "),
        format!("     {c}.-####  ######  ######  ######.{rst} "),
        format!("     {c}######  ######  ######  ######.{rst} "),
        format!("     {c}######  ######  ######  ######.{rst} "),
        format!("     {c}######  ######  ######  ######.{rst} "),
        format!("                                     "),
        format!("     {c}######  ######  ######  ######.{rst} "),
        format!("     {c}######  ######  ######  ######.{rst} "),
        format!("     {c}######  ######  ######  ######.{rst} "),
        format!("     {c}`-####  ######  ######  ######'{rst} "),
        format!("             {c}`-####  ######  ######'{rst} "),
        format!("                     {c}`-####  ######'{rst} "),
        format!("                             {c}`-####'{rst} "),
    ]
}

/// Clean, symmetric Windows 10 tilted sharp 4-pane perspective logo (36 columns wide).
fn render_win10_logo(no_color: bool) -> Vec<String> {
    let c = if no_color { "" } else { "\x1b[38;2;0;164;239m" };
    let rst = if no_color { "" } else { "\x1b[0m" };
    vec![
        format!("                                     "),
        format!("                          {c}.:=#%@@@@@{rst} "),
        format!("                    {c}.:=#%@@@@@@@@@@@{rst} "),
        format!("              {c}.:=#%@@@  @@@@@@@@@@@@{rst} "),
        format!("        {c}.:=#%@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("     {c}@@@@@@@@@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("     {c}@@@@@@@@@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("     {c}@@@@@@@@@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("                                     "),
        format!("     {c}@@@@@@@@@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("     {c}@@@@@@@@@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("     {c}@@@@@@@@@@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("        {c}`:-+#%@@@@@@@@  @@@@@@@@@@@@{rst} "),
        format!("              {c}`:-+#%@@  @@@@@@@@@@@@{rst} "),
        format!("                    {c}`:-+#%@@@@@@@@@@{rst} "),
        format!("                          {c}`:-+#%@@@@{rst} "),
    ]
}

/// Clean Windows 11 flat 2x2 rounded-blue grid logo (36 columns wide).
fn render_win11_logo(no_color: bool) -> Vec<String> {
    let t = if no_color { "" } else { "\x1b[38;2;56;168;255m" };
    let b = if no_color { "" } else { "\x1b[38;2;0;120;212m" };
    let rst = if no_color { "" } else { "\x1b[0m" };
    vec![
        format!("                                     "),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("                                     "),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
    ]
}

fn pick_logo(args_raw: &str, build_num: u32, no_color: bool) -> Vec<String> {
    let low = args_raw.to_ascii_lowercase();
    if low.contains("--win7") {
        return render_win7_logo(no_color);
    }
    if low.contains("--win8") {
        return render_win8_logo(no_color);
    }
    if low.contains("--win10") {
        return render_win10_logo(no_color);
    }
    if low.contains("--win11") {
        return render_win11_logo(no_color);
    }
    if build_num >= 22000 {
        render_win11_logo(no_color)
    } else if build_num >= 9601 {
        render_win10_logo(no_color)
    } else if build_num >= 9200 {
        render_win8_logo(no_color)
    } else {
        render_win7_logo(no_color)
    }
}

fn fmt_gib(bytes: u64) -> String {
    format!("{:.2} GiB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

fn fmt_uptime(mut secs: u64) -> String {
    let days = secs / 86_400;
    secs %= 86_400;
    let hours = secs / 3600;
    secs %= 3600;
    let mins = secs / 60;
    secs %= 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{} day{}", days, if days == 1 { "" } else { "s" }));
    }
    if hours > 0 {
        parts.push(format!("{} hour{}", hours, if hours == 1 { "" } else { "s" }));
    }
    if mins > 0 {
        parts.push(format!("{} min{}", mins, if mins == 1 { "" } else { "s" }));
    }
    if parts.is_empty() {
        parts.push(format!("{} sec{}", secs, if secs == 1 { "" } else { "s" }));
    }
    parts.join(", ")
}

pub fn cmd_fetch(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    let low = args_raw.to_ascii_lowercase();
    let force_color = low.contains("--color");
    let no_color = low.contains("--no-color") || (!state.color_enabled && !force_color);
    let c_key = if no_color { "" } else { "\x1b[38;2;56;189;248m" };
    let c_title = if no_color { "" } else { "\x1b[1;38;2;74;222;128m" };
    let c_dim = if no_color { "" } else { "\x1b[90m" };
    let c_rst = if no_color { "" } else { "\x1b[0m" };

    let user = state.get_env("USERNAME").unwrap_or_else(|| "user".into());
    let host = win32::computer_name();
    let (edition, display_ver, build) = win32::os_info();
    let build_num: u32 = build
        .split('.')
        .nth(2)
        .or_else(|| build.split('.').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let (cpu_name, cores, arch) = win32::cpu_info();
    let up = fmt_uptime(win32::uptime_secs());
    let (cols, rows) = win32::console_size();
    let cp = win32::get_output_cp();

    let os_line = if display_ver.is_empty() {
        format!("{} {}", edition, arch)
    } else {
        format!("{} {} {}", edition, display_ver, arch)
    };

    let mem_line = match win32::memory_info() {
        Some((used, total, pct)) => format!("{} / {} ({}%)", fmt_gib(used), fmt_gib(total), pct),
        None => "Unknown".to_string(),
    };

    let drive = drive_letter_of(&state.cwd).unwrap_or('C');
    let disk_line = match win32::get_disk_free_space(&format!("{}:\\", drive)) {
        Some((free, total)) => {
            let used = total.saturating_sub(free);
            let pct = if total > 0 { (used * 100) / total } else { 0 };
            format!("{} / {} ({}%)", fmt_gib(used), fmt_gib(total), pct)
        }
        None => "Unknown".to_string(),
    };

    let term_name = state
        .get_env("WT_SESSION")
        .map(|_| "Windows Terminal".to_string())
        .or_else(|| state.get_env("TERM_PROGRAM"))
        .unwrap_or_else(|| "Windows Console".to_string());

    let title_len = user.len() + 1 + host.len();
    let sep = "-".repeat(title_len);
    let logo_lines = pick_logo(args_raw, build_num, no_color);

    let mut info: Vec<String> = vec![
        format!("{}{}@{}{}", c_title, user, host, c_rst),
        format!("{}{}{}", c_dim, sep, c_rst),
        format!("{}OS:{} {}", c_key, c_rst, os_line),
        format!("{}Build:{} {}", c_key, c_rst, build),
        format!("{}Host:{} {}", c_key, c_rst, host),
        format!("{}Uptime:{} {}", c_key, c_rst, up),
        format!("{}Shell:{} TermiFast {}", c_key, c_rst, env!("CARGO_PKG_VERSION")),
        format!("{}Terminal:{} {}", c_key, c_rst, term_name),
        format!("{}Console:{} {}x{} (CP {})", c_key, c_rst, cols, rows, cp),
        format!("{}CPU:{} {} ({} cores)", c_key, c_rst, cpu_name, cores),
        format!("{}Memory:{} {}", c_key, c_rst, mem_line),
        format!("{}Disk ({}:):{} {}", c_key, drive, c_rst, disk_line),
        String::new(),
    ];

    if !no_color {
        info.push(
            "\x1b[40m   \x1b[41m   \x1b[42m   \x1b[43m   \x1b[44m   \x1b[45m   \x1b[46m   \x1b[47m   \x1b[0m"
                .to_string(),
        );
        info.push(
            "\x1b[100m   \x1b[101m   \x1b[102m   \x1b[103m   \x1b[104m   \x1b[105m   \x1b[106m   \x1b[107m   \x1b[0m"
                .to_string(),
        );
    }

    let _ = writeln!(stdout);
    let max_lines = logo_lines.len().max(info.len());
    for i in 0..max_lines {
        let logo = logo_lines
            .get(i)
            .map(|s| s.as_str())
            .unwrap_or("                                     ");
        let rhs = info.get(i).map(|s| s.as_str()).unwrap_or("");
        let _ = writeln!(stdout, "{}  {}", logo, rhs);
    }
    let _ = writeln!(stdout);
    0
}
