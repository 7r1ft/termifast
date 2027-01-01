pub mod custom;
pub mod extra;
pub mod fetch;
pub mod flow;
pub mod fs;
pub mod linux;
pub mod media;
pub mod ps;
pub mod qol;
pub mod sys;

use std::io::Write;

use crate::state::ShellState;

pub const BUILTIN_NAMES: &[&str] = &[
    "assoc", "attrib", "call", "cd", "chdir", "chcp", "choice", "clear", "clip", "cls", "color",
    "copy",
    "date", "del", "dir", "dirs", "doskey", "echo", "endlocal", "erase", "exit", "fc", "fetch",
    "find", "for", "ftype", "goto", "help", "hostname", "if", "md", "mem", "mkdir", "mklink",
    "more", "move", "neofetch", "path", "pause", "popd", "prompt", "pushd", "rd", "rem", "ren",
    "rename", "rmdir", "set", "setlocal", "shift", "sort", "start", "systeminfo", "time",
    "timeout", "title", "tree", "type", "uptime", "ver", "verify", "vol", "where", "which",
    "whoami", "xcopy",
    "ac", "add-content", "cat", "clhy", "clear-history", "clear-host", "copy-item", "cp", "cpi",
    "curl", "format-list", "format-table", "fl", "ft", "gal", "gc", "gcb", "gci", "gcm", "gdr",
    "get-alias", "get-childitem", "get-clipboard", "get-command", "get-computerinfo",
    "get-content", "get-date", "get-filehash", "get-help", "get-history", "get-host", "get-item",
    "get-location", "get-process", "get-psdrive", "get-random", "get-service", "get-uptime",
    "get-variable", "gi", "gl", "gps", "grep", "gsv", "gv", "h", "head", "history",
    "invoke-command", "invoke-expression", "invoke-restmethod", "invoke-webrequest", "icm", "iex",
    "irm", "iwr", "join-path", "kill", "ls", "man", "measure", "measure-command",
    "measure-object", "mi", "move-item", "mv", "new-guid", "new-item", "ni", "out-file",
    "out-null", "out-string", "ps", "pwd", "ral", "remove-alias", "remove-item",
    "remove-variable", "rename-item", "resolve-dnsname", "resolve-path", "ri", "rm", "rni", "rv",
    "rvpa", "sal", "saps", "sc", "scb", "select", "select-object", "select-string", "set-alias",
    "set-clipboard", "set-content", "set-location", "set-variable", "sl", "sleep", "sls",
    "sort-object", "split-path", "spps", "start-process", "start-sleep", "stop-process", "sv",
    "tail", "tee", "tee-object", "test-connection", "test-netconnection", "test-path", "tnc",
    "touch", "uniq", "wc", "wget", "where-object", "foreach", "foreach-object", "convertfrom-json",
    "convertto-json", "compare-object", "get-timezone", "get-culture", "get-executionpolicy",
    "get-localuser", "get-netipaddress", "format-wide", "fw", "write", "write-error", "write-host",
    "write-output", "write-warning",
    "alias", "base64", "basename", "cal", "calc", "clear-autocomplete", "clearac", "cmp",
    "config", "cut", "df", "dirname", "du", "env", "export", "false", "guid", "hexdump", "ln",
    "math", "nl", "open", "properties", "props", "readlink", "realpath", "reset-history", "rev",
    "seq", "settings",
    "size", "stat", "strings", "tac", "tr", "true", "unalias", "unset", "update", "updater",
    "uuid", "xxd", "yes",
    "..", "...", "....", "clean-temp", "envget", "extract", "findf", "flushdns", "ga", "gcommit",
    "gp", "gs", "hash", "hist", "json", "killp", "mkcd", "myip", "note", "paste", "pathls",
    "port", "qr", "reload", "sizes", "sysinfo", "timer", "trash", "weather",
    "arch", "avg", "awk", "banner", "bin", "box", "charcode", "chars", "chmod", "chown", "chr",
    "coin", "column", "comm", "crc32", "dedup", "dice", "diff", "dig", "edit", "egrep", "epoch",
    "expand", "factor", "fgrep", "fib", "file", "fnv1a", "fold", "fortune", "free", "fromepoch",
    "gcd", "groups", "gunzip", "gzip", "hex", "id", "ifconfig", "isprime", "killall", "la", "lcm",
    "lines", "ll", "locate", "logout", "lower", "lscpu", "md5sum", "mktemp", "morse", "nano",
    "nproc", "nslookup", "oct", "password", "pkill", "printenv", "printf", "pwgen", "read",
    "repeat", "reset", "rg", "rng", "rot13", "sed", "sha1sum", "sha256sum", "shuf", "source",
    "squeeze", "strip-ansi", "sum", "sync", "tar", "test", "timestamp", "titlecase", "top",
    "traceroute", "trim", "truncate", "uname", "unexpand", "unhex", "unzip", "upper", "urlencode",
    "vi", "vim", "watch", "words", "xargs",
    "convert", "img-convert", "imgconv", "vid-convert", "vidconv", "aud-convert", "audconv",
    "gif2vid", "vid2gif", "extract-audio", "resize-img", "trim-media", "media-info",
    "serve", "http", "bench", "countdown", "stopwatch", "tree-size", "dups", "replace",
    "csv", "slug", "lorem", "cidr", "hexview", "lines-range", "backup", "clip-file",
    "todo", "colors", "bookmark", "rename-ext", "empty-dirs", "bigfiles", "recent",
    "split-file", "join-files", "flatten", "count-ext", "json-get", "toml2json", "env2json",
    "wrap", "indent", "strip-empty", "freq", "diff-words", "template", "case", "jwt",
    "hmac", "entropy", "urlencode-d", "html-esc", "html-unesc", "semver", "scratch",
    "cheat", "cron-next", "unit", "matrix", "alias-save",
];

#[inline]
pub fn is_builtin(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 24 {
        return false;
    }
    let mut buf = [0u8; 24];
    for (i, &b) in bytes.iter().enumerate() {
        buf[i] = b.to_ascii_lowercase();
    }
    let lower = match std::str::from_utf8(&buf[..bytes.len()]) {
        Ok(s) => s,
        Err(_) => return false,
    };
    matches!(
        lower,
        "assoc" | "attrib" | "call" | "cd" | "chdir" | "chcp" | "choice" | "clear" | "clip"
            | "cls" | "color" | "copy" | "date" | "del" | "dir" | "dirs" | "doskey" | "echo" | "endlocal"
            | "erase" | "exit" | "fc" | "fetch" | "find" | "for" | "ftype" | "goto" | "help"
            | "hostname" | "if" | "md" | "mem" | "mkdir" | "mklink" | "more" | "move"
            | "neofetch" | "path" | "pause" | "popd" | "prompt" | "pushd" | "rd" | "rem" | "ren"
            | "rename" | "rmdir" | "set" | "setlocal" | "shift" | "sort" | "start" | "systeminfo"
            | "time" | "timeout" | "title" | "tree" | "type" | "uptime" | "ver" | "verify"
            | "vol" | "where" | "which" | "whoami" | "xcopy"
            | "ac" | "add-content" | "cat" | "clhy" | "clear-history" | "clear-host"
            | "copy-item" | "cp" | "cpi" | "curl" | "format-list" | "format-table" | "fl" | "ft"
            | "gal" | "gc" | "gcb" | "gci" | "gcm" | "gdr" | "get-alias" | "get-childitem"
            | "get-clipboard" | "get-command" | "get-computerinfo" | "get-content" | "get-date"
            | "get-filehash" | "get-help" | "get-history" | "get-host" | "get-item"
            | "get-location" | "get-process" | "get-psdrive" | "get-random" | "get-service"
            | "get-uptime" | "get-variable" | "gi" | "gl" | "gps" | "grep" | "gsv" | "gv" | "h"
            | "head" | "history" | "invoke-command" | "invoke-expression" | "invoke-restmethod"
            | "invoke-webrequest" | "icm" | "iex" | "irm" | "iwr" | "join-path" | "kill" | "ls"
            | "man" | "measure" | "measure-command" | "measure-object" | "mi" | "move-item"
            | "mv" | "new-guid" | "new-item" | "ni" | "out-file" | "out-null" | "out-string"
            | "ps" | "pwd" | "ral" | "remove-alias" | "remove-item" | "remove-variable"
            | "rename-item" | "resolve-dnsname" | "resolve-path" | "ri" | "rm" | "rni" | "rv"
            | "rvpa" | "sal" | "saps" | "sc" | "scb" | "select" | "select-object"
            | "select-string" | "set-alias" | "set-clipboard" | "set-content" | "set-location"
            | "set-variable" | "sl" | "sleep" | "sls" | "sort-object" | "split-path" | "spps"
            | "start-process" | "start-sleep" | "stop-process" | "sv" | "tail" | "tee"
            | "tee-object" | "test-connection" | "test-netconnection" | "test-path" | "tnc"
            | "touch" | "uniq" | "wc" | "wget" | "where-object" | "foreach" | "foreach-object"
            | "convertfrom-json" | "convertto-json" | "compare-object" | "get-timezone"
            | "get-culture" | "get-executionpolicy" | "get-localuser" | "get-netipaddress"
            | "format-wide" | "fw" | "write" | "write-error" | "write-host" | "write-output"
            | "write-warning"
            | "alias" | "base64" | "basename" | "cal" | "calc" | "clear-autocomplete"
            | "clearac" | "cmp" | "config" | "cut" | "df" | "dirname" | "du" | "env" | "export"
            | "false" | "guid" | "hexdump" | "ln" | "math" | "nl" | "open" | "properties"
            | "props" | "readlink" | "realpath" | "reset-history" | "rev" | "seq" | "settings" | "size" | "stat"
            | "strings" | "tac" | "tr" | "true" | "unalias" | "unset" | "update" | "updater"
            | "uuid" | "xxd" | "yes"
            | ".." | "..." | "...." | "clean-temp" | "envget" | "extract" | "findf" | "flushdns"
            | "ga" | "gcommit" | "gp" | "gs" | "hash" | "hist" | "json" | "killp" | "mkcd"
            | "myip" | "note" | "paste" | "pathls" | "port" | "qr" | "reload" | "sizes"
            | "sysinfo" | "timer" | "trash" | "weather"
            | "arch" | "avg" | "awk" | "banner" | "bin" | "box" | "charcode" | "chars" | "chmod"
            | "chown" | "chr" | "coin" | "column" | "comm" | "crc32" | "dedup" | "dice" | "diff"
            | "dig" | "edit" | "egrep" | "epoch" | "expand" | "factor" | "fgrep" | "fib" | "file"
            | "fnv1a" | "fold" | "fortune" | "free" | "fromepoch" | "gcd" | "groups" | "gunzip"
            | "gzip" | "hex" | "id" | "ifconfig" | "isprime" | "killall" | "la" | "lcm" | "lines"
            | "ll" | "locate" | "logout" | "lower" | "lscpu" | "md5sum" | "mktemp" | "morse"
            | "nano" | "nproc" | "nslookup" | "oct" | "password" | "pkill" | "printenv" | "printf"
            | "pwgen" | "read" | "repeat" | "reset" | "rg" | "rng" | "rot13" | "sed" | "sha1sum"
            | "sha256sum" | "shuf" | "source" | "squeeze" | "strip-ansi" | "sum" | "sync" | "tar"
            | "test" | "timestamp" | "titlecase" | "top" | "traceroute" | "trim" | "truncate"
            | "uname" | "unexpand" | "unhex" | "unzip" | "upper" | "urlencode" | "vi" | "vim"
            | "watch" | "words" | "xargs"
            | "convert" | "img-convert" | "imgconv" | "vid-convert" | "vidconv"
            | "aud-convert" | "audconv" | "gif2vid" | "vid2gif" | "extract-audio"
            | "resize-img" | "trim-media" | "media-info"
            | "serve" | "http" | "bench" | "countdown" | "stopwatch" | "tree-size" | "dups"
            | "replace" | "csv" | "slug" | "lorem" | "cidr" | "hexview" | "lines-range"
            | "backup" | "clip-file" | "todo" | "colors" | "bookmark" | "rename-ext"
            | "empty-dirs" | "bigfiles" | "recent" | "split-file" | "join-files" | "flatten"
            | "count-ext" | "json-get" | "toml2json" | "env2json" | "wrap" | "indent"
            | "strip-empty" | "freq" | "diff-words" | "template" | "case" | "jwt" | "hmac"
            | "entropy" | "urlencode-d" | "html-esc" | "html-unesc" | "semver" | "scratch"
            | "cheat" | "cron-next" | "unit" | "matrix" | "alias-save"
    )
}

pub fn dispatch(
    name: &str,
    args_raw: &str,
    state: &mut ShellState,
    stdin_data: Option<&[u8]>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Option<i32> {
    let lower = name.to_ascii_lowercase();
    let code = match lower.as_str() {
        "dir" => fs::cmd_dir(args_raw, state, stdout, stderr),
        "cd" | "chdir" => fs::cmd_cd(args_raw, state, stdout, stderr),
        "md" | "mkdir" => fs::cmd_mkdir(args_raw, state, stdout, stderr),
        "rd" | "rmdir" => fs::cmd_rmdir(args_raw, state, stdout, stderr),
        "copy" => fs::cmd_copy(args_raw, state, stdout, stderr),
        "move" => fs::cmd_move(args_raw, state, stdout, stderr),
        "del" | "erase" => fs::cmd_del(args_raw, state, stdout, stderr),
        "ren" | "rename" => fs::cmd_ren(args_raw, state, stdout, stderr),
        "type" => fs::cmd_type(args_raw, state, stdout, stderr),
        "mklink" => fs::cmd_mklink(args_raw, state, stdout, stderr),
        "attrib" => fs::cmd_attrib(args_raw, state, stdout, stderr),
        "tree" => fs::cmd_tree(args_raw, state, stdout, stderr),
        "xcopy" => fs::cmd_xcopy(args_raw, state, stdout, stderr),
        "find" => fs::cmd_find(args_raw, state, stdin_data, stdout, stderr),
        "fc" => fs::cmd_fc(args_raw, state, stdout, stderr),
        "where" | "which" => fs::cmd_where(args_raw, state, stdout, stderr),

        "echo" | "write-output" | "write" => sys::cmd_echo(args_raw, state, stdout, stderr),
        "cls" | "clear" | "clear-host" => sys::cmd_cls(args_raw, state, stdout, stderr),
        "exit" => sys::cmd_exit(args_raw, state, stdout, stderr),
        "choice" => sys::cmd_choice(args_raw, state, stdout, stderr),
        "clip" | "set-clipboard" | "scb" => sys::cmd_clip(args_raw, state, stdin_data, stdout, stderr),
        "fetch" | "neofetch" => fetch::cmd_fetch(args_raw, state, stdout, stderr),
        "mem" => sys::cmd_mem(args_raw, state, stdout, stderr),
        "uptime" | "get-uptime" => sys::cmd_uptime(args_raw, state, stdout, stderr),
        "systeminfo" | "get-computerinfo" => sys::cmd_systeminfo(args_raw, state, stdout, stderr),
        "verify" => sys::cmd_verify(args_raw, state, stdout, stderr),
        "set" => sys::cmd_set(args_raw, state, stdout, stderr),
        "setlocal" => sys::cmd_setlocal(args_raw, state, stdout, stderr),
        "endlocal" => sys::cmd_endlocal(args_raw, state, stdout, stderr),
        "path" => sys::cmd_path(args_raw, state, stdout, stderr),
        "prompt" => sys::cmd_prompt(args_raw, state, stdout, stderr),
        "title" => sys::cmd_title(args_raw, state, stdout, stderr),
        "color" => sys::cmd_color(args_raw, state, stdout, stderr),
        "date" => sys::cmd_date(args_raw, state, stdout, stderr),
        "time" => sys::cmd_time(args_raw, state, stdout, stderr),
        "ver" => sys::cmd_ver(args_raw, state, stdout, stderr),
        "vol" => sys::cmd_vol(args_raw, state, stdout, stderr),
        "chcp" => sys::cmd_chcp(args_raw, state, stdout, stderr),
        "pushd" => sys::cmd_pushd(args_raw, state, stdout, stderr),
        "popd" => sys::cmd_popd(args_raw, state, stdout, stderr),
        "dirs" => sys::cmd_dirs(args_raw, state, stdout, stderr),
        "doskey" => sys::cmd_doskey(args_raw, state, stdout, stderr),
        "pause" => sys::cmd_pause(args_raw, state, stdout, stderr),
        "more" => sys::cmd_more(args_raw, state, stdin_data, stdout, stderr),
        "sort" | "sort-object" => sys::cmd_sort(args_raw, state, stdin_data, stdout, stderr),
        "timeout" => sys::cmd_timeout(args_raw, state, stdout, stderr),
        "start" | "start-process" | "saps" => sys::cmd_start(args_raw, state, stdout, stderr),
        "help" | "get-help" | "man" => sys::cmd_help(args_raw, state, stdout, stderr),
        "assoc" => sys::cmd_assoc(args_raw, state, stdout, stderr),
        "ftype" => sys::cmd_ftype(args_raw, state, stdout, stderr),
        "whoami" => sys::cmd_whoami(args_raw, state, stdout, stderr),
        "hostname" => sys::cmd_hostname(args_raw, state, stdout, stderr),

        "ls" | "get-childitem" | "gci" => ps::cmd_ls(args_raw, state, stdout, stderr),
        "pwd" | "get-location" | "gl" => ps::cmd_pwd(args_raw, state, stdout, stderr),
        "set-location" | "sl" => ps::cmd_set_location(args_raw, state, stdout, stderr),
        "cat" | "get-content" | "gc" => ps::cmd_get_content(args_raw, state, stdout, stderr),
        "set-content" | "sc" | "out-file" => ps::cmd_write_file(args_raw, state, stdin_data, stdout, stderr, false),
        "add-content" | "ac" => ps::cmd_write_file(args_raw, state, stdin_data, stdout, stderr, true),
        "cp" | "copy-item" | "cpi" => fs::cmd_copy(args_raw, state, stdout, stderr),
        "mv" | "move-item" | "mi" => fs::cmd_move(args_raw, state, stdout, stderr),
        "rm" | "ri" | "remove-item" => ps::cmd_remove_item(args_raw, state, stdout, stderr),
        "new-item" | "ni" => ps::cmd_new_item(args_raw, state, stdout, stderr),
        "rename-item" | "rni" => fs::cmd_ren(args_raw, state, stdout, stderr),
        "get-item" | "gi" => fs::cmd_dir(args_raw, state, stdout, stderr),
        "touch" => ps::cmd_touch(args_raw, state, stdout, stderr),
        "test-path" => ps::cmd_test_path(args_raw, state, stdout, stderr),
        "resolve-path" | "rvpa" => ps::cmd_resolve_path(args_raw, state, stdout, stderr),
        "split-path" => ps::cmd_split_path(args_raw, state, stdout, stderr),
        "join-path" => ps::cmd_join_path(args_raw, state, stdout, stderr),
        "select-string" | "sls" | "grep" => ps::cmd_select_string(args_raw, state, stdin_data, stdout, stderr),
        "select-object" | "select" => ps::cmd_select_object(args_raw, state, stdin_data, stdout, stderr),
        "head" => ps::cmd_head(args_raw, state, stdin_data, stdout, stderr),
        "tail" => ps::cmd_tail(args_raw, state, stdin_data, stdout, stderr),
        "measure-object" | "measure" | "wc" => ps::cmd_measure_object(args_raw, state, stdin_data, stdout, stderr),
        "uniq" => ps::cmd_uniq(args_raw, state, stdin_data, stdout, stderr),
        "tee" | "tee-object" => ps::cmd_tee(args_raw, state, stdin_data, stdout, stderr),
        "write-host" | "write-warning" | "out-string" | "format-list" | "format-table" | "fl" | "ft" => {
            ps::cmd_write_host(args_raw, state, stdout, stderr)
        }
        "write-error" => {
            let _ = writeln!(stderr, "{}", args_raw);
            1
        }
        "out-null" => 0,
        "get-date" => ps::cmd_get_date(args_raw, state, stdout, stderr),
        "get-random" => ps::cmd_get_random(args_raw, state, stdout, stderr),
        "get-psdrive" | "gdr" => ps::cmd_get_psdrive(args_raw, state, stdout, stderr),
        "get-clipboard" | "gcb" => ps::cmd_get_clipboard(args_raw, state, stdout, stderr),
        "get-filehash" => ps::cmd_get_filehash(args_raw, state, stdout, stderr),
        "get-process" | "ps" | "gps" => ps::cmd_get_process(args_raw, state, stdout, stderr),
        "stop-process" | "kill" | "spps" => ps::cmd_stop_process(args_raw, state, stdout, stderr),
        "get-service" | "gsv" => ps::cmd_get_service(args_raw, state, stdout, stderr),
        "start-sleep" | "sleep" => ps::cmd_sleep(args_raw, state, stdout, stderr),
        "measure-command" => ps::cmd_measure_command(args_raw, state, stdout, stderr),
        "invoke-webrequest" | "iwr" | "curl" | "wget" => ps::cmd_curl(args_raw, state, stdout, stderr),
        "get-command" | "gcm" => ps::cmd_get_command(args_raw, state, stdout, stderr),
        "get-variable" | "gv" => ps::cmd_get_variable(args_raw, state, stdout, stderr),
        "set-variable" | "sv" => {
            let mut toks = crate::parser::tokenize_args(args_raw);
            toks.retain(|t| !t.eq_ignore_ascii_case("-name") && !t.eq_ignore_ascii_case("-value"));
            if toks.len() >= 2 {
                sys::cmd_set(&format!("{}={}", toks[0], toks[1..].join(" ")), state, stdout, stderr)
            } else {
                1
            }
        }
        "remove-variable" | "rv" => {
            state.remove_env(args_raw.trim().trim_start_matches('$'));
            0
        }
        "get-alias" | "gal" => sys::cmd_doskey("/macros", state, stdout, stderr),
        "set-alias" | "sal" => ps::cmd_set_alias(args_raw, state, stdout, stderr),
        "remove-alias" | "ral" => {
            state.aliases.remove(&args_raw.trim().to_ascii_lowercase());
            0
        }
        "get-history" | "h" | "history" => sys::cmd_doskey("/history", state, stdout, stderr),
        "clear-history" | "clhy" => {
            state.history.clear();
            0
        }
        "get-host" => ps::cmd_get_host(args_raw, state, stdout, stderr),

        "uuid" | "guid" => extra::cmd_uuid(args_raw, state, stdout, stderr),
        "base64" => extra::cmd_base64(args_raw, state, stdin_data, stdout, stderr),
        "seq" => extra::cmd_seq(args_raw, state, stdout, stderr),
        "cut" => extra::cmd_cut(args_raw, state, stdin_data, stdout, stderr),
        "tr" => extra::cmd_tr(args_raw, state, stdin_data, stdout, stderr),
        "rev" => extra::cmd_rev(args_raw, state, stdin_data, stdout, stderr),
        "nl" => extra::cmd_nl(args_raw, state, stdin_data, stdout, stderr),
        "tac" => extra::cmd_tac(args_raw, state, stdin_data, stdout, stderr),
        "du" => extra::cmd_du(args_raw, state, stdout, stderr),
        "df" => extra::cmd_df(args_raw, state, stdout, stderr),
        "stat" => extra::cmd_stat(args_raw, state, stdout, stderr),
        "basename" => extra::cmd_basename(args_raw, state, stdout, stderr),
        "dirname" => extra::cmd_dirname(args_raw, state, stdout, stderr),
        "realpath" => ps::cmd_resolve_path(args_raw, state, stdout, stderr),
        "readlink" => extra::cmd_readlink(args_raw, state, stdout, stderr),
        "ln" => extra::cmd_ln(args_raw, state, stdout, stderr),
        "cmp" => extra::cmd_cmp(args_raw, state, stdout, stderr),
        "strings" => extra::cmd_strings(args_raw, state, stdin_data, stdout, stderr),
        "xxd" | "hexdump" => extra::cmd_xxd(args_raw, state, stdin_data, stdout, stderr),
        "cal" => extra::cmd_cal(args_raw, state, stdout, stderr),
        "calc" | "math" => extra::cmd_calc(args_raw, state, stdout, stderr),
        "clear-autocomplete" | "clearac" | "reset-history" => {
            extra::cmd_clear_autocomplete(args_raw, state, stdout, stderr)
        }
        "settings" | "config" => extra::cmd_settings(args_raw, state, stdout, stderr),
        "properties" | "props" => extra::cmd_properties(args_raw, state, stdout, stderr),
        "updater" | "update" => extra::cmd_updater(args_raw, state, stdout, stderr),

        "mkcd" => qol::cmd_mkcd(args_raw, state, stdout, stderr),
        ".." => qol::cmd_up_dirs(1, state, stdout, stderr),
        "..." => qol::cmd_up_dirs(2, state, stdout, stderr),
        "...." => qol::cmd_up_dirs(3, state, stdout, stderr),
        "sizes" => qol::cmd_sizes_alias(args_raw, state, stdout, stderr),
        "findf" => qol::cmd_findf(args_raw, state, stdout, stderr),
        "trash" => qol::cmd_trash(args_raw, state, stdout, stderr),
        "paste" => qol::cmd_paste(args_raw, state, stdout, stderr),
        "port" => qol::cmd_port(args_raw, state, stdout, stderr),
        "killp" => qol::cmd_killp(args_raw, state, stdout, stderr),
        "myip" => qol::cmd_myip(args_raw, state, stdout, stderr),
        "flushdns" => qol::cmd_flushdns(args_raw, state, stdout, stderr),
        "sysinfo" => qol::cmd_sysinfo_alias(args_raw, state, stdout, stderr),
        "hash" => ps::cmd_get_filehash(args_raw, state, stdout, stderr),
        "pathls" => qol::cmd_pathls(args_raw, state, stdout, stderr),
        "envget" => qol::cmd_envget(args_raw, state, stdout, stderr),
        "gs" => qol::cmd_git_shortcut(&["status"], args_raw, state, stdout, stderr),
        "ga" => qol::cmd_git_shortcut(&["add", "."], args_raw, state, stdout, stderr),
        "gcommit" => qol::cmd_git_shortcut(&["commit", "-m"], args_raw, state, stdout, stderr),
        "gp" => qol::cmd_git_shortcut(&["push"], args_raw, state, stdout, stderr),
        "json" => qol::cmd_json(args_raw, state, stdin_data, stdout, stderr),
        "extract" => qol::cmd_extract(args_raw, state, stdout, stderr),
        "note" => qol::cmd_note(args_raw, state, stdout, stderr),
        "timer" => qol::cmd_timer(args_raw, state, stdout, stderr),
        "hist" => qol::cmd_hist(args_raw, state, stdout, stderr),
        "reload" => qol::cmd_reload(args_raw, state, stdout, stderr),
        "clean-temp" => qol::cmd_clean_temp(args_raw, state, stdout, stderr),
        "weather" => qol::cmd_weather(args_raw, state, stdout, stderr),
        "qr" => qol::cmd_qr(args_raw, state, stdout, stderr),

        "uname" => linux::cmd_uname(args_raw, state, stdout, stderr),
        "nproc" => linux::cmd_nproc(args_raw, state, stdout, stderr),
        "arch" => linux::cmd_arch(args_raw, state, stdout, stderr),
        "id" => linux::cmd_id(args_raw, state, stdout, stderr),
        "free" => linux::cmd_free(args_raw, state, stdout, stderr),
        "lscpu" => linux::cmd_lscpu(args_raw, state, stdout, stderr),
        "printenv" => sys::cmd_set("", state, stdout, stderr),
        "ll" => ps::cmd_ls(args_raw, state, stdout, stderr),
        "la" => ps::cmd_ls(&format!("-Force {}", args_raw), state, stdout, stderr),
        "reset" => sys::cmd_cls(args_raw, state, stdout, stderr),
        "sed" => linux::cmd_sed(args_raw, state, stdin_data, stdout, stderr),
        "awk" => linux::cmd_awk(args_raw, state, stdin_data, stdout, stderr),
        "fold" => linux::cmd_fold(args_raw, state, stdin_data, stdout, stderr),
        "expand" => linux::cmd_expand(args_raw, state, stdin_data, stdout, stderr),
        "unexpand" => linux::cmd_unexpand(args_raw, state, stdin_data, stdout, stderr),
        "shuf" => linux::cmd_shuf(args_raw, state, stdin_data, stdout, stderr),
        "upper" | "lower" | "trim" | "squeeze" | "titlecase" | "dedup" | "lines" | "words"
        | "chars" | "rot13" | "urlencode" | "hex" | "unhex" | "strip-ansi" | "fnv1a" | "crc32" => {
            linux::cmd_transform(lower.as_str(), args_raw, state, stdin_data, stdout, stderr)
        }
        "bin" | "oct" | "charcode" | "chr" => linux::cmd_base_fmt(lower.as_str(), args_raw, stdout, stderr),
        "isprime" | "factor" | "fib" | "gcd" | "lcm" | "sum" | "avg" | "coin" | "dice" | "rng"
        | "pwgen" | "password" => {
            linux::cmd_math_extra(lower.as_str(), args_raw, state, stdout, stderr)
        }
        "epoch" | "timestamp" => linux::cmd_time_extra("epoch", args_raw, stdout, stderr),
        "fromepoch" => linux::cmd_time_extra("fromepoch", args_raw, stdout, stderr),
        "box" => linux::cmd_box(args_raw, stdout, stderr),
        "banner" => linux::cmd_banner(args_raw, stdout, stderr),
        "repeat" => linux::cmd_repeat(args_raw, state, stdout, stderr),
        "fortune" => linux::cmd_fortune(state, stdout, stderr),
        "morse" => linux::cmd_morse(args_raw, stdout, stderr),
        "truncate" => linux::cmd_truncate(args_raw, state, stdout, stderr),
        "mktemp" => linux::cmd_mktemp(state, stdout, stderr),
        "file" => linux::cmd_file_info(args_raw, state, stdout, stderr),
        "test" => linux::cmd_test(args_raw, state, stdout, stderr),
        "ifconfig" => linux::cmd_passthrough("ipconfig", args_raw, state, stdout, stderr),
        "dig" | "nslookup" | "resolve-dnsname" => linux::cmd_passthrough("nslookup", args_raw, state, stdout, stderr),
        "traceroute" => linux::cmd_passthrough("tracert", args_raw, state, stdout, stderr),
        "irm" | "invoke-restmethod" => ps::cmd_irm(args_raw, state, stdout, stderr),
        "iex" | "invoke-expression" => ps::cmd_iex(args_raw, state, stdin_data, stdout, stderr),
        "icm" | "invoke-command" => ps::cmd_icm(args_raw, state, stdin_data, stdout, stderr),
        "where-object" => ps::cmd_where_object(args_raw, state, stdin_data, stdout, stderr),
        "foreach" | "foreach-object" => ps::cmd_foreach_object(args_raw, state, stdin_data, stdout, stderr),
        "new-guid" => extra::cmd_uuid(args_raw, state, stdout, stderr),
        "convertfrom-json" | "convertto-json" => qol::cmd_json(args_raw, state, stdin_data, stdout, stderr),
        "compare-object" => fs::cmd_fc(args_raw, state, stdout, stderr),
        "diff" => custom::cmd_diff(args_raw, state, stdout, stderr),
        "format-wide" | "fw" => fs::cmd_dir(&format!("/w {}", args_raw), state, stdout, stderr),
        "test-connection" => linux::cmd_passthrough("ping", args_raw, state, stdout, stderr),
        "test-netconnection" | "tnc" => ps::cmd_ps_passthrough("Test-NetConnection", args_raw, state, stdout, stderr),
        "get-timezone" => ps::cmd_ps_passthrough("Get-TimeZone", args_raw, state, stdout, stderr),
        "get-culture" => ps::cmd_ps_passthrough("Get-Culture", args_raw, state, stdout, stderr),
        "get-executionpolicy" => ps::cmd_ps_passthrough("Get-ExecutionPolicy", args_raw, state, stdout, stderr),
        "get-localuser" => ps::cmd_ps_passthrough("Get-LocalUser", args_raw, state, stdout, stderr),
        "get-netipaddress" => ps::cmd_ps_passthrough("Get-NetIPAddress", args_raw, state, stdout, stderr),
        "xargs" => linux::cmd_xargs(args_raw, state, stdin_data, stdout, stderr),
        "source" => linux::cmd_source(args_raw, state, stdout, stderr),
        "printf" => linux::cmd_printf(args_raw, state, stdout, stderr),
        "read" => linux::cmd_read(args_raw, state, stdout, stderr),
        "sha256sum" => linux::cmd_hashsum("SHA256", args_raw, state, stdout, stderr),
        "sha1sum" => linux::cmd_hashsum("SHA1", args_raw, state, stdout, stderr),
        "md5sum" => linux::cmd_hashsum("MD5", args_raw, state, stdout, stderr),
        "comm" => linux::cmd_comm(args_raw, state, stdout, stderr),
        "column" => linux::cmd_column(args_raw, state, stdin_data, stdout, stderr),
        "egrep" | "fgrep" | "rg" => ps::cmd_select_string(args_raw, state, stdin_data, stdout, stderr),
        "pkill" | "killall" => qol::cmd_killp(args_raw, state, stdout, stderr),
        "locate" => qol::cmd_findf(args_raw, state, stdout, stderr),
        "top" => linux::cmd_passthrough("tasklist", args_raw, state, stdout, stderr),
        "tar" => linux::cmd_passthrough("tar", args_raw, state, stdout, stderr),
        "unzip" | "gzip" | "gunzip" => qol::cmd_extract(args_raw, state, stdout, stderr),
        "nano" | "vi" | "vim" | "edit" => linux::cmd_editor(args_raw, state, stdout, stderr),
        "watch" => linux::cmd_watch(args_raw, state, stdout, stderr),
        "chmod" | "chown" | "sync" => 0,
        "groups" => linux::cmd_id(args_raw, state, stdout, stderr),
        "logout" => sys::cmd_exit(args_raw, state, stdout, stderr),
        "env" => sys::cmd_set("", state, stdout, stderr),
        "export" => extra::cmd_export(args_raw, state, stdout, stderr),
        "unset" => extra::cmd_unset(args_raw, state, stdout, stderr),
        "alias" => extra::cmd_alias(args_raw, state, stdout, stderr),
        "unalias" => {
            state.aliases.remove(&args_raw.trim().to_ascii_lowercase());
            0
        }
        "yes" => extra::cmd_yes(args_raw, state, stdout, stderr),
        "true" => 0,
        "false" => 1,
        "open" => extra::cmd_open(args_raw, state, stdout, stderr),
        "size" => extra::cmd_wc_file(args_raw, state, stdout, stderr),

        "convert" => media::cmd_convert("convert", args_raw, state, stdout, stderr),
        "img-convert" | "imgconv" => media::cmd_convert("img-convert", args_raw, state, stdout, stderr),
        "vid-convert" | "vidconv" => media::cmd_convert("vid-convert", args_raw, state, stdout, stderr),
        "aud-convert" | "audconv" => media::cmd_convert("aud-convert", args_raw, state, stdout, stderr),
        "gif2vid" => media::cmd_gif2vid(args_raw, state, stdout, stderr),
        "vid2gif" => media::cmd_vid2gif(args_raw, state, stdout, stderr),
        "extract-audio" => media::cmd_extract_audio(args_raw, state, stdout, stderr),
        "resize-img" => media::cmd_resize_img(args_raw, state, stdout, stderr),
        "trim-media" => media::cmd_trim_media(args_raw, state, stdout, stderr),
        "media-info" => media::cmd_media_info(args_raw, state, stdout, stderr),

        "serve" => custom::cmd_serve(args_raw, state, stdout, stderr),
        "http" => custom::cmd_http(args_raw, state, stdout, stderr),
        "bench" => custom::cmd_bench(args_raw, state, stdout, stderr),
        "countdown" => custom::cmd_countdown(args_raw, state, stdout, stderr),
        "stopwatch" => custom::cmd_stopwatch(args_raw, state, stdout, stderr),
        "tree-size" => custom::cmd_tree_size(args_raw, state, stdout, stderr),
        "dups" => custom::cmd_dups(args_raw, state, stdout, stderr),
        "replace" => custom::cmd_replace(args_raw, state, stdout, stderr),
        "csv" => custom::cmd_csv(args_raw, state, stdin_data, stdout, stderr),
        "slug" => custom::cmd_slug(args_raw, state, stdin_data, stdout, stderr),
        "lorem" => custom::cmd_lorem(args_raw, state, stdout, stderr),
        "cidr" => custom::cmd_cidr(args_raw, state, stdout, stderr),
        "hexview" => custom::cmd_hexview(args_raw, state, stdout, stderr),
        "lines-range" => custom::cmd_lines_range(args_raw, state, stdin_data, stdout, stderr),
        "backup" => custom::cmd_backup(args_raw, state, stdout, stderr),
        "clip-file" => custom::cmd_clip_file(args_raw, state, stdout, stderr),
        "todo" => custom::cmd_todo(args_raw, state, stdout, stderr),
        "colors" => custom::cmd_colors(args_raw, state, stdout, stderr),
        "bookmark" => custom::cmd_bookmark(args_raw, state, stdout, stderr),
        "rename-ext" => custom::cmd_rename_ext(args_raw, state, stdout, stderr),
        "empty-dirs" => custom::cmd_empty_dirs(args_raw, state, stdout, stderr),
        "bigfiles" => custom::cmd_bigfiles(args_raw, state, stdout, stderr),
        "recent" => custom::cmd_recent(args_raw, state, stdout, stderr),
        "split-file" => custom::cmd_split_file(args_raw, state, stdout, stderr),
        "join-files" => custom::cmd_join_files(args_raw, state, stdout, stderr),
        "flatten" => custom::cmd_flatten(args_raw, state, stdout, stderr),
        "count-ext" => custom::cmd_count_ext(args_raw, state, stdout, stderr),
        "json-get" => custom::cmd_json_get(args_raw, state, stdin_data, stdout, stderr),
        "toml2json" => custom::cmd_toml2json(args_raw, state, stdin_data, stdout, stderr),
        "env2json" => custom::cmd_env2json(args_raw, state, stdout, stderr),
        "wrap" => custom::cmd_wrap(args_raw, state, stdin_data, stdout, stderr),
        "indent" => custom::cmd_indent(args_raw, state, stdin_data, stdout, stderr),
        "strip-empty" => custom::cmd_strip_empty(args_raw, state, stdin_data, stdout, stderr),
        "freq" => custom::cmd_freq(args_raw, state, stdin_data, stdout, stderr),
        "diff-words" => custom::cmd_diff_words(args_raw, state, stdout, stderr),
        "template" => custom::cmd_template(args_raw, state, stdout, stderr),
        "case" => custom::cmd_case(args_raw, state, stdin_data, stdout, stderr),
        "jwt" => custom::cmd_jwt(args_raw, state, stdin_data, stdout, stderr),
        "hmac" => custom::cmd_hmac(args_raw, state, stdout, stderr),
        "entropy" => custom::cmd_entropy(args_raw, state, stdin_data, stdout, stderr),
        "urlencode-d" => custom::cmd_urlencode_d(args_raw, state, stdin_data, stdout, stderr),
        "html-esc" => custom::cmd_html_esc(false, args_raw, state, stdin_data, stdout, stderr),
        "html-unesc" => custom::cmd_html_esc(true, args_raw, state, stdin_data, stdout, stderr),
        "semver" => custom::cmd_semver(args_raw, state, stdout, stderr),
        "scratch" => custom::cmd_scratch(args_raw, state, stdout, stderr),
        "cheat" => custom::cmd_cheat(args_raw, state, stdout, stderr),
        "cron-next" => custom::cmd_cron_next(args_raw, state, stdout, stderr),
        "unit" => custom::cmd_unit(args_raw, state, stdout, stderr),
        "matrix" => custom::cmd_matrix(args_raw, state, stdout, stderr),
        "alias-save" => custom::cmd_alias_save(args_raw, state, stdout, stderr),

        "rem" => 0,
        "shift" => flow::cmd_shift(args_raw, state, stdout, stderr),
        "goto" => flow::cmd_goto(args_raw, state, stdout, stderr),
        "call" => flow::cmd_call(args_raw, state, stdout, stderr),
        "if" => flow::cmd_if(args_raw, state, stdout, stderr),
        "for" => flow::cmd_for(args_raw, state, stdout, stderr),
        _ => return None,
    };
    Some(code)
}
