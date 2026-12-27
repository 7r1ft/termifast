use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    let ico = Path::new("assets/termifast.ico");
    println!("cargo:rerun-if-changed=assets/termifast.ico");
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }

    let out_dir = env::var("OUT_DIR").unwrap();
    let rc_path = Path::new(&out_dir).join("termifast.rc");
    let res_path = Path::new(&out_dir).join("termifast.res");

    let icon_line = if ico.exists() {
        let abs_ico = fs::canonicalize(ico)
            .unwrap_or_else(|_| ico.to_path_buf())
            .to_string_lossy()
            .replace("\\\\?\\", "")
            .replace('\\', "\\\\");
        format!("1 ICON \"{}\"\n", abs_ico)
    } else {
        String::new()
    };

    // Embed VERSIONINFO so Windows Task Manager displays "TermiFast Command Prompt"
    let rc_content = format!(
        "{icon_line}
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK \"StringFileInfo\"
    BEGIN
        BLOCK \"040904B0\"
        BEGIN
            VALUE \"CompanyName\", \"TermiFast\"
            VALUE \"FileDescription\", \"TermiFast Command Prompt\"
            VALUE \"FileVersion\", \"0.1.0\"
            VALUE \"InternalName\", \"termifast\"
            VALUE \"OriginalFilename\", \"termifast.exe\"
            VALUE \"ProductName\", \"TermiFast\"
            VALUE \"ProductVersion\", \"0.1.0\"
        END
    END
    BLOCK \"VarFileInfo\"
    BEGIN
        VALUE \"Translation\", 0x0409, 1200
    END
END
"
    );

    if fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    if let Some(rc) = find_rc_exe() {
        let status = Command::new(rc)
            .args([
                "/nologo",
                "/fo",
                &res_path.to_string_lossy(),
                &rc_path.to_string_lossy(),
            ])
            .status();
        if let Ok(s) = status {
            if s.success() && res_path.exists() {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
        }
    }
}

fn find_rc_exe() -> Option<std::path::PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(std::path::PathBuf::from("rc.exe"));
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(rd) = fs::read_dir(kits) {
        let mut versions: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        versions.sort();
        versions.reverse();
        for v in versions {
            let candidate = v.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
