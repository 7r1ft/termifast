<div align="center">

<h1>
  <img src="assets/termifast.png" alt="TermiFast logo" width="44" height="44" valign="middle" />
  &nbsp;TermiFast
</h1>

<p><strong>TermiFast is a fast, zero-dependency Rust shell for Windows and Linux.</strong></p>

<p>
  <a href="#features">Features</a> &bull;
  <a href="#get-started">Quickstart</a> &bull;
  <a href="#media--gif-conversion">Media</a> &bull;
  <a href="https://7r1ft.github.io/termifast/docs.html">Documentation</a> &bull;
  <a href="https://7r1ft.github.io/termifast/trybox.html">Trybox</a>
</p>

<br />

<img src="assets/preview.png" alt="TermiFast v0.3.0 preview" width="900" />

</div>

---

## &#9889; Get started

Download the standalone TermiFast v0.3.0 binary for your operating system:

| Platform | Link |
| :--- | :--- |
| **Windows (Installer)** | [Download `termifast-setup.exe`](https://github.com/7r1ft/termifast/releases/download/v0.3.0/termifast-setup.exe) |
| **Windows (Portable x64)** | [Download `termifast.exe`](https://github.com/7r1ft/termifast/releases/download/v0.3.0/termifast.exe) |
| **Linux (AppImage x86_64)** | [Download `termifast.AppImage`](https://github.com/7r1ft/termifast/releases/download/v0.3.0/termifast.AppImage) |
| **Benchmark Script** | [Download `comparetocmd.bat`](https://github.com/7r1ft/termifast/releases/download/v0.3.0/comparetocmd.bat) |

On Windows, place `termifast-setup.exe` and `termifast.exe` in the same folder and run `termifast-setup.exe`.  
On Linux, run:

```sh
chmod +x termifast.AppImage
./termifast.AppImage
```

All releases are available on [GitHub Releases](https://github.com/7r1ft/termifast/releases).

---

## Features

- **Zero external Rust crates** &mdash; built purely with Rust `std` and native OS APIs (static CRT for Windows 7 SP1+).
- **Full CMD + PowerShell + Linux command set** &mdash; supports pipes (`|`), chaining (`&`, `&&`, `||`), redirections (`>`, `>>`, `2>&1`), `.bat`/`.cmd` delegation to `cmd.exe`, `.ps1` execution, and 200+ built-in commands.
- **Smart token-by-token autocomplete** &mdash; ghost suggestions, `Right`/`End` accept, `Tab` completion, `Ctrl+R` history search, and `Ctrl+V` clipboard paste.
- **Real OS logos in `fetch` / `neofetch`** &mdash; colored Windows 11 logo on Windows and real distro logos on Linux (Arch, Ubuntu, Debian, Fedora, Mint, Manjaro, Pop!_OS, Kali, openSUSE, Alpine, NixOS, CentOS/RHEL/Rocky/AlmaLinux).
- **Custom commands folder** &mdash; drop executables or scripts into `%LOCALAPPDATA%\TermiFast\bin\` (Windows) or `~/.config/termifast/bin/` (Linux). Jump there anytime with `cd %2/bin`.
- **Browser IDE Trybox** &mdash; try TermiFast in your browser with a VS Code-style Explorer, editable file tab, and integrated terminal at [7r1ft.github.io/termifast/trybox.html](https://7r1ft.github.io/termifast/trybox.html).

---

## Media & GIF conversion

Built-in media commands wrap `ffmpeg` / `ffprobe` when installed (and provide pure-Rust PNG/GIF header inspection in `media-info`):

```cmd
gif2vid demo.gif demo.mp4
vid2gif clip.mp4 clip.gif 15 480
convert photo.png photo.webp
extract-audio video.mp4 song.mp3
resize-img photo.png small.png 800x600
trim-media clip.mp4 cut.mp4 00:00:05 10
media-info assets/termifast.png
```

---

## Command highlights

| Category | Examples |
| :--- | :--- |
| **Files & Disk** | `dir`, `cd %1` / `cd %2`, `tree-size`, `dups`, `bigfiles`, `recent`, `empty-dirs`, `rename-ext`, `split-file`, `join-files`, `flatten`, `count-ext`, `backup` |
| **Text & Data** | `diff`, `diff-words`, `replace`, `csv`, `json`, `json-get`, `toml2json`, `env2json`, `wrap`, `indent`, `strip-empty`, `freq`, `slug`, `case`, `template`, `lorem` |
| **Dev & Network** | `serve`, `http`, `cidr`, `jwt`, `hmac`, `entropy`, `urlencode-d`, `html-esc`, `html-unesc`, `semver`, `cron-next`, `unit`, `hexview`, `lines-range` |
| **Productivity** | `bench`, `countdown`, `stopwatch`, `todo`, `bookmark`, `scratch`, `cheat`, `colors`, `matrix`, `clip-file`, `alias-save`, `settings`, `properties` |

---

## Build from source

```sh
git clone https://github.com/7r1ft/termifast.git
cd termifast
cargo build --release
```

Outputs:
- Windows: `target\release\termifast.exe` and `target\release\termifast-setup.exe`
- Linux: `target/release/termifast`

---

## License

Licensed under the [MIT License](LICENSE). Copyright &copy; 2026 7r1ft.
