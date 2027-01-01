use std::io::Write;

use crate::state::{drive_letter_of, ShellState};
use crate::win32;

#[cfg(windows)]
fn render_os_logo(no_color: bool) -> Vec<String> {
    render_win11_logo(no_color)
}

#[cfg(not(windows))]
fn read_distro_ids() -> (String, String) {
    let txt = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let mut id = String::new();
    let mut id_like = String::new();
    for line in txt.lines() {
        if let Some(v) = line.strip_prefix("ID=") {
            id = v.trim_matches('"').to_ascii_lowercase();
        } else if let Some(v) = line.strip_prefix("ID_LIKE=") {
            id_like = v.trim_matches('"').to_ascii_lowercase();
        }
    }
    (id, id_like)
}

#[cfg(not(windows))]
fn render_os_logo(no_color: bool) -> Vec<String> {
    let (id, id_like) = read_distro_ids();
    let is = |name: &str| id == name || id_like.split_whitespace().any(|t| t == name);
    let c = |code: &'static str| -> &'static str { if no_color { "" } else { code } };
    let rst = c("\x1b[0m");

    if is("arch") || is("endeavouros") || is("cachyos") {
        let a = c("\x1b[38;2;23;147;209m");
        vec![
            format!("{a}                   -`                 {rst}"),
            format!("{a}                  .o+`                {rst}"),
            format!("{a}                 `ooo/                {rst}"),
            format!("{a}                `+oooo:               {rst}"),
            format!("{a}               `+oooooo:              {rst}"),
            format!("{a}               -+oooooo+:             {rst}"),
            format!("{a}             `/:-:++oooo+:            {rst}"),
            format!("{a}            `/++++/+++++++:           {rst}"),
            format!("{a}           `/++++++++++++++:          {rst}"),
            format!("{a}          `/+++ooooooooooooo/`        {rst}"),
            format!("{a}         ./ooosssso++osssssso+`       {rst}"),
            format!("{a}        .oossssso-````/ossssss+`      {rst}"),
            format!("{a}       -osssssso.      :ssssssso.     {rst}"),
            format!("{a}      :osssssss/        osssso+++.    {rst}"),
            format!("{a}     /ossssssss/        +ssssooo/-    {rst}"),
            format!("{a}   `/ossssso+/:-        -:/+osssso+-  {rst}"),
        ]
    } else if is("ubuntu") {
        let o = c("\x1b[38;2;233;84;32m");
        let w = c("\x1b[1;37m");
        vec![
            format!("{o}            .-/+oossssoo+/-.          {rst}"),
            format!("{o}        `:+ssssssssssssssssss+:`      {rst}"),
            format!("{o}      -+ssssssssssssssssssyyssss+-    {rst}"),
            format!("{o}    .ossssssssssssssssss{w}dMMMNy{o}sssso.  {rst}"),
            format!("{o}   /sssssssssss{w}hdmmNNmmyNMMMMh{o}ssssss/ {rst}"),
            format!("{o}  +sssssssss{w}hm{o}yd{w}MMMMMMMNddddy{o}ssssssss+{rst}"),
            format!("{o} /ssssssss{w}hNMMM{o}yh{w}hyyyyhmNMMMNh{o}ssssssss/{rst}"),
            format!("{o}.ssssssss{w}dMMMNh{o}ssssssssss{w}hNMMMd{o}sssssss{rst}"),
            format!("{o}+ssss{w}hhhyNMMNy{o}ssssssssssss{w}yNMMMy{o}ssssss+{rst}"),
            format!("{o}oss{w}yNMMMNyMMh{o}ssssssssssssss{w}hmmmh{o}sssssso{rst}"),
            format!("{o}oss{w}yNMMMNyMMh{o}sssssssssssssshmmmhsssssso{rst}"),
            format!("{o}+ssss{w}hhhyNMMNy{o}ssssssssssss{w}yNMMMy{o}ssssss+{rst}"),
            format!("{o}.ssssssss{w}dMMMNh{o}ssssssssss{w}hNMMMd{o}sssssss{rst}"),
            format!("{o} /ssssssss{w}hNMMM{o}yh{w}hyyyyhdNMMMNh{o}ssssssss/{rst}"),
            format!("{o}  +sssssssss{w}dm{o}yd{w}MMMMMMMMddddy{o}ssssssss+{rst}"),
            format!("{o}   /sssssssssss{w}hdmNNNNmyNMMMMh{o}ssssss/ {rst}"),
        ]
    } else if is("debian") {
        let r = c("\x1b[38;2;215;10;83m");
        vec![
            format!("{r}       _,met$$$$$gg.                  {rst}"),
            format!("{r}    ,g$$$$$$$$$$$$$$$P.               {rst}"),
            format!("{r}  ,g$$P\"     \"\"\"Y$$.\".                {rst}"),
            format!("{r} ,$$P'              `$$$.             {rst}"),
            format!("{r}',$$P       ,ggs.     `$$b:           {rst}"),
            format!("{r}`d$$'     ,$P\"'   .    $$$            {rst}"),
            format!("{r} $$P      d$'     ,    $$P            {rst}"),
            format!("{r} $$:      $$.   -    ,d$$'            {rst}"),
            format!("{r} $$;      Y$b._   _,d$P'              {rst}"),
            format!("{r} Y$$.    `.`\"Y$$$$P\"'                 {rst}"),
            format!("{r} `$$b      \"-.__                      {rst}"),
            format!("{r}  `Y$$                                {rst}"),
            format!("{r}   `Y$$.                              {rst}"),
            format!("{r}     `$$b.                            {rst}"),
            format!("{r}       `Y$$b.                         {rst}"),
            format!("{r}          `\"Y$b._                     {rst}"),
        ]
    } else if is("fedora") {
        let b = c("\x1b[38;2;60;110;180m");
        let w = c("\x1b[1;37m");
        vec![
            format!("{b}             .',;::::;,'.             {rst}"),
            format!("{b}         .';:cccccccccccc:;,.         {rst}"),
            format!("{b}      .;cccccccccccccccccccccc;.      {rst}"),
            format!("{b}    .:cccccccccccccccccccccccccc:.    {rst}"),
            format!("{b}  .;ccccccccccccc;{w}.:dddl:.{b};ccccccc;.  {rst}"),
            format!("{b} .:ccccccccccccc;{w}OWMKOOXMWd{b};ccccccc:. {rst}"),
            format!("{b}.:ccccccccccccc;{w}KMMc{b};cc;{w}xMMc{b};ccccccc:.{rst}"),
            format!("{b},cccccccccccccc;{w}MMM.{b};cc;{w};WW:{b};cccccccc,{rst}"),
            format!("{b}:cccccccccccccc;{w}MMM.{b};cccccccccccccccc:{rst}"),
            format!("{b}:ccccccc;{w}oxOOOo{b};{w}MMM0OOk.{b};cccccccccccc:{rst}"),
            format!("{b}cccccc;{w}0MMKxdd:{b};{w}MMMkddc.{b};cccccccccccc;{rst}"),
            format!("{b}ccccc;{w}XM0'{b};cccc;{w}MMM.{b};cccccccccccccccc'{rst}"),
            format!("{b}ccccc;{w}MMo{b};ccccc;{w}MMW.{b};ccccccccccccccc; {rst}"),
            format!("{b}ccccc;{w}0MNc.{b}ccc{w}.xMMd{b};ccccccccccccccc;  {rst}"),
            format!("{b}cccccc;{w}dNMWXXXWM0:{b};cccccccccccccc:,   {rst}"),
            format!("{b}cccccccc;{w}.:odl:.{b};cccccccccccccc:,.    {rst}"),
        ]
    } else if is("linuxmint") || is("mint") {
        let g = c("\x1b[38;2;135;207;62m");
        let w = c("\x1b[1;37m");
        vec![
            format!("{w}             ...-:::::-...            {rst}"),
            format!("{w}          .-MMMMMMMMMMMMMMM-.         {rst}"),
            format!("{w}      .-MMMM{g}`..-:::::::-..`{w}MMMM-.     {rst}"),
            format!("{w}    .:MMMM{g}.:MMMMMMMMMMMMMMM:.{w}MMMM:.   {rst}"),
            format!("{w}   -MMM{g}-M---MMMMMMMMMMMMMMMMMMM.{w}MMM-  {rst}"),
            format!("{w} `:MMM{g}:MM`  :MMMM:....::-...-MMMM:{w}MMM`{rst}"),
            format!("{w} :MMM{g}:MMM`  :MM:`  ``    ``  `:MMM:{w}MMM{rst}"),
            format!("{w}.MMM{g}.MMMM`  :MM.  -MM.  .MM-  `MMMM.{w}MM{rst}"),
            format!("{w}:MMM{g}:MMMM`  :MM.  -MM-  .MM:  `MMMM-{w}MM{rst}"),
            format!("{w}:MMM{g}:MMMM`  :MM.  -MM-  .MM:  `MMMM:{w}MM{rst}"),
            format!("{w}:MMM{g}:MMMM`  :MM.  -MM-  .MM:  `MMMM-{w}MM{rst}"),
            format!("{w}.MMM{g}.MMMM`  :MM:--:MM:--:MM:  `MMMM.{w}MM{rst}"),
            format!("{w} :MMM{g}:MMM-  `-MMMMMMMMMMMM-`  -MMM-{w}MMM{rst}"),
            format!("{w}  :MMM{g}:MMM:`                `:MMM:{w}MMM:{rst}"),
            format!("{w}   .MMM{g}.MMMM:--------------:MMMM.{w}MMM. {rst}"),
            format!("{w}     '-MMMM{g}.-MMMMMMMMMMMMMMM-.{w}MMMM-'  {rst}"),
        ]
    } else if is("manjaro") {
        let g = c("\x1b[38;2;53;191;92m");
        vec![
            format!("{g}   ██████████████████  ████████       {rst}"),
            format!("{g}   ██████████████████  ████████       {rst}"),
            format!("{g}   ██████████████████  ████████       {rst}"),
            format!("{g}   ██████████████████  ████████       {rst}"),
            format!("{g}   ████████            ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
            format!("{g}   ████████  ████████  ████████       {rst}"),
        ]
    } else if is("pop") {
        let p = c("\x1b[38;2;72;185;199m");
        vec![
            format!("{p}             /////////////            {rst}"),
            format!("{p}         /////////////////////        {rst}"),
            format!("{p}      ///////*767////////////////     {rst}"),
            format!("{p}    //////7676767676*//////////////   {rst}"),
            format!("{p}   /////76767//7676767//////////////  {rst}"),
            format!("{p}  /////767676///*76767/////////////// {rst}"),
            format!("{p} ///////767676///76767.///7676*///////{rst}"),
            format!("{p}/////////767676//76767///767676///////{rst}"),
            format!("{p}//////////76767676767////76767////////{rst}"),
            format!("{p}///////////76767676//////7676/////////{rst}"),
            format!("{p}////////////,7676,///////767//////////{rst}"),
            format!("{p}/////////////*7676///////76///////////{rst}"),
            format!("{p}///////////////7676////////////////////{rst}"),
            format!("{p} ///////////////7676///767////////////{rst}"),
            format!("{p}  //////////////////////'//////////// {rst}"),
            format!("{p}   //////.7676767676767676767,//////  {rst}"),
        ]
    } else if is("kali") {
        let b = c("\x1b[38;2;54;123;240m");
        vec![
            format!("{b}..............                        {rst}"),
            format!("{b}            ..,;:ccc,.                {rst}"),
            format!("{b}          ......''';lxO.              {rst}"),
            format!("{b}.....''''..........,:ld;              {rst}"),
            format!("{b}           .';;;:::;,,.x,             {rst}"),
            format!("{b}      ..'''.            0Xxoc:,.  ... {rst}"),
            format!("{b}  ....                ,ONkc;,;cokOdc',.{rst}"),
            format!("{b} .                   OMo           ':d{rst}"),
            format!("{b}                    dMc               {rst}"),
            format!("{b}                    0M.               {rst}"),
            format!("{b}                    ;Wd               {rst}"),
            format!("{b}                     ;XO,             {rst}"),
            format!("{b}                       ,d0Odlc;,..    {rst}"),
            format!("{b}                           ..',;:cdOOd{rst}"),
            format!("{b}                                    .:{rst}"),
            format!("{b}                                      {rst}"),
        ]
    } else if is("opensuse") || is("suse") {
        let g = c("\x1b[38;2;115;186;37m");
        vec![
            format!("{g}           .;ldkO0000Okdl;.           {rst}"),
            format!("{g}       .;d00xl:^''''''^:ok00d;.       {rst}"),
            format!("{g}     .d00l'                'o00d.     {rst}"),
            format!("{g}   .d0Kd'  Okxol:;,.          :O0d.   {rst}"),
            format!("{g}  .OKKKK0kOKKKKKKKKKKOxo:,      lKO.  {rst}"),
            format!("{g} ,0KKKKKKKKKKKKKKKK0P^,,,^dx:    ;00, {rst}"),
            format!("{g}.OKKKKKKKKKKKKKKKKc'.oOPPb.'0k.   cKO.{rst}"),
            format!("{g}:KKKKKKKKKKKKKKKKK: kKx..dd lKd   'OK:{rst}"),
            format!("{g}dKKKKKKKKKKKOx0KKKd ^0KKKO' kKKc   dKd{rst}"),
            format!("{g}dKKKKKKKKKKKK;.;oOKx,..^..;kKKK0.  dKd{rst}"),
            format!("{g}:KKKKKKKKKKKK0o;...^cdxxOK0O/^^'  .0K:{rst}"),
            format!("{g} kKKKKKKKKKKKKKKK0x;,,......,;od  lKk {rst}"),
            format!("{g} '0KKKKKKKKKKKKKKKKKKKKK00KKOo^  c00' {rst}"),
            format!("{g}  'kKKKOxddxkOO00000Okxoc;''   .dKk'  {rst}"),
            format!("{g}    l0Ko.                    .c00l'   {rst}"),
            format!("{g}     'l0Kk:.              .;xK0l'     {rst}"),
        ]
    } else if is("alpine") {
        let b = c("\x1b[38;2;13;89;127m");
        vec![
            format!("{b}       .hddddddddddddddddddddddh.     {rst}"),
            format!("{b}      :dddddddddddddddddddddddddd:    {rst}"),
            format!("{b}     /dddddddddddddddddddddddddddd/   {rst}"),
            format!("{b}    +dddddddddddddddddddddddddddddd+  {rst}"),
            format!("{b}  `sdddddddddddddddddddddddddddddddds`{rst}"),
            format!("{b} `ydddddddddddd++hdddddddddddddddddddy{rst}"),
            format!("{b}.hddddddddddd+`  `+ddddh:-sddddddddddh{rst}"),
            format!("{b}hdddddddddd+`      `+y:    .sddddddddh{rst}"),
            format!("{b}ddddddddh+`   `//`   `.`     -sddddddd{rst}"),
            format!("{b}ddddddh+`   `/hddh/`   `:s-    -sddddd{rst}"),
            format!("{b}ddddh+`   `/+/dddddh/`   `+s-    -sddd{rst}"),
            format!("{b}ddd+`   `/o` :dddddddh/`   `oy-    .y/{rst}"),
            format!("{b}hdddyo+ohdd+`dddddddddhhoydd+os+yo+yhh{rst}"),
            format!("{b}.hddddddddddddddddddddddddddddddddddh.{rst}"),
            format!("{b} `yddddddddddddddddddddddddddddddddy` {rst}"),
            format!("{b}   +dddddddddddddddddddddddddddddd+   {rst}"),
        ]
    } else if is("nixos") {
        let b = c("\x1b[38;2;126;186;228m");
        let d = c("\x1b[38;2;82;119;195m");
        vec![
            format!("{d}          ▗▄▄▄       {b}▗▄▄▄▄    ▄▄▄▖    {rst}"),
            format!("{d}          ▜███▙       {b}▜███▙  ▟███▛    {rst}"),
            format!("{d}           ▜███▙       {b}▜███▙▟███▛     {rst}"),
            format!("{d}            ▜███▙       {b}▜██████▛      {rst}"),
            format!("{b}     ▟█████████████████▙ {d}▜████▛     ▟▙{rst}"),
            format!("{b}    ▟███████████████████▙ {d}▜███▙    ▟██{rst}"),
            format!("{d}           ▄▄▄▄▖           ▜███▙  ▟███{rst}"),
            format!("{d}          ▟███▛             ▜██▛ ▟████{rst}"),
            format!("{d}         ▟███▛               ▜▛ ▟█████{rst}"),
            format!("{d}▟███████████▛                  ▟██████{rst}"),
            format!("{d}▜██████████▛                  ▟██████▛{rst}"),
            format!("{b}         ▟███▙     ▟███▙     ▟███▛    {rst}"),
            format!("{b}        ▟██████▙  ▟██████▙  ▟███▛     {rst}"),
            format!("{b}       ▟███▛▜███▙▟███▛▜███▙▟███▛      {rst}"),
            format!("{b}      ▟███▛  ▜██████▛  ▜██████▛       {rst}"),
            format!("{b}      ▝▀▀▀    ▝▀▀▀▀▀    ▝▀▀▀▀▀        {rst}"),
        ]
    } else if is("centos") || is("rhel") || is("rocky") || is("almalinux") {
        let g = c("\x1b[38;2;16;185;129m");
        vec![
            format!("{g}              ..-::::..               {rst}"),
            format!("{g}          .-:::::::::::::-.           {rst}"),
            format!("{g}        .::::'       '::::.           {rst}"),
            format!("{g}       .:::'    ###    ':::.          {rst}"),
            format!("{g}      .::'     #####     '::.         {rst}"),
            format!("{g}     .::'     ### ###     '::.        {rst}"),
            format!("{g}     :::     ###   ###     :::        {rst}"),
            format!("{g}     :::    ###     ###    :::        {rst}"),
            format!("{g}     :::   ###       ###   :::        {rst}"),
            format!("{g}     '::. ###         ### .::'        {rst}"),
            format!("{g}      '::###           ###::'         {rst}"),
            format!("{g}       '###             ###'          {rst}"),
            format!("{g}        '::::.       .::::'           {rst}"),
            format!("{g}          '-:::::::::::::-'           {rst}"),
            format!("{g}              ''::::''                {rst}"),
            format!("{g}                                      {rst}"),
        ]
    } else {
        let y = c("\x1b[38;2;252;198;36m");
        let w = c("\x1b[1;37m");
        vec![
            format!("{w}                 .---.                {rst}"),
            format!("{w}                /     \\               {rst}"),
            format!("{w}                \\.@-@./               {rst}"),
            format!("{w}                /`\\_/\\`               {rst}"),
            format!("{w}               //  _  \\\\              {rst}"),
            format!("{w}              | \\     )|_             {rst}"),
            format!("{y}             /`\\_`>  <_/ \\            {rst}"),
            format!("{y}             \\__/'---'\\__/            {rst}"),
            format!("{w}                                      {rst}"),
            format!("{w}               L I N U X              {rst}"),
            format!("{w}                                      {rst}"),
            format!("{w}                                      {rst}"),
            format!("{w}                                      {rst}"),
            format!("{w}                                      {rst}"),
            format!("{w}                                      {rst}"),
            format!("{w}                                      {rst}"),
        ]
    }
}

fn render_win11_logo(no_color: bool) -> Vec<String> {
    let t = if no_color { "" } else { "\x1b[38;2;56;168;255m" };
    let b = if no_color { "" } else { "\x1b[38;2;0;120;212m" };
    let rst = if no_color { "" } else { "\x1b[0m" };
    vec![
        "                                     ".to_string(),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        format!("    {t}################  ################{rst}"),
        "                                     ".to_string(),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
        format!("    {b}################  ################{rst}"),
    ]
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

    let user = state
        .get_env("USERNAME")
        .or_else(|| state.get_env("USER"))
        .unwrap_or_else(|| "user".into());
    let host = win32::computer_name();
    let (edition, display_ver, build) = win32::os_info();
    let (cpu_name, cores, arch) = win32::cpu_info();
    let up = fmt_uptime(win32::uptime_secs());
    let (cols, rows) = win32::console_size();
    let cp = win32::get_output_cp();

    let os_line = if cfg!(windows) {
        if display_ver.is_empty() {
            format!("{} {}", edition, arch)
        } else {
            format!("{} {} {}", edition, display_ver, arch)
        }
    } else {
        format!("{} {}", edition, arch)
    };

    let mem_line = match win32::memory_info() {
        Some((used, total, pct)) => format!("{} / {} ({}%)", fmt_gib(used), fmt_gib(total), pct),
        None => "Unknown".to_string(),
    };

    let drive = drive_letter_of(&state.cwd).unwrap_or('C');
    let disk_label = if cfg!(windows) {
        format!("Disk ({}:):", drive)
    } else {
        "Disk (/):".to_string()
    };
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
        .or_else(|| state.get_env("TERM"))
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "Windows Console".to_string()
            } else {
                "Terminal".to_string()
            }
        });

    let title_len = user.len() + 1 + host.len();
    let sep = "-".repeat(title_len);
    let logo_lines = render_os_logo(no_color);
    let build_label = if cfg!(windows) { "Build:" } else { "Kernel:" };

    let mut info: Vec<String> = vec![
        format!("{}{}@{}{}", c_title, user, host, c_rst),
        format!("{}{}{}", c_dim, sep, c_rst),
        format!("{}OS:{} {}", c_key, c_rst, os_line),
        format!("{}{}{} {}", c_key, build_label, c_rst, build),
        format!("{}Host:{} {}", c_key, c_rst, host),
        format!("{}Uptime:{} {}", c_key, c_rst, up),
        format!("{}Shell:{} TermiFast {}", c_key, c_rst, env!("CARGO_PKG_VERSION")),
        format!("{}Terminal:{} {}", c_key, c_rst, term_name),
        format!("{}Console:{} {}x{} (CP {})", c_key, c_rst, cols, rows, cp),
        format!("{}CPU:{} {} ({} cores)", c_key, c_rst, cpu_name, cores),
        format!("{}Memory:{} {}", c_key, c_rst, mem_line),
        format!("{}{}{} {}", c_key, disk_label, c_rst, disk_line),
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
