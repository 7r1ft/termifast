<div align="center">

<img src="assets/termifast.png" alt="termifast" width="112" height="112" />

# termifast

---

**A blazingly fast, zero-dependency replacement for Windows Command Prompt in Rust.**<br />
Built from scratch with raw Win32 APIs, no external crates, static CRT for Windows 7+,<br />
token-by-token smart autocomplete, and native CMD + PowerShell commands.

![version](https://img.shields.io/badge/version-v0.1.0-1f2937?style=flat-square&labelColor=111827&color=374151)
![platforms](https://img.shields.io/badge/platforms-Windows%207%2B%20x64-1f2937?style=flat-square&labelColor=111827&color=374151)
![deps](https://img.shields.io/badge/dependencies-0%20crates-1f2937?style=flat-square&labelColor=111827&color=374151)
![size](https://img.shields.io/badge/binary-~994%20KB-1f2937?style=flat-square&labelColor=111827&color=374151)
![license](https://img.shields.io/badge/license-MIT-1f2937?style=flat-square&labelColor=111827&color=374151)

[Highlights](#highlights) · [Benchmark](#benchmark) · [Commands](#commands) · [Autocomplete](#smart-autocomplete) · [Install](#install) · [Releases](https://github.com/7r1ft/termifast/releases)

</div>

---

## Highlights

- **Zero external crates** — pure Rust `std` + minimal `kernel32`/`advapi32` Win32 FFI.
- **Static CRT (`+crt-static`)** — runs standalone on **Windows 7 SP1, 8.1, 10, and 11** with no VC++ Redistributable required.
- **Tiny & lean** — **~994 KB** stripped fat-LTO binary, **~3.8 MB working set / 0.77 MB private RAM**.
- **Faster than `cmd.exe`** — O(1) stack-allocated builtin dispatch, lazy `PATH` executable cache, and zero subprocess spawns for native commands.
- **CMD + PowerShell + Unix** — exact `cmd.exe` syntax (`%VAR%`, `!VAR!`, `for`, `if`, `goto`, `call`, `set /a`, batch files, pipes, redirections) alongside native PowerShell cmdlets, `./` execution, and 30+ fast utilities.
- **Clean local data layout** — settings, cache, and custom executables live under `%LOCALAPPDATA%\TermiFast\`.

---

## Benchmark

Run [`comparetocmd.bat`](comparetocmd.bat) on your machine to compare `termifast.exe` against `cmd.exe` side-by-side:

| Shell | 30 Cold Runs (`/c "echo ok"`) | Avg / Run |
| :--- | ---: | ---: |
| **`termifast.exe`** | **187.3 ms** | **6.24 ms** |
| `cmd.exe` | 315.0 ms | 10.50 ms |

> Measured on Windows 11 x64 (`AMD Ryzen 5 7535HS`). Exact numbers vary with CPU load and Defender real-time scanning.

---

## Commands

| Category | Built-in Commands |
| :--- | :--- |
| **CMD Core** | `dir`, `cd`/`chdir`, `md`/`mkdir`, `rd`/`rmdir`, `copy`, `move`, `del`/`erase`, `ren`/`rename`, `type`, `mklink`, `attrib`, `tree`, `xcopy`, `find`, `fc`, `where`, `cls`/`clear`, `color`, `echo`, `exit`, `set`, `setlocal`, `endlocal`, `path`, `prompt`, `title`, `date`, `time`, `ver`, `verify`, `vol`, `chcp`, `pushd`, `popd`, `dirs`, `doskey`, `pause`, `more`, `sort`, `timeout`, `start`, `choice`, `clip`, `assoc`, `ftype`, `whoami`, `hostname`, `mem`, `uptime`, `systeminfo`, `help` |
| **Batch & Flow** | `if`, `for` (`/d`, `/r`, `/l`), `call`, `goto`, `shift`, `rem`, `.bat`/`.cmd` multi-line blocks, `%VAR:old=new%`, `%VAR:~off,len%`, `!VAR!` delayed expansion |
| **PowerShell** | `ls`/`gci`, `pwd`/`gl`, `sl`, `cat`/`gc`, `sc`, `ac`, `cp`/`cpi`, `mv`/`mi`, `rm`/`ri`, `ni`/`touch`, `rni`, `gi`, `Test-Path`, `Resolve-Path`, `Split-Path`, `Join-Path`, `Select-String`/`sls`/`grep`, `Select-Object`, `Sort-Object`, `Measure-Object`/`wc`, `head`, `tail`, `uniq`, `tee`, `Write-Host`, `Get-Date`, `Get-Random`, `Get-PSDrive`, `Get-Process`/`ps`, `Stop-Process`/`kill`, `Get-Service`, `Get-FileHash`, `Get-Clipboard`, `Get-Command`, `Get-Variable`, `Set-Alias`, `Start-Sleep`/`sleep`, `Measure-Command`, `curl`/`iwr`/`wget`, `./script.ps1` |
| **Linux & Custom (100+)** | `uname`, `nproc`, `arch`, `id`, `free`, `lscpu`, `printenv`, `ll`, `la`, `reset`, `sed`, `awk`, `fold`, `expand`, `unexpand`, `shuf`, `cut`, `tr`, `rev`, `nl`, `tac`, `du`, `df`, `stat`, `basename`, `dirname`, `realpath`, `readlink`, `ln`, `cmp`, `strings`, `xxd`/`hexdump`, `truncate`, `mktemp`, `file`, `test`, `ifconfig`, `dig`/`nslookup`, `traceroute`, `upper`, `lower`, `trim`, `squeeze`, `titlecase`, `dedup`, `lines`, `words`, `chars`, `rot13`, `morse`, `urlencode`, `hex`, `unhex`, `bin`, `oct`, `charcode`, `chr`, `strip-ansi`, `fnv1a`, `crc32`, `isprime`, `factor`, `fib`, `gcd`, `lcm`, `sum`, `avg`, `coin`, `dice`, `rng`, `pwgen`/`password`, `epoch`/`timestamp`, `fromepoch`, `box`, `banner`, `repeat`, `fortune`, `mkcd`, `..`, `...`, `....`, `sizes`, `findf`, `trash`, `paste`, `port`, `killp`, `myip`, `flushdns`, `sysinfo`, `hash`, `pathls`, `envget`, `gs`, `ga`, `gcommit`, `gp`, `json`, `extract`, `note`, `timer`, `hist`, `reload`, `clean-temp`, `weather`, `qr`, `fetch`/`neofetch` (Windows 11 logo), `calc`/`math` (PEMDAS), `uuid`/`guid`, `base64`, `seq`, `cal`, `settings`, `clear-autocomplete`, `updater` |

Any unimplemented `Verb-Noun` PowerShell cmdlet automatically delegates to `pwsh` or `powershell`.

---

## Smart Autocomplete

`termifast` uses **token-by-token progressive suggestions** instead of dumping full sentences from history:

1. **First**, it suggests only the **command name** as you type.
2. **After a space**, it suggests only the **next single subcommand, key, or flag** (e.g. `settings` → `list` / `get` / `set` / `reset` / `path` → key name → `on` / `off`).
3. **No-guess commands** — free-form, path, and GUI commands (`echo`, `cd`, `mkdir`, `notepad.exe`, external binaries) never produce noisy guesses.
4. Press `Right` or `End` to accept just the current word, `Tab` for path/command completion, `Ctrl+R` for reverse history search, and run `clear-autocomplete` anytime to wipe history & cache.

---

## Local Data Directory

```text
%LOCALAPPDATA%\TermiFast\
├── termifast.exe          # installed binary
├── settings.cfg           # settings managed via `settings`
├── cache\
│   └── history.txt        # autocomplete & command history
└── bin\                   # drop custom .exe / .cmd / .bat / .ps1 tools here
```

---

## Install

### Prebuilt Release (Recommended)
Download from [**Releases**](https://github.com/7r1ft/termifast/releases):
- **`termifast-setup.exe`** — terminal-styled installer (installs to `%LOCALAPPDATA%\TermiFast`, creates `cache\` & `bin\`, adds to User `PATH` with no admin required, supports uninstall)
- **`termifast.exe`** — standalone portable binary
- **`comparetocmd.bat`** — side-by-side benchmark vs `cmd.exe`

### Build from Source
```bat
git clone https://github.com/7r1ft/termifast.git
cd termifast
cargo build --release
```

Outputs:
- `target\release\termifast.exe`
- `target\release\termifast-setup.exe`

---

## CLI Usage

```bat
termifast                        :: Interactive shell
termifast /c "dir /b | sort"     :: Run command and exit
termifast /k "fetch"             :: Run command and stay open
termifast /v:on script.cmd       :: Run batch script with delayed expansion
```

---

## License

MIT License — see [LICENSE](LICENSE).
