use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::parser::tokenize_args;
use crate::state::ShellState;

fn ensure_ffmpeg(state: &mut ShellState, stderr: &mut dyn Write) -> bool {
    if state.search_path_executable("ffmpeg").is_some() {
        return true;
    }
    let _ = writeln!(stderr, "ffmpeg is not installed or not in PATH.");
    if cfg!(windows) {
        let _ = writeln!(stderr, "Install it with:  winget install Gyan.FFmpeg");
    } else {
        let _ = writeln!(stderr, "Install it with:  sudo apt install ffmpeg");
    }
    false
}

fn ext_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn run_ffmpeg(args: &[String], stderr: &mut dyn Write) -> i32 {
    let status = Command::new("ffmpeg")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    match status {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            let _ = writeln!(stderr, "ffmpeg failed: {}", e);
            1
        }
    }
}

fn is_video_ext(e: &str) -> bool {
    matches!(e, "mp4" | "mkv" | "webm" | "mov" | "avi" | "flv" | "wmv" | "m4v" | "ogv")
}

fn is_audio_ext(e: &str) -> bool {
    matches!(e, "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" | "wma" | "aiff")
}

fn is_image_ext(e: &str) -> bool {
    matches!(e, "png" | "jpg" | "jpeg" | "webp" | "bmp" | "ico" | "tiff" | "tif" | "avif" | "gif")
}

pub fn cmd_gif2vid(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: gif2vid <input.gif> <output.mp4|webm|mkv> [fps]");
        return 1;
    }
    if !ensure_ffmpeg(state, stderr) {
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    let dst = state.resolve_path(&toks[1]);
    if !src.is_file() {
        let _ = writeln!(stderr, "Input file not found: {}", toks[0]);
        return 1;
    }
    let out_ext = ext_lower(&dst);
    let mut ff = vec![
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
    ];
    if let Some(fps) = toks.get(2) {
        ff.push("-r".to_string());
        ff.push(fps.clone());
    }
    if out_ext == "webm" {
        ff.extend([
            "-c:v".to_string(),
            "libvpx-vp9".to_string(),
            "-b:v".to_string(),
            "0".to_string(),
            "-crf".to_string(),
            "32".to_string(),
            "-pix_fmt".to_string(),
            "yuva420p".to_string(),
        ]);
    } else {
        ff.extend([
            "-movflags".to_string(),
            "faststart".to_string(),
            "-pix_fmt".to_string(),
            "yuv420p".to_string(),
            "-vf".to_string(),
            "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string(),
        ]);
    }
    ff.push(dst.to_string_lossy().into_owned());
    let code = run_ffmpeg(&ff, stderr);
    if code == 0 {
        let _ = writeln!(stdout, "Converted {} -> {}", toks[0], toks[1]);
    }
    code
}

pub fn cmd_vid2gif(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: vid2gif <input.mp4> <output.gif> [fps=15] [width=480]");
        return 1;
    }
    if !ensure_ffmpeg(state, stderr) {
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    let dst = state.resolve_path(&toks[1]);
    if !src.is_file() {
        let _ = writeln!(stderr, "Input file not found: {}", toks[0]);
        return 1;
    }
    let fps: u32 = toks.get(2).and_then(|s| s.parse().ok()).unwrap_or(15).clamp(1, 60);
    let width: u32 = toks.get(3).and_then(|s| s.parse().ok()).unwrap_or(480).clamp(32, 4096);
    let vf = format!(
        "fps={},scale={}:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse",
        fps, width
    );
    let ff = vec![
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
        "-vf".to_string(),
        vf,
        "-loop".to_string(),
        "0".to_string(),
        dst.to_string_lossy().into_owned(),
    ];
    let code = run_ffmpeg(&ff, stderr);
    if code == 0 {
        let _ = writeln!(stdout, "Converted {} -> {} ({}fps, {}px wide)", toks[0], toks[1], fps, width);
    }
    code
}

pub fn cmd_extract_audio(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(stderr, "Usage: extract-audio <video> <output.mp3|wav|flac|ogg|m4a>");
        return 1;
    }
    if !ensure_ffmpeg(state, stderr) {
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    let dst = state.resolve_path(&toks[1]);
    if !src.is_file() {
        let _ = writeln!(stderr, "Input file not found: {}", toks[0]);
        return 1;
    }
    let ff = vec![
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
        "-vn".to_string(),
        dst.to_string_lossy().into_owned(),
    ];
    let code = run_ffmpeg(&ff, stderr);
    if code == 0 {
        let _ = writeln!(stdout, "Extracted audio {} -> {}", toks[0], toks[1]);
    }
    code
}

pub fn cmd_resize_img(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 3 {
        let _ = writeln!(stderr, "Usage: resize-img <input> <output> <WxH>");
        return 1;
    }
    if !ensure_ffmpeg(state, stderr) {
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    let dst = state.resolve_path(&toks[1]);
    if !src.is_file() {
        let _ = writeln!(stderr, "Input file not found: {}", toks[0]);
        return 1;
    }
    let size_spec = toks[2].replace('x', ":").replace('X', ":");
    let vf = format!("scale={}", size_spec);
    let ff = vec![
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
        "-vf".to_string(),
        vf,
        dst.to_string_lossy().into_owned(),
    ];
    let code = run_ffmpeg(&ff, stderr);
    if code == 0 {
        let _ = writeln!(stdout, "Resized {} -> {} ({})", toks[0], toks[1], toks[2]);
    }
    code
}

pub fn cmd_trim_media(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 4 {
        let _ = writeln!(stderr, "Usage: trim-media <input> <output> <start> <duration>");
        return 1;
    }
    if !ensure_ffmpeg(state, stderr) {
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    let dst = state.resolve_path(&toks[1]);
    if !src.is_file() {
        let _ = writeln!(stderr, "Input file not found: {}", toks[0]);
        return 1;
    }
    let ff = vec![
        "-y".to_string(),
        "-ss".to_string(),
        toks[2].clone(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
        "-t".to_string(),
        toks[3].clone(),
        "-c".to_string(),
        "copy".to_string(),
        dst.to_string_lossy().into_owned(),
    ];
    let code = run_ffmpeg(&ff, stderr);
    if code == 0 {
        let _ = writeln!(stdout, "Trimmed {} -> {} ({} + {})", toks[0], toks[1], toks[2], toks[3]);
    }
    code
}

pub fn cmd_convert(
    mode: &str,
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.len() < 2 {
        let _ = writeln!(
            stderr,
            "Usage: {} <input> <output> [extra ffmpeg args...]\nExamples:\n  convert photo.png photo.jpg\n  convert clip.gif clip.mp4\n  convert movie.mp4 clip.gif\n  convert song.wav song.mp3",
            mode
        );
        return 1;
    }
    let src = state.resolve_path(&toks[0]);
    let dst = state.resolve_path(&toks[1]);
    if !src.is_file() {
        let _ = writeln!(stderr, "Input file not found: {}", toks[0]);
        return 1;
    }
    let in_ext = ext_lower(&src);
    let out_ext = ext_lower(&dst);
    let has_extra = toks.len() > 2;

    if !has_extra && in_ext == "gif" && is_video_ext(&out_ext) {
        return cmd_gif2vid(&format!("\"{}\" \"{}\"", toks[0], toks[1]), state, stdout, stderr);
    }
    if !has_extra && is_video_ext(&in_ext) && out_ext == "gif" {
        return cmd_vid2gif(&format!("\"{}\" \"{}\"", toks[0], toks[1]), state, stdout, stderr);
    }
    if !has_extra && is_video_ext(&in_ext) && is_audio_ext(&out_ext) {
        return cmd_extract_audio(&format!("\"{}\" \"{}\"", toks[0], toks[1]), state, stdout, stderr);
    }

    if !ensure_ffmpeg(state, stderr) {
        return 1;
    }
    let mut ff = vec![
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
    ];
    if mode == "img-convert" && !is_image_ext(&out_ext) {
        let _ = writeln!(stderr, "img-convert: '{}' is not a recognized image format.", out_ext);
        return 1;
    }
    if mode == "vid-convert" && !is_video_ext(&out_ext) && out_ext != "gif" {
        let _ = writeln!(stderr, "vid-convert: '{}' is not a recognized video format.", out_ext);
        return 1;
    }
    if mode == "aud-convert" {
        if !is_audio_ext(&out_ext) {
            let _ = writeln!(stderr, "aud-convert: '{}' is not a recognized audio format.", out_ext);
            return 1;
        }
        ff.push("-vn".to_string());
    }
    if is_video_ext(&out_ext) && out_ext == "mp4" && !has_extra {
        ff.extend([
            "-movflags".to_string(),
            "faststart".to_string(),
            "-pix_fmt".to_string(),
            "yuv420p".to_string(),
        ]);
    }
    for extra in &toks[2..] {
        ff.push(extra.clone());
    }
    ff.push(dst.to_string_lossy().into_owned());
    let code = run_ffmpeg(&ff, stderr);
    if code == 0 {
        let _ = writeln!(stdout, "Converted {} -> {}", toks[0], toks[1]);
    }
    code
}

pub fn cmd_media_info(
    args_raw: &str,
    state: &mut ShellState,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let toks = tokenize_args(args_raw);
    if toks.is_empty() {
        let _ = writeln!(stderr, "Usage: media-info <file>");
        return 1;
    }
    let path = state.resolve_path(&toks[0]);
    if !path.is_file() {
        let _ = writeln!(stderr, "File not found: {}", toks[0]);
        return 1;
    }
    if state.search_path_executable("ffprobe").is_some() {
        let out = Command::new("ffprobe")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-show_format",
                "-show_streams",
                &path.to_string_lossy(),
            ])
            .output();
        if let Ok(o) = out {
            let _ = stdout.write_all(&o.stdout);
            if o.status.success() {
                return 0;
            }
        }
    }
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(e) => {
            let _ = writeln!(stderr, "{}", e);
            return 1;
        }
    };
    let mut head = [0u8; 32];
    let n = fs::File::open(&path)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
        .unwrap_or(0);
    let b = &head[..n];
    let kind = if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        "PNG image"
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "JPEG image"
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        "GIF animation/image"
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        "WebP image"
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE" {
        "WAV audio"
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"AVI " {
        "AVI video"
    } else if b.starts_with(b"ID3") || (b.len() >= 2 && b[0] == 0xFF && (b[1] & 0xE0) == 0xE0) {
        "MP3 audio"
    } else if b.starts_with(b"fLaC") {
        "FLAC audio"
    } else if b.starts_with(b"OggS") {
        "Ogg media"
    } else if b.len() >= 8 && &b[4..8] == b"ftyp" {
        "MP4/MOV/M4A media"
    } else if b.starts_with(b"BM") {
        "BMP image"
    } else {
        "Unknown binary/media"
    };
    let _ = writeln!(stdout, "File:   {}", path.to_string_lossy());
    let _ = writeln!(stdout, "Type:   {}", kind);
    let _ = writeln!(stdout, "Size:   {} bytes", meta.len());
    if kind == "PNG image" && b.len() >= 24 {
        let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
        let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
        let _ = writeln!(stdout, "Dims:   {}x{}", w, h);
    } else if kind == "GIF animation/image" && b.len() >= 10 {
        let w = u16::from_le_bytes([b[6], b[7]]);
        let h = u16::from_le_bytes([b[8], b[9]]);
        let _ = writeln!(stdout, "Dims:   {}x{}", w, h);
    }
    0
}
