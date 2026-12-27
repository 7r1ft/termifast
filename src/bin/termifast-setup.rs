//! Terminal-styled installer & uninstaller for TermiFast (`termifast-setup.exe`).
//! Installs to `%LOCALAPPDATA%\TermiFast\`, creates `cache\` and `bin\`,
//! and optionally registers `%LOCALAPPDATA%\TermiFast` in the User `PATH`.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
extern "system" {
    fn GetStdHandle(nStdHandle: u32) -> isize;
    fn GetConsoleMode(hConsoleHandle: isize, lpMode: *mut u32) -> i32;
    fn SetConsoleMode(hConsoleHandle: isize, dwMode: u32) -> i32;
    fn SetConsoleTitleW(lpConsoleTitle: *const u16) -> i32;
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn enable_vt() -> bool {
    #[cfg(windows)]
    unsafe {
        let h = GetStdHandle(0xFFFF_FFF5);
        if h == 0 || h == -1 {
            return false;
        }
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) != 0 {
            return SetConsoleMode(h, mode | 0x0004 | 0x0001) != 0;
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn set_title(title: &str) {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::ffi::OsStrExt;
        let w: Vec<u16> = std::ffi::OsStr::new(title)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        SetConsoleTitleW(w.as_ptr());
    }
    #[cfg(not(windows))]
    let _ = title;
}

fn app_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(|l| PathBuf::from(l).join("TermiFast"))
        .or_else(|| {
            env::var_os("USERPROFILE")
                .map(|u| PathBuf::from(u).join("AppData").join("Local").join("TermiFast"))
        })
        .unwrap_or_else(|| PathBuf::from(r"C:\TermiFast"))
}

fn find_source_exe() -> Option<PathBuf> {
    if let Ok(cur) = env::current_exe() {
        if let Some(dir) = cur.parent() {
            let p1 = dir.join("termifast.exe");
            if p1.is_file() {
                return Some(p1);
            }
            let p2 = dir.join("target").join("release").join("termifast.exe");
            if p2.is_file() {
                return Some(p2);
            }
        }
    }
    let cwd_p = Path::new("termifast.exe");
    if cwd_p.is_file() {
        return Some(cwd_p.to_path_buf());
    }
    let rel_p = Path::new(r"target\release\termifast.exe");
    if rel_p.is_file() {
        return Some(rel_p.to_path_buf());
    }
    None
}

fn print_banner(ansi: bool) {
    let (c, d, g, r) = if ansi {
        ("\x1b[1;36m", "\x1b[90m", "\x1b[1;37m", "\x1b[0m")
    } else {
        ("", "", "", "")
    };
    println!();
    println!("{d}  +--------------------------------------------------------+{r}");
    println!("{d}  |{r}  {c} _____                   _ _____          _   {r}        {d}|{r}");
    println!("{d}  |{r}  {c}|_   _|__ _ __ _ __ ___ (_)  ___|_ _ ___| |_ {r}        {d}|{r}");
    println!("{d}  |{r}  {c}  | |/ _ \\ '__| '_ ` _ \\| | |_ / _` / __| __|{r}        {d}|{r}");
    println!("{d}  |{r}  {c}  | |  __/ |  | | | | | | |  _| (_| \\__ \\ |_ {r}        {d}|{r}");
    println!("{d}  |{r}  {c}  |_|\\___|_|  |_| |_| |_|_|_|  \\__,_|___/\\__|{r}        {d}|{r}");
    println!("{d}  |{r}                                                        {d}|{r}");
    println!("{d}  |{r}  {g}Setup Wizard v{VERSION}{r}   {d}·  Windows 7+  ·  MIT License{r}      {d}|{r}");
    println!("{d}  +--------------------------------------------------------+{r}");
    println!();
}

fn progress(label: &str, pct: usize, ansi: bool) {
    let total = 24;
    let filled = (pct * total) / 100;
    let bar: String = (0..total)
        .map(|i| if i < filled { '#' } else { '-' })
        .collect();
    if ansi {
        print!("\r  \x1b[36m[{}]\x1b[0m {:>3}%  {}", bar, pct, label);
    } else {
        print!("\r  [{}] {:>3}%  {}", bar, pct, label);
    }
    let _ = io::stdout().flush();
}

fn add_to_user_path(target_dir: &Path) -> bool {
    let dir_str = target_dir.to_string_lossy().into_owned();
    let script = format!(
        "$p = [Environment]::GetEnvironmentVariable('Path', 'User'); \
         if ([string]::IsNullOrEmpty($p)) {{ $new = '{0}' }} \
         elseif (($p -split ';') -notcontains '{0}') {{ $new = $p.TrimEnd(';') + ';{0}' }} \
         else {{ $new = $p }}; \
         [Environment]::SetEnvironmentVariable('Path', $new, 'User')",
        dir_str.replace('\'', "''")
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn remove_from_user_path(target_dir: &Path) -> bool {
    let dir_str = target_dir.to_string_lossy().into_owned();
    let script = format!(
        "$p = [Environment]::GetEnvironmentVariable('Path', 'User'); \
         if (-not [string]::IsNullOrEmpty($p)) {{ \
           $items = ($p -split ';') | Where-Object {{ $_ -and ($_.TrimEnd('\\') -ine '{0}') }}; \
           [Environment]::SetEnvironmentVariable('Path', ($items -join ';'), 'User') \
         }}",
        dir_str.trim_end_matches('\\').replace('\'', "''")
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|a| {
        PathBuf::from(a)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("TermiFast.lnk")
    })
}

fn create_start_menu_shortcut(target_exe: &Path) -> bool {
    let Some(lnk) = start_menu_shortcut_path() else {
        return false;
    };
    let work_dir = target_exe
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{0}'); \
         $s.TargetPath = '{1}'; \
         $s.WorkingDirectory = '{2}'; \
         $s.IconLocation = '{1},0'; \
         $s.Description = 'TermiFast Command Prompt'; \
         $s.Save()",
        lnk.to_string_lossy().replace('\'', "''"),
        target_exe.to_string_lossy().replace('\'', "''"),
        work_dir.replace('\'', "''"),
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn register_context_menu(target_exe: &Path) -> bool {
    let exe = target_exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        r#"
$exe = '{0}'
# Folder right-click: Open with TermiFast
New-Item -Path 'HKCU:\Software\Classes\Directory\shell\TermiFast' -Force | Out-Null
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\shell\TermiFast' -Name '(Default)' -Value 'Open with TermiFast'
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\shell\TermiFast' -Name 'Icon' -Value "$exe,0"
New-Item -Path 'HKCU:\Software\Classes\Directory\shell\TermiFast\command' -Force | Out-Null
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\shell\TermiFast\command' -Name '(Default)' -Value "`"$exe`" /k `"cd /d `"`"%V`"`"`""

# Folder background right-click: Open with TermiFast
New-Item -Path 'HKCU:\Software\Classes\Directory\Background\shell\TermiFast' -Force | Out-Null
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\Background\shell\TermiFast' -Name '(Default)' -Value 'Open with TermiFast'
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\Background\shell\TermiFast' -Name 'Icon' -Value "$exe,0"
New-Item -Path 'HKCU:\Software\Classes\Directory\Background\shell\TermiFast\command' -Force | Out-Null
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\Background\shell\TermiFast\command' -Name '(Default)' -Value "`"$exe`" /k `"cd /d `"`"%V`"`"`""

# .bat and .cmd right-click: Run with TermiFast
foreach ($cls in @('batfile','cmdfile')) {{
  New-Item -Path "HKCU:\Software\Classes\$cls\shell\TermiFast" -Force | Out-Null
  Set-ItemProperty -Path "HKCU:\Software\Classes\$cls\shell\TermiFast" -Name '(Default)' -Value 'Open with TermiFast'
  Set-ItemProperty -Path "HKCU:\Software\Classes\$cls\shell\TermiFast" -Name 'Icon' -Value "$exe,0"
  New-Item -Path "HKCU:\Software\Classes\$cls\shell\TermiFast\command" -Force | Out-Null
  Set-ItemProperty -Path "HKCU:\Software\Classes\$cls\shell\TermiFast\command" -Name '(Default)' -Value "`"$exe`" /k `"`"%1`"`""
}}

# Register in Windows "Open with..." dialog for scripts
New-Item -Path 'HKCU:\Software\Classes\Applications\termifast.exe\shell\open\command' -Force | Out-Null
Set-ItemProperty -Path 'HKCU:\Software\Classes\Applications\termifast.exe\shell\open\command' -Name '(Default)' -Value "`"$exe`" /k `"`"%1`"`""
Set-ItemProperty -Path 'HKCU:\Software\Classes\Applications\termifast.exe' -Name 'FriendlyAppName' -Value 'TermiFast Command Prompt'
"#,
        exe
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn unregister_context_menu() {
    let script = r#"
foreach ($p in @(
  'HKCU:\Software\Classes\Directory\shell\TermiFast',
  'HKCU:\Software\Classes\Directory\Background\shell\TermiFast',
  'HKCU:\Software\Classes\batfile\shell\TermiFast',
  'HKCU:\Software\Classes\cmdfile\shell\TermiFast',
  'HKCU:\Software\Classes\Applications\termifast.exe'
)) {
  if (Test-Path $p) { Remove-Item -Path $p -Recurse -Force -ErrorAction SilentlyContinue }
}
"#;
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .status();
}

fn check_for_updates() -> i32 {
    println!("  Current version: v{}", VERSION);
    println!("  Checking https://github.com/7r1ft/termifast/releases ...\n");
    let out = Command::new("curl.exe")
        .args([
            "-fsSL",
            "-m",
            "8",
            "-H",
            "User-Agent: TermiFast-Setup",
            "https://api.github.com/repos/7r1ft/termifast/releases/latest",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let body = String::from_utf8_lossy(&o.stdout);
            let latest_tag = body
                .split("\"tag_name\"")
                .nth(1)
                .and_then(|s| s.split('"').nth(1))
                .unwrap_or("")
                .trim();
            if latest_tag.is_empty() {
                println!("  [WARN] Could not parse latest release version.\n");
                return 1;
            }
            if latest_tag.trim_start_matches('v') == VERSION {
                println!("  [OK] You are up to date ({})!\n", latest_tag);
            } else {
                println!(
                    "  [UPDATE] New version available: {} (installed: v{})",
                    latest_tag, VERSION
                );
                println!(
                    "  Download: https://github.com/7r1ft/termifast/releases/tag/{}\n",
                    latest_tag
                );
            }
            0
        }
        Ok(_) => {
            println!("  [ERROR] Failed to reach GitHub Releases API.\n");
            1
        }
        Err(e) => {
            println!("  [ERROR] Could not run curl.exe: {}\n", e);
            1
        }
    }
}

fn do_install(ansi: bool) -> i32 {
    let target_dir = app_dir();
    let cache_dir = target_dir.join("cache");
    let bin_dir = target_dir.join("bin");
    let dst_exe = target_dir.join("termifast.exe");

    let src_exe = match find_source_exe() {
        Some(p) => p,
        None => {
            println!("  [ERROR] termifast.exe not found next to termifast-setup.exe.");
            println!("          Download both files from GitHub Releases into the same folder.");
            return 1;
        }
    };

    println!("  Install directory: {}\n", target_dir.to_string_lossy());

    progress("Creating directories...", 20, ansi);
    if fs::create_dir_all(&cache_dir).is_err() || fs::create_dir_all(&bin_dir).is_err() {
        println!("\n  [ERROR] Failed to create TermiFast directories.");
        return 1;
    }
    thread::sleep(Duration::from_millis(80));

    progress("Copying termifast.exe...", 55, ansi);
    if let Err(e) = fs::copy(&src_exe, &dst_exe) {
        println!("\n  [ERROR] Failed to copy termifast.exe: {}", e);
        return 1;
    }
    thread::sleep(Duration::from_millis(80));

    progress("Adding to User PATH... ", 75, ansi);
    let path_ok = add_to_user_path(&target_dir);

    progress("Creating Start Menu... ", 82, ansi);
    let lnk_ok = create_start_menu_shortcut(&dst_exe);

    progress("Explorer context menu..", 94, ansi);
    let ctx_ok = register_context_menu(&dst_exe);

    progress("Complete!              ", 100, ansi);
    println!("\n");
    if path_ok {
        println!("  [OK] Installed TermiFast to {}", dst_exe.to_string_lossy());
        println!("  [OK] Created cache dir: {}", cache_dir.to_string_lossy());
        println!("  [OK] Created custom bin: {}", bin_dir.to_string_lossy());
        println!("  [OK] Added to User PATH (restart terminal to run `termifast` anywhere).");
    } else {
        println!("  [OK] Installed binary, but could not update User PATH automatically.");
    }
    if lnk_ok {
        println!("  [OK] Added Start Menu shortcut: TermiFast");
    }
    if ctx_ok {
        println!("  [OK] Added Explorer 'Open with TermiFast' for folders and .bat/.cmd files");
    }
    println!();
    0
}

fn do_uninstall(ansi: bool) -> i32 {
    let target_dir = app_dir();
    println!("  Removing from: {}\n", target_dir.to_string_lossy());

    progress("Removing from User PATH...", 35, ansi);
    let _ = remove_from_user_path(&target_dir);
    thread::sleep(Duration::from_millis(60));

    progress("Removing context menu...  ", 55, ansi);
    unregister_context_menu();

    progress("Deleting termifast.exe... ", 75, ansi);
    let _ = fs::remove_file(target_dir.join("termifast.exe"));
    let _ = fs::remove_dir_all(target_dir.join("cache"));
    if let Some(lnk) = start_menu_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    thread::sleep(Duration::from_millis(60));

    progress("Uninstalled!              ", 100, ansi);
    println!("\n");
    println!("  [OK] TermiFast removed. (Custom tools in bin\\ were kept if present.)\n");
    0
}

fn read_choice(prompt: &str) -> String {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    s.trim().to_string()
}

fn main() {
    set_title("TermiFast Setup");
    let ansi = enable_vt();
    let args: Vec<String> = env::args().collect();

    if args.iter().any(|a| a.eq_ignore_ascii_case("--install")) {
        print_banner(ansi);
        std::process::exit(do_install(ansi));
    }
    if args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
        print_banner(ansi);
        std::process::exit(do_uninstall(ansi));
    }

    if ansi {
        print!("\x1b[2J\x1b[H");
    }
    print_banner(ansi);
    println!("  Target:  {}\n", app_dir().to_string_lossy());
    println!("    [1]  Install / Update TermiFast");
    println!("    [2]  Uninstall TermiFast");
    println!("    [3]  Check For Updates");
    println!("    [4]  Exit\n");

    let choice = read_choice("  Select option [1-4]: ");
    println!();
    let code = match choice.as_str() {
        "1" => do_install(ansi),
        "2" => do_uninstall(ansi),
        "3" => check_for_updates(),
        _ => 0,
    };
    let _ = read_choice("  Press Enter to close...");
    std::process::exit(code);
}
