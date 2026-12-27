# Windows Terminal Custom Command Ideas

A curated list of practical commands to add via your shell profile (PowerShell `$PROFILE`), `.bat`/`.cmd` scripts on `PATH`, or a custom wrapper CLI.

## Navigation & Files

- `mkcd <dir>` — Creates a folder and immediately `cd`s into it.
- `..`, `...`, `....` — Jumps up 1, 2, or 3 parent directories quickly.
- `touch <file>` — Creates an empty file (or updates its modified timestamp) like on Linux.
- `sizes [path]` — Lists folders and files sorted by size to spot what is using disk space.
- `trash <file>` — Sends files to the Recycle Bin instead of permanently deleting them.
- `open [path]` — Opens the current (or given) folder in File Explorer.
- `findf <pattern>` — Recursively searches filenames in the current directory with minimal output.

## System, Network & Processes

- `port <number>` — Shows which process ID and app is listening on a specific port.
- `killp <name>` — Force-kills all processes matching a name without opening Task Manager.
- `myip` — Prints both your local LAN IP and your public IP cleanly.
- `flushdns` — Runs `ipconfig /flushdns` and prints a quick confirmation.
- `sysinfo` — Compact readout of CPU usage, free RAM, disk space, and uptime.
- `clip` / `paste` — Pipes output straight to the clipboard or dumps clipboard text to stdout (e.g., `paste > notes.txt`).
- `which <cmd>` — Prints the exact executable path Windows resolves for a command.

## Dev & Coding Shortcuts

- `serve [port]` — Spins up a quick local static HTTP server in the current folder.
- `gs` / `ga` / `gc <msg>` / `gp` — Short aliases for `git status`, `git add .`, `git commit -m`, and `git push`.
- `json [file]` — Pretty-prints and validates JSON from a file or piped stdin.
- `hash <file>` — Computes a SHA-256 (or MD5) checksum for quick file verification.
- `envget` / `pathls` — Prints your `PATH` entries one per line for readability.
- `newproj <lang> <name>` — Scaffolds a starter project folder with your preferred layout (gitignore, main file, build config).

## Everyday Quality of Life

- `extract <archive>` — One command to unzip `.zip`, `.tar.gz`, `.7z`, and other archives without remembering tool flags.
- `note <text>` — Appends a timestamped one-liner to a quick notes file; running `note` with no arguments prints recent entries.
- `timer <mins> [label]` — Counts down and plays a sound or shows a Windows notification when done.
- `hist <query>` — Searches your past command history quickly.
- `reload` — Reloads your shell profile/config after editing it without restarting the terminal.
- `clean-temp` — Clears safe temporary caches (`%TEMP%`, old build outputs) and reports how much space was freed.

## Optional Visual / Fun Ones

- `weather [city]` — Fetches a compact ASCII forecast right in the terminal (e.g., via `wttr.in`).
- `qr <text/url>` — Prints a scannable QR code in the terminal window to send links to your phone.
- `uptime` — Shows how long your PC has been running since the last boot.
