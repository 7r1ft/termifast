(function () {
  var BUILTINS = [
    "help", "dir", "ls", "cd", "chdir", "sl", "pwd", "md", "mkdir", "mkcd", "rd", "rmdir",
    "touch", "type", "cat", "echo", "del", "rm", "ren", "rename", "copy", "cp", "move", "mv",
    "tree", "find", "grep", "egrep", "fgrep", "rg", "sort", "uniq", "head", "tail", "wc",
    "sed", "awk", "cut", "tr", "nl", "tac", "fold", "expand", "unexpand", "shuf",
    "upper", "lower", "trim", "squeeze", "titlecase", "dedup", "lines", "words", "chars",
    "rev", "rot13", "morse", "urlencode", "hex", "unhex", "bin", "oct", "chr", "charcode",
    "base64", "uuid", "guid", "new-guid", "fnv1a", "crc32", "seq", "calc", "math",
    "isprime", "factor", "fib", "gcd", "lcm", "sum", "avg", "coin", "dice", "rng", "pwgen",
    "epoch", "timestamp", "fromepoch", "cal", "date", "time", "uname", "nproc", "arch",
    "id", "free", "lscpu", "stat", "basename", "dirname", "file", "test", "printf", "xargs",
    "json", "convertfrom-json", "convertto-json", "box", "banner", "repeat", "fortune",
    "fetch", "neofetch", "ver", "whoami", "hostname", "color", "settings", "config",
    "properties", "props", "clear-autocomplete", "clearac", "updater", "note", "hist",
    "sizes", "du", "df", "yes", "true", "false", "iex", "test-path", "select-string",
    "select-object", "measure-object", "get-random", "get-host", "qr", "cls", "clear", "reset",
    "..", "...", "...."
  ];

  var NO_GUESS = {
    echo: true, cd: true, chdir: true, sl: true, mkdir: true, md: true,
    notepad: true, cat: true, type: true, calc: true, math: true, touch: true
  };

  var SUBCMDS = {
    settings: ["list", "get", "set", "reset", "path"],
    properties: ["list", "get", "set", "reset"],
    color: ["0A", "0B", "0C", "0E", "0F", "reset", "/?"],
    dir: ["/b", "/w", "/s", "/a"],
    ls: ["-Name", "-Force", "-Recurse"],
    fetch: ["--color", "--no-color"],
    base64: ["-d"],
    tree: ["/f", "/a"]
  };

  var COLOR_HEX = {
    "0": "#0a0a0a", "1": "#3b82f6", "2": "#22c55e", "3": "#06b6d4",
    "4": "#ef4444", "5": "#a855f7", "6": "#eab308", "7": "#d4d4d4",
    "8": "#737373", "9": "#60a5fa", "a": "#4ade80", "b": "#22d3ee",
    "c": "#f87171", "d": "#c084fc", "e": "#fde047", "f": "#ffffff"
  };

  function createInitialFS() {
    return {
      "C:\\": { type: "dir" },
      "C:\\Users": { type: "dir" },
      "C:\\Users\\demo": { type: "dir" },
      "C:\\Users\\demo\\AppData": { type: "dir" },
      "C:\\Users\\demo\\AppData\\Local": { type: "dir" },
      "C:\\Users\\demo\\AppData\\Local\\TermiFast": { type: "dir" },
      "C:\\Users\\demo\\AppData\\Local\\TermiFast\\settings.cfg": {
        type: "file",
        content: "prompt=$P$G\nautosuggest=true\ndir_color=blue\nconsole_color=default\n"
      },
      "C:\\Users\\demo\\README.txt": {
        type: "file",
        content: "Welcome to TermiFast v0.3.0 Trybox.\nEverything runs in browser memory.\nTry: dir, dir/s, qr termifast, color 0A, properties, settings set dir_color green, calc (2+3)^2, fetch\n"
      },
      "C:\\Users\\demo\\data.json": {
        type: "file",
        content: "{\"name\":\"termifast\",\"version\":\"0.3.0\",\"crates\":0,\"license\":\"MIT\"}"
      },
      "C:\\Users\\demo\\projects": { type: "dir" },
      "C:\\Users\\demo\\projects\\hello.cmd": {
        type: "file",
        content: "@echo off\necho Hello from TermiFast!\n"
      },
      "C:\\Users\\demo\\projects\\notes.txt": {
        type: "file",
        content: "line one\nalpha item\nbeta item\nalpha duplicate\n"
      },
      "C:\\Users\\demo\\bin": { type: "dir" }
    };
  }

  var fs = createInitialFS();
  var cwd = "C:\\Users\\demo";
  var history = [];
  var histIdx = -1;
  var notes = [];
  var env = {
    USERPROFILE: "C:\\Users\\demo",
    LOCALAPPDATA: "C:\\Users\\demo\\AppData\\Local",
    USERNAME: "demo",
    COMPUTERNAME: "DEMO-PC"
  };
  var settings = {
    prompt: "$P$G",
    autosuggest: true,
    dir_color: "blue",
    console_color: "default"
  };

  var shellEl = document.querySelector(".terminal-shell");
  var outputEl = document.getElementById("term-output");
  var formEl = document.getElementById("term-form");
  var inputEl = document.getElementById("term-input");
  var promptEl = document.getElementById("term-prompt");
  var ghostEl = document.getElementById("term-ghost");
  var treeEl = document.getElementById("fs-tree");
  var fsCountEl = document.getElementById("fs-count");
  var clearBtn = document.getElementById("btn-clear");
  var resetBtn = document.getElementById("btn-reset-fs");
  var titleCwdEl = document.getElementById("ide-title-cwd");
  var toggleSidebarBtn = document.getElementById("btn-toggle-sidebar");
  var ideBodyEl = document.querySelector(".ide-body");
  var editorEl = document.getElementById("ide-editor");
  var gutterEl = document.getElementById("ide-editor-gutter");
  var editorTabLabelEl = document.getElementById("editor-tab-label");
  var statusFileEl = document.getElementById("ide-status-file");
  var statusSaveEl = document.getElementById("ide-status-save");
  var activeFile = "C:\\Users\\demo\\README.txt";

  function updateGutter() {
    if (!gutterEl || !editorEl) return;
    var count = editorEl.value.split("\n").length;
    var nums = [];
    for (var i = 1; i <= count; i++) nums.push(i);
    gutterEl.textContent = nums.join("\n");
  }

  function openFileInEditor(pathKey) {
    var k = findKeyCI(pathKey);
    if (!k || !fs[k] || fs[k].type !== "file" || !editorEl) return;
    activeFile = k;
    editorEl.value = fs[k].content;
    if (editorTabLabelEl) editorTabLabelEl.textContent = baseName(k);
    if (statusFileEl) statusFileEl.textContent = baseName(k);
    if (statusSaveEl) statusSaveEl.textContent = "Saved";
    updateGutter();
  }

  if (editorEl) {
    editorEl.addEventListener("input", function () {
      if (activeFile && fs[activeFile] && fs[activeFile].type === "file") {
        fs[activeFile].content = editorEl.value;
        if (statusSaveEl) statusSaveEl.textContent = "Saved (mem)";
      }
      updateGutter();
    });
    editorEl.addEventListener("scroll", function () {
      if (gutterEl) gutterEl.scrollTop = editorEl.scrollTop;
    });
  }

  if (toggleSidebarBtn && ideBodyEl) {
    toggleSidebarBtn.addEventListener("click", function () {
      ideBodyEl.classList.toggle("sidebar-hidden");
    });
  }

  var actBtns = [
    { btn: document.getElementById("act-explorer"), pane: document.getElementById("sidebar-explorer-pane"), title: "EXPLORER" },
    { btn: document.getElementById("act-cmds"), pane: document.getElementById("sidebar-cmds-pane"), title: "COMMANDS" },
    { btn: document.getElementById("act-props"), pane: document.getElementById("sidebar-props-pane"), title: "PROPERTIES" }
  ];
  var sidebarHeadingEl = document.getElementById("sidebar-heading");
  actBtns.forEach(function (item) {
    if (!item.btn) return;
    item.btn.addEventListener("click", function () {
      if (ideBodyEl) ideBodyEl.classList.remove("sidebar-hidden");
      actBtns.forEach(function (other) {
        if (other.btn) other.btn.classList.toggle("is-active", other === item);
        if (other.pane) other.pane.hidden = other !== item;
      });
      if (sidebarHeadingEl) sidebarHeadingEl.textContent = item.title;
    });
  });

  function applyConsoleColor(spec) {
    var s = (spec || "").trim().toLowerCase();
    if (!s || s === "default" || s === "reset") {
      settings.console_color = "default";
      shellEl.style.background = "#0a0a0a";
      outputEl.style.color = "#f5f5f5";
      inputEl.style.color = "#ffffff";
      return true;
    }
    var bg = "0", fg = "f";
    if (s.length === 1 && COLOR_HEX[s]) {
      fg = s;
    } else if (s.length === 2 && COLOR_HEX[s[0]] && COLOR_HEX[s[1]] && s[0] !== s[1]) {
      bg = s[0]; fg = s[1];
    } else {
      return false;
    }
    settings.console_color = (bg + fg).toUpperCase();
    shellEl.style.background = COLOR_HEX[bg];
    outputEl.style.color = COLOR_HEX[fg];
    inputEl.style.color = COLOR_HEX[fg];
    return true;
  }

  function normPath(p) {
    var s = p.replace(/\//g, "\\").trim().replace(/^"+|"+$/g, "");
    if (!s) return cwd;
    var parts;
    if (/^[a-zA-Z]:/.test(s)) {
      var drive = s.slice(0, 2).toUpperCase();
      var rest = s.slice(2).split("\\").filter(Boolean);
      parts = [drive];
      for (var i = 0; i < rest.length; i++) {
        if (rest[i] === ".") continue;
        if (rest[i] === "..") { if (parts.length > 1) parts.pop(); }
        else parts.push(rest[i]);
      }
      return parts.length === 1 ? parts[0] + "\\" : parts.join("\\");
    }
    var base = cwd === "C:\\" ? ["C:"] : cwd.split("\\");
    var rel = s.split("\\").filter(Boolean);
    for (var j = 0; j < rel.length; j++) {
      if (rel[j] === ".") continue;
      if (rel[j] === "..") { if (base.length > 1) base.pop(); }
      else base.push(rel[j]);
    }
    return base.length === 1 ? base[0] + "\\" : base.join("\\");
  }

  function findKeyCI(target) {
    var low = target.toLowerCase();
    var keys = Object.keys(fs);
    for (var i = 0; i < keys.length; i++) {
      if (keys[i].toLowerCase() === low) return keys[i];
    }
    return null;
  }

  function parentOf(p) {
    if (p === "C:\\") return "C:\\";
    var idx = p.lastIndexOf("\\");
    return idx <= 2 ? "C:\\" : p.slice(0, idx);
  }

  function baseName(p) {
    if (p === "C:\\") return "C:\\";
    var idx = p.lastIndexOf("\\");
    return idx === -1 ? p : p.slice(idx + 1);
  }

  function childrenOf(dir) {
    var nd = dir.toLowerCase();
    var prefix = dir === "C:\\" ? "c:\\" : nd + "\\";
    var out = [];
    Object.keys(fs).forEach(function (k) {
      var kl = k.toLowerCase();
      if (kl === nd || !kl.startsWith(prefix)) return;
      if (k.slice(prefix.length).indexOf("\\") === -1) out.push(k);
    });
    out.sort(function (a, b) {
      if (fs[a].type !== fs[b].type) return fs[a].type === "dir" ? -1 : 1;
      return a.toLowerCase().localeCompare(b.toLowerCase());
    });
    return out;
  }

  function print(text, cls, colorOverride) {
    var p = document.createElement("div");
    p.className = "term-line" + (cls ? " " + cls : "");
    if (colorOverride) p.style.color = colorOverride;
    p.textContent = text;
    outputEl.appendChild(p);
    outputEl.scrollTop = outputEl.scrollHeight;
  }

  function printPromptEcho(cmdText) {
    var p = document.createElement("div");
    p.className = "term-line prompt-echo";
    var span = document.createElement("span");
    span.className = "p";
    span.textContent = (settings.prompt === "$N$G" ? "C:>" : cwd + ">");
    p.appendChild(span);
    p.appendChild(document.createTextNode(cmdText));
    outputEl.appendChild(p);
    outputEl.scrollTop = outputEl.scrollHeight;
  }

  function updatePrompt() {
    promptEl.textContent = settings.prompt === "$N$G" ? "C:>" : cwd + ">";
    if (titleCwdEl) titleCwdEl.textContent = cwd;
  }

  function renderTree() {
    var keys = Object.keys(fs).sort(function (a, b) {
      return a.toLowerCase().localeCompare(b.toLowerCase());
    });
    treeEl.innerHTML = "";
    fsCountEl.textContent = keys.length + " items";
    keys.forEach(function (k) {
      var node = fs[k];
      var depth = k === "C:\\" ? 0 : k.split("\\").length - 1;
      var li = document.createElement("li");
      var btn = document.createElement("button");
      btn.type = "button";
      btn.style.paddingLeft = (0.5 + depth * 0.65) + "rem";
      if (k.toLowerCase() === cwd.toLowerCase()) btn.className = "is-cwd";
      var label = k === "C:\\" ? "C:\\" : baseName(k) + (node.type === "dir" ? "\\" : "");
      btn.textContent = (node.type === "dir" ? "[D] " : "    ") + label;
      btn.addEventListener("click", function () {
        if (node.type === "dir") {
          runLine('cd "' + k + '"');
          inputEl.focus();
        } else {
          openFileInEditor(k);
        }
      });
      li.appendChild(btn);
      treeEl.appendChild(li);
    });
  }

  function evalPemdas(expr) {
    var s = expr.replace(/\s+/g, "");
    var pos = 0;
    function parseAdd() {
      var left = parseMul();
      while (pos < s.length && (s[pos] === "+" || s[pos] === "-")) {
        var op = s[pos++];
        var right = parseMul();
        left = op === "+" ? left + right : left - right;
      }
      return left;
    }
    function parseMul() {
      var left = parsePow();
      while (pos < s.length) {
        if (s[pos] === "*" && s[pos + 1] !== "*") { pos++; left *= parsePow(); }
        else if (s[pos] === "/") { pos++; var d = parsePow(); if (d === 0) throw new Error("division by zero"); left /= d; }
        else if (s[pos] === "%") { pos++; left %= parsePow(); }
        else if (s[pos] === "(") { left *= parsePow(); }
        else break;
      }
      return left;
    }
    function parsePow() {
      var base = parseUnary();
      if (s[pos] === "^") { pos++; return Math.pow(base, parsePow()); }
      if (s[pos] === "*" && s[pos + 1] === "*") { pos += 2; return Math.pow(base, parsePow()); }
      return base;
    }
    function parseUnary() {
      if (s[pos] === "+") { pos++; return parseUnary(); }
      if (s[pos] === "-") { pos++; return -parseUnary(); }
      return parsePrimary();
    }
    function parsePrimary() {
      if (s[pos] === "(") {
        pos++;
        var v = parseAdd();
        if (s[pos] !== ")") throw new Error("missing ')'");
        pos++;
        return v;
      }
      var m = s.slice(pos).match(/^[0-9]*\.?[0-9]+/);
      if (m) { pos += m[0].length; return parseFloat(m[0]); }
      throw new Error("invalid expression");
    }
    var val = parseAdd();
    if (pos < s.length) throw new Error("unexpected token: " + s.slice(pos));
    return Math.abs(val - Math.round(val)) < 1e-12 ? String(Math.round(val)) : String(Number(val.toFixed(10)));
  }

  function makeUuid() {
    return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, function (c) {
      var r = Math.random() * 16 | 0;
      return (c === "x" ? r : (r & 0x3 | 0x8)).toString(16);
    });
  }

  function dirColorCss() {
    var d = (settings.dir_color || "blue").toLowerCase();
    if (d === "default" || d === "none" || d === "off" || d === "reset") return null;
    var map = { blue: "#60a5fa", cyan: "#22d3ee", green: "#4ade80", yellow: "#fde047", red: "#f87171", magenta: "#c084fc", white: "#ffffff", gray: "#a3a3a3" };
    return map[d] || "#60a5fa";
  }

  function execSingle(raw, stdinText) {
    var s = raw.trim();
    if (!s) return { out: "", err: "" };

    var redirMatch = s.match(/^(.*?)\s*(>>|>)\s*"?([^"]+)"?$/);
    var redir = null;
    if (redirMatch && !/^echo\s*$/i.test(redirMatch[1])) {
      s = redirMatch[1].trim();
      redir = { mode: redirMatch[2], target: redirMatch[3].trim() };
    }

    var sp = s.indexOf(" ");
    var headTok = sp === -1 ? s : s.slice(0, sp);
    var tailArgs = sp === -1 ? "" : s.slice(sp + 1).trim();
    var slashAttach = headTok.match(/^(dir|ls|cd|chdir|tree|color|del|rd|type|find|help)(\/.*)$/i);
    var cmd = slashAttach ? slashAttach[1].toLowerCase() : headTok.toLowerCase();
    var args = slashAttach ? (slashAttach[2] + (tailArgs ? " " + tailArgs : "")) : tailArgs;
    var out = "";
    var err = "";

    function finish() {
      if (redir && !err) {
        var dest = normPath(redir.target);
        var key = findKeyCI(dest) || dest;
        if (fs[key] && fs[key].type === "dir") return { out: "", err: "Cannot redirect to a directory." };
        var payload = out + (out && !out.endsWith("\n") ? "\n" : "");
        if (redir.mode === ">>" && fs[key]) fs[key].content += payload;
        else {
          if (!findKeyCI(parentOf(key))) return { out: "", err: "The system cannot find the path specified." };
          fs[key] = { type: "file", content: payload };
        }
        renderTree();
        return { out: "", err: "" };
      }
      return { out: out, err: err };
    }

    if (cmd === "cls" || cmd === "clear" || cmd === "reset") { outputEl.innerHTML = ""; return { out: "", err: "" }; }
    if (cmd === "true") return { out: "", err: "" };
    if (cmd === "false") return { out: "", err: "" };
    if (cmd === "help") {
      out = [
        "TermiFast v0.3.0 Browser Trybox",
        "Files:    dir [/s|/w|/b], ls, cd [%1|%2], .., ..., ...., pwd, md/mkdir, mkcd, rd/rmdir, touch, type/cat, del/rm, copy/cp, move/mv, tree, stat, sizes/du, df, file",
        "Text:     echo (>/>>), find/grep/egrep/fgrep/rg, sort, uniq, head, tail, wc, sed, awk, cut, tr, nl, tac, fold, shuf, upper, lower, trim, squeeze, titlecase, dedup, lines, words, chars, rev, rot13, morse, urlencode, hex, unhex, base64 [-d], json, box, banner, qr",
        "Math:     calc/math (PEMDAS), seq, isprime, factor, fib, gcd, lcm, sum, avg, bin, oct, chr, coin, dice, rng, pwgen, uuid/new-guid",
        "System:   fetch/neofetch, ver, uname, nproc, arch, id, free, lscpu, date, time, cal, epoch, fromepoch, whoami, hostname, fortune, yes",
        "Settings: color [0A|reset|/?], properties, settings [list|get|set|reset], clear-autocomplete, updater, note, hist, iex, xargs, printf"
      ].join("\n");
      return finish();
    }
    if (cmd === "color") {
      if (args === "/?") {
        out = "COLOR [attr]  (0=Black 1=Blue 2=Green 3=Aqua 4=Red 5=Purple 6=Yellow 7=White 8=Gray 9=LBlue A=LGreen B=LAqua C=LRed D=LPurple E=LYellow F=BrightWhite)\nExample: color 0A   or   color reset";
      } else if (!applyConsoleColor(args)) {
        err = "Invalid color attribute. Use color /? for help.";
      }
      return finish();
    }
    if (cmd === "properties" || cmd === "props") {
      if (args) return execSingle("settings " + args, stdinText);
      out = [
        "+------------------------------------------+",
        "| TermiFast Properties  (v0.3.0)           |",
        "+------------------------------------------+",
        "  Working Dir     " + cwd,
        "  Prompt          " + settings.prompt,
        "  Console Color   " + settings.console_color,
        "  Dir Color       " + settings.dir_color + " (blue|default|cyan|green|...)",
        "  Autosuggest     " + settings.autosuggest,
        "+------------------------------------------+",
        "Edit with: settings set <key> <value>"
      ].join("\n");
      return finish();
    }
    if (cmd === "settings" || cmd === "config") {
      var stoks = args.split(/\s+/).filter(Boolean);
      if (!stoks.length || stoks[0] === "list") {
        out = "prompt         " + settings.prompt + "\nautosuggest    " + settings.autosuggest + "\nconsole_color  " + settings.console_color + "\ndir_color      " + settings.dir_color;
      } else if (stoks[0] === "get" && stoks[1]) {
        out = settings[stoks[1]] !== undefined ? String(settings[stoks[1]]) : "";
        if (!out) err = "Unknown setting: " + stoks[1];
      } else if (stoks[0] === "set" && stoks.length >= 3) {
        var k = stoks[1].toLowerCase();
        var v = stoks.slice(2).join(" ");
        if (k === "autosuggest") settings.autosuggest = (v === "on" || v === "true");
        else if (k === "prompt") { settings.prompt = v; updatePrompt(); }
        else if (k === "dir_color") settings.dir_color = v.toLowerCase();
        else if (k === "console_color") { if (!applyConsoleColor(v)) err = "Invalid console_color."; }
        else err = "Unknown setting: " + k;
        if (!err) out = "Saved: " + k + " = " + v;
      } else if (stoks[0] === "reset") {
        settings = { prompt: "$P$G", autosuggest: true, dir_color: "blue", console_color: "default" };
        applyConsoleColor("default");
        updatePrompt();
        out = "Settings reset to defaults.";
      } else if (stoks[0] === "path") {
        out = "C:\\Users\\demo\\AppData\\Local\\TermiFast\\settings.cfg";
      } else {
        err = "Usage: settings [list | get <key> | set <key> <val> | reset | path]";
      }
      return finish();
    }
    if (cmd === "echo") { out = args === "." ? "" : args; return finish(); }
    if (cmd === "printf") { out = args.replace(/^["']|["']$/g, "").replace(/\\n/g, "\n").replace(/\\t/g, "\t"); return finish(); }
    if (cmd === "pwd") { out = cwd; return finish(); }
    if (cmd === ".." || cmd === "..." || cmd === "....") {
      var lv = cmd.length - 1;
      for (var li = 0; li < lv; li++) cwd = parentOf(cwd);
      updatePrompt(); renderTree(); return finish();
    }
    if (cmd === "cd" || cmd === "chdir" || cmd === "sl") {
      if (!args) { out = cwd; return finish(); }
      var clean = args.replace(/^\/d\s+/i, "").trim().replace(/^"+|"+$/g, "");
      if (clean === "%1" || clean.indexOf("%1\\") === 0 || clean.indexOf("%1/") === 0) {
        clean = env.USERPROFILE + (clean.length > 2 ? "\\" + clean.slice(3).replace(/\//g, "\\") : "");
      } else if (clean === "%2" || clean.indexOf("%2\\") === 0 || clean.indexOf("%2/") === 0) {
        clean = env.LOCALAPPDATA + "\\TermiFast" + (clean.length > 2 ? "\\" + clean.slice(3).replace(/\//g, "\\") : "");
      }
      var key = findKeyCI(normPath(clean));
      if (!key || fs[key].type !== "dir") err = "The system cannot find the path specified.";
      else { cwd = key; updatePrompt(); renderTree(); }
      return finish();
    }
    if (cmd === "dir" || cmd === "ls") {
      var bare = /\/b|-name/i.test(args);
      var wide = /\/w/i.test(args);
      var recurse = /\/s|-recurse/i.test(args);
      var tArg = args.replace(/(\/b|\/w|\/s|\/a|-Name|-Force|-Recurse)/gi, "").trim();
      var ld = tArg ? (findKeyCI(normPath(tArg)) || normPath(tArg)) : cwd;
      if (!fs[ld] || fs[ld].type !== "dir") { err = "File Not Found"; return finish(); }
      var allDirs = [ld];
      if (recurse) {
        var rpf = ld === "C:\\" ? "c:\\" : ld.toLowerCase() + "\\";
        Object.keys(fs).sort(function (a, b) { return a.toLowerCase().localeCompare(b.toLowerCase()); }).forEach(function (k) {
          if (fs[k].type === "dir" && k.toLowerCase().startsWith(rpf)) allDirs.push(k);
        });
      }
      if (bare) {
        var bLines = [];
        allDirs.forEach(function (d) {
          childrenOf(d).forEach(function (k) { bLines.push(recurse ? k : baseName(k)); });
        });
        out = bLines.join("\n");
        return finish();
      }
      if (!redir) {
        var dcol = dirColorCss();
        var grandF = 0, grandD = 0, grandB = 0;
        allDirs.forEach(function (d) {
          var kids = childrenOf(d);
          print(" Directory of " + d + "\n");
          if (wide) {
            var names = kids.map(function (k) { return fs[k].type === "dir" ? "[" + baseName(k) + "]" : baseName(k); });
            print("  " + names.join("   "));
            kids.forEach(function (k) {
              if (fs[k].type === "dir") grandD++;
              else { grandF++; grandB += fs[k].content.length; }
            });
          } else {
            var fc = 0, dc = 0, tb = 0;
            kids.forEach(function (k) {
              if (fs[k].type === "dir") {
                dc++; grandD++;
                print("  <DIR>           " + baseName(k), "", dcol);
              } else {
                fc++; grandF++; tb += fs[k].content.length; grandB += fs[k].content.length;
                print("  " + String(fs[k].content.length).padStart(14) + "  " + baseName(k));
              }
            });
            print("  " + fc + " File(s)  " + tb + " bytes,  " + dc + " Dir(s)\n");
          }
        });
        if (recurse) {
          print("     Total Files Listed:\n  " + grandF + " File(s)  " + grandB + " bytes,  " + grandD + " Dir(s)");
        }
        return { out: "", err: "" };
      }
      var rOut = [];
      allDirs.forEach(function (d) {
        childrenOf(d).forEach(function (k) { rOut.push(recurse ? k : baseName(k)); });
      });
      out = rOut.join("\n");
      return finish();
    }
    if (cmd === "tree") {
      var lt = [cwd];
      (function walk(dir, pfx) {
        var ks = childrenOf(dir);
        ks.forEach(function (k, idx) {
          var last = idx === ks.length - 1;
          lt.push(pfx + (last ? "\\---" : "+---") + baseName(k));
          if (fs[k].type === "dir") walk(k, pfx + (last ? "    " : "|   "));
        });
      })(cwd, "");
      out = lt.join("\n"); return finish();
    }
    if (cmd === "md" || cmd === "mkdir" || cmd === "mkcd") {
      if (!args) { err = "The syntax of the command is incorrect."; return finish(); }
      var np = normPath(args);
      if (!findKeyCI(np)) {
        var ch = np.split("\\").filter(Boolean);
        var cur = ch[0];
        for (var i = 1; i < ch.length; i++) {
          cur += "\\" + ch[i];
          if (!findKeyCI(cur)) fs[cur] = { type: "dir" };
        }
      }
      if (cmd === "mkcd") { cwd = findKeyCI(np) || np; updatePrompt(); }
      renderTree(); return finish();
    }
    if (cmd === "touch") {
      if (!args) { err = "touch: missing file operand"; return finish(); }
      var fp = normPath(args);
      var fk = findKeyCI(fp) || fp;
      if (!fs[fk]) fs[fk] = { type: "file", content: "" };
      renderTree(); return finish();
    }
    if (cmd === "type" || cmd === "cat") {
      if (!args) { err = "The syntax of the command is incorrect."; return finish(); }
      var tf = findKeyCI(normPath(args));
      if (!tf || fs[tf].type !== "file") err = "The system cannot find the file specified.";
      else out = fs[tf].content.replace(/\n$/, "");
      return finish();
    }
    if (cmd === "del" || cmd === "rm") {
      var dp = findKeyCI(normPath(args));
      if (!dp) err = "Could Not Find " + args;
      else if (fs[dp].type === "dir") err = "Use rmdir to remove a directory.";
      else { delete fs[dp]; renderTree(); }
      return finish();
    }
    if (cmd === "rd" || cmd === "rmdir") {
      var rp = findKeyCI(normPath(args));
      if (!rp || fs[rp].type !== "dir" || rp === "C:\\") err = "The system cannot find the path specified.";
      else {
        var rpf = rp.toLowerCase() + "\\";
        Object.keys(fs).forEach(function (k) {
          if (k.toLowerCase() === rp.toLowerCase() || k.toLowerCase().startsWith(rpf)) delete fs[k];
        });
        if (cwd.toLowerCase().startsWith(rpf) || cwd.toLowerCase() === rp.toLowerCase()) { cwd = parentOf(rp); updatePrompt(); }
        renderTree();
      }
      return finish();
    }
    if (cmd === "copy" || cmd === "cp") {
      var ca = args.match(/"[^"]+"|\S+/g) || [];
      if (ca.length < 2) { err = "The syntax of the command is incorrect."; return finish(); }
      var sk = findKeyCI(normPath(ca[0]));
      if (!sk || fs[sk].type !== "file") { err = "The system cannot find the file specified."; return finish(); }
      var dk = normPath(ca[1]);
      var exD = findKeyCI(dk);
      if (exD && fs[exD].type === "dir") dk = exD + "\\" + baseName(sk);
      fs[dk] = { type: "file", content: fs[sk].content };
      out = "        1 file(s) copied."; renderTree(); return finish();
    }
    if (cmd === "move" || cmd === "mv" || cmd === "ren" || cmd === "rename") {
      var ma = args.match(/"[^"]+"|\S+/g) || [];
      if (ma.length < 2) { err = "The syntax of the command is incorrect."; return finish(); }
      var msk = findKeyCI(normPath(ma[0]));
      if (!msk || fs[msk].type !== "file") { err = "The system cannot find the file specified."; return finish(); }
      var mdk = normPath(ma[1]);
      var exM = findKeyCI(mdk);
      if (exM && fs[exM].type === "dir") mdk = exM + "\\" + baseName(msk);
      fs[mdk] = { type: "file", content: fs[msk].content };
      delete fs[msk];
      out = "        1 file(s) moved."; renderTree(); return finish();
    }
    if (cmd === "stat") {
      var stf = findKeyCI(normPath(args));
      if (!stf) err = "stat: not found: " + args;
      else out = "  Path: " + stf + "\n  Type: " + (fs[stf].type === "dir" ? "Directory" : "File") + "\n  Size: " + (fs[stf].type === "file" ? fs[stf].content.length : 0) + " bytes";
      return finish();
    }
    if (cmd === "sizes" || cmd === "du") {
      var dks = childrenOf(cwd).map(function (k) {
        return { name: baseName(k), sz: fs[k].type === "file" ? fs[k].content.length : 0 };
      }).sort(function (a, b) { return b.sz - a.sz; });
      out = dks.map(function (x) { return String(x.sz + "B").padStart(8) + "  " + x.name; }).join("\n");
      return finish();
    }
    if (cmd === "df") { out = "Drive  Size    Used    Avail   Use%\nC:     1.0M    0.1M    0.9M    1%"; return finish(); }
    if (cmd === "basename") { out = baseName(args.trim()); return finish(); }
    if (cmd === "dirname") { out = parentOf(normPath(args.trim())); return finish(); }
    if (cmd === "file") {
      var ff = findKeyCI(normPath(args));
      out = !ff ? args + ": not found" : ff + ": " + (fs[ff].type === "dir" ? "directory" : "UTF-8/ASCII text");
      return finish();
    }
    if (cmd === "test-path") {
      out = findKeyCI(normPath(args)) ? "True" : "False"; return finish();
    }
    if (cmd === "calc" || cmd === "math") {
      try { out = evalPemdas(args); } catch (e) { err = "calc: " + e.message; }
      return finish();
    }
    if (cmd === "find" || cmd === "grep" || cmd === "egrep" || cmd === "fgrep" || cmd === "rg" || cmd === "select-string") {
      var ga = args.match(/"[^"]+"|\S+/g) || [];
      if (!ga.length) { err = "Missing search pattern."; return finish(); }
      var pat = ga[0].replace(/^"+|"+$/g, "").toLowerCase();
      var src = stdinText;
      if (ga.length >= 2) {
        var gk = findKeyCI(normPath(ga[1]));
        if (!gk || fs[gk].type !== "file") { err = "File not found: " + ga[1]; return finish(); }
        src = fs[gk].content;
      }
      out = (src || "").split("\n").filter(function (l) { return l.toLowerCase().indexOf(pat) !== -1; }).join("\n");
      return finish();
    }
    if (cmd === "sort") { out = (stdinText || "").split("\n").sort().join("\n"); return finish(); }
    if (cmd === "uniq" || cmd === "dedup") {
      var seen = {};
      out = (stdinText || "").split("\n").filter(function (l) { if (seen[l]) return false; seen[l] = true; return true; }).join("\n");
      return finish();
    }
    if (cmd === "head" || cmd === "select-object") {
      var hm = args.match(/\d+/); var hn = hm ? Number(hm[0]) : 10;
      out = (stdinText || "").split("\n").slice(0, hn).join("\n"); return finish();
    }
    if (cmd === "tail") {
      var tm = args.match(/\d+/); var tn = tm ? Number(tm[0]) : 10;
      var tl = (stdinText || "").split("\n");
      out = tl.slice(Math.max(0, tl.length - tn)).join("\n"); return finish();
    }
    if (cmd === "wc" || cmd === "measure-object") {
      var wt = stdinText || args || "";
      out = "Lines: " + wt.split("\n").length + "  Words: " + wt.trim().split(/\s+/).filter(Boolean).length + "  Characters: " + wt.length;
      return finish();
    }
    if (cmd === "lines") { out = String((stdinText || "").split("\n").length); return finish(); }
    if (cmd === "words") { out = String((stdinText || "").trim().split(/\s+/).filter(Boolean).length); return finish(); }
    if (cmd === "chars") { out = String((stdinText || "").length); return finish(); }
    if (cmd === "nl") { out = (stdinText || "").split("\n").map(function (l, i) { return String(i + 1).padStart(4) + "\t" + l; }).join("\n"); return finish(); }
    if (cmd === "tac") { out = (stdinText || "").split("\n").reverse().join("\n"); return finish(); }
    if (cmd === "upper") { out = (args || stdinText || "").toUpperCase(); return finish(); }
    if (cmd === "lower") { out = (args || stdinText || "").toLowerCase(); return finish(); }
    if (cmd === "trim") { out = (args || stdinText || "").split("\n").map(function (l) { return l.trim(); }).join("\n"); return finish(); }
    if (cmd === "squeeze") { out = (args || stdinText || "").split("\n").map(function (l) { return l.trim().replace(/\s+/g, " "); }).join("\n"); return finish(); }
    if (cmd === "titlecase") { out = (args || stdinText || "").replace(/\b\w/g, function (c) { return c.toUpperCase(); }); return finish(); }
    if (cmd === "rev") { out = (args || stdinText || "").split("\n").map(function (l) { return l.split("").reverse().join(""); }).join("\n"); return finish(); }
    if (cmd === "rot13") {
      out = (args || stdinText || "").replace(/[a-zA-Z]/g, function (c) {
        var b = c <= "Z" ? 65 : 97;
        return String.fromCharCode(((c.charCodeAt(0) - b + 13) % 26) + b);
      });
      return finish();
    }
    if (cmd === "sed") {
      var sp2 = args.split("/");
      if (sp2.length >= 3 && sp2[0].replace(/^['"]/, "") === "s") {
        var oldS = sp2[1], newS = sp2[2], glob = (sp2[3] || "").indexOf("g") !== -1;
        out = (stdinText || "").split("\n").map(function (l) { return glob ? l.split(oldS).join(newS) : l.replace(oldS, newS); }).join("\n");
      } else err = "sed: use s/old/new/[g]";
      return finish();
    }
    if (cmd === "urlencode") { out = encodeURIComponent(args || stdinText || ""); return finish(); }
    if (cmd === "hex") {
      out = (args || stdinText || "").split("").map(function (c) { return c.charCodeAt(0).toString(16).padStart(2, "0"); }).join("");
      return finish();
    }
    if (cmd === "bin") { var bn = parseInt(args, 10); out = isNaN(bn) ? "" : bn.toString(2); return finish(); }
    if (cmd === "oct") { var on = parseInt(args, 10); out = isNaN(on) ? "" : on.toString(8); return finish(); }
    if (cmd === "chr") { var cn = parseInt(args, 10); out = isNaN(cn) ? "" : String.fromCharCode(cn); return finish(); }
    if (cmd === "base64") {
      var dec = args.indexOf("-d") === 0;
      var pl = dec ? args.slice(2).trim() : (args || stdinText || "");
      try { out = dec ? atob(pl.trim()) : btoa(pl); } catch (e) { err = "base64: invalid input"; }
      return finish();
    }
    if (cmd === "uuid" || cmd === "guid" || cmd === "new-guid") { out = makeUuid(); return finish(); }
    if (cmd === "seq") {
      var ns = args.split(/\s+/).filter(Boolean).map(Number);
      var st = 1, step = 1, end = 1;
      if (ns.length === 1) end = ns[0];
      else if (ns.length === 2) { st = ns[0]; end = ns[1]; }
      else if (ns.length >= 3) { st = ns[0]; step = ns[1]; end = ns[2]; }
      var so = [];
      for (var n = st; step > 0 ? n <= end : n >= end; n += step) { so.push(n); if (so.length > 200) break; }
      out = so.join("\n"); return finish();
    }
    if (cmd === "isprime") {
      var pn = parseInt(args, 10);
      var ok = pn >= 2;
      for (var d = 2; d * d <= pn && ok; d++) if (pn % d === 0) ok = false;
      out = ok ? "true" : "false"; return finish();
    }
    if (cmd === "factor") {
      var fn = parseInt(args, 10); var fs2 = []; var fd = 2;
      while (fd * fd <= fn) { while (fn % fd === 0) { fs2.push(fd); fn /= fd; } fd++; }
      if (fn > 1) fs2.push(fn);
      out = fs2.join(" "); return finish();
    }
    if (cmd === "fib") {
      var cnt = Math.min(parseInt(args, 10) || 10, 40);
      var a = 0, b = 1, fo = [];
      for (var fi = 0; fi < cnt; fi++) { fo.push(a); var nx = a + b; a = b; b = nx; }
      out = fo.join(" "); return finish();
    }
    if (cmd === "gcd" || cmd === "lcm") {
      var gp = args.split(/\s+/).map(Number);
      var gx = Math.abs(gp[0] || 0), gy = Math.abs(gp[1] || 0), origX = gx, origY = gy;
      while (gy) { var gt = gy; gy = gx % gy; gx = gt; }
      out = String(cmd === "gcd" ? gx : (gx ? (origX / gx) * origY : 0)); return finish();
    }
    if (cmd === "sum" || cmd === "avg") {
      var arr = args.split(/\s+/).map(Number).filter(function (v) { return !isNaN(v); });
      var sm = arr.reduce(function (x, y) { return x + y; }, 0);
      out = String(cmd === "sum" ? sm : (arr.length ? sm / arr.length : 0)); return finish();
    }
    if (cmd === "coin") { out = Math.random() < 0.5 ? "Heads" : "Tails"; return finish(); }
    if (cmd === "dice") { var ds = Math.max(2, parseInt(args, 10) || 6); out = String(Math.floor(Math.random() * ds) + 1); return finish(); }
    if (cmd === "rng" || cmd === "get-random") { out = String(Math.floor(Math.random() * 100) + 1); return finish(); }
    if (cmd === "pwgen" || cmd === "password") {
      var al = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*";
      var plen = Math.min(Math.max(parseInt(args, 10) || 16, 4), 64);
      var pw = ""; for (var pi = 0; pi < plen; pi++) pw += al[Math.floor(Math.random() * al.length)];
      out = pw; return finish();
    }
    if (cmd === "json" || cmd === "convertfrom-json" || cmd === "convertto-json") {
      try { out = JSON.stringify(JSON.parse(stdinText || args), null, 2); } catch (e) { err = "json: invalid JSON"; }
      return finish();
    }
    if (cmd === "box") { var t = args || "termifast"; var bar = "-".repeat(t.length + 2); out = "+" + bar + "+\n| " + t + " |\n+" + bar + "+"; return finish(); }
    if (cmd === "banner") { var bt = (args || "TERMIFAST").toUpperCase(); var bs = "=".repeat(bt.length * 2 + 4); out = bs + "\n  " + bt.split("").join(" ") + "\n" + bs; return finish(); }
    if (cmd === "yes") { out = Array(10).fill(args || "y").join("\n"); return finish(); }
    if (cmd === "epoch" || cmd === "timestamp") { out = String(Math.floor(Date.now() / 1000)); return finish(); }
    if (cmd === "fromepoch") { out = new Date((parseInt(args, 10) || 0) * 1000).toUTCString(); return finish(); }
    if (cmd === "qr") {
      var qtext = (args || stdinText || "").trim();
      if (!qtext) { err = "qr: usage: qr <text>"; return finish(); }
      var size = 21;
      var grid = [];
      for (var r = 0; r < size; r++) {
        grid.push(new Array(size).fill(0));
      }
      function finder(ox, oy) {
        for (var dy = 0; dy < 7; dy++) {
          for (var dx = 0; dx < 7; dx++) {
            var border = dy === 0 || dy === 6 || dx === 0 || dx === 6;
            var center = dy >= 2 && dy <= 4 && dx >= 2 && dx <= 4;
            grid[oy + dy][ox + dx] = (border || center) ? 1 : 0;
          }
        }
      }
      finder(0, 0); finder(size - 7, 0); finder(0, size - 7);
      var seed = 2166136261;
      for (var qi = 0; qi < qtext.length; qi++) {
        seed ^= qtext.charCodeAt(qi);
        seed = Math.imul(seed, 16777619) >>> 0;
      }
      for (var ry = 0; ry < size; ry++) {
        for (var rx = 0; rx < size; rx++) {
          var inTL = ry < 8 && rx < 8;
          var inTR = ry < 8 && rx >= size - 8;
          var inBL = ry >= size - 8 && rx < 8;
          if (!inTL && !inTR && !inBL) {
            seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
            grid[ry][rx] = (seed >>> 31) & 1;
          }
        }
      }
      var linesQr = ["QR preview (offline trybox): " + qtext];
      for (var py = 0; py < size; py += 2) {
        var rowS = "  ";
        for (var px = 0; px < size; px++) {
          var top = grid[py][px];
          var bot = (py + 1 < size) ? grid[py + 1][px] : 0;
          if (top && bot) rowS += "█";
          else if (top && !bot) rowS += "▀";
          else if (!top && bot) rowS += "▄";
          else rowS += " ";
        }
        linesQr.push(rowS);
      }
      out = linesQr.join("\n");
      return finish();
    }
    if (cmd === "ver" || cmd === "uname") { out = "TermiFast [Version 0.3.0] (Browser Trybox)"; return finish(); }
    if (cmd === "get-host") { out = "Name    : TermiFast\nVersion : 0.3.0\nDrive   : C:"; return finish(); }
    if (cmd === "nproc") { out = String(navigator.hardwareConcurrency || 4); return finish(); }
    if (cmd === "arch") { out = "x86_64"; return finish(); }
    if (cmd === "id") { out = "uid=1000(demo) gid=1000(demo) groups=DEMO-PC"; return finish(); }
    if (cmd === "whoami") { out = "demo-pc\\demo"; return finish(); }
    if (cmd === "hostname") { out = "DEMO-PC"; return finish(); }
    if (cmd === "date") { out = new Date().toDateString(); return finish(); }
    if (cmd === "time") { out = new Date().toTimeString().slice(0, 8); return finish(); }
    if (cmd === "cal") { out = new Date().toLocaleString("en-US", { month: "long", year: "numeric" }); return finish(); }
    if (cmd === "fortune") {
      var q = ["Simplicity is the soul of efficiency.", "Make it work, make it right, make it fast.", "Zero dependencies, zero surprises."];
      out = q[Math.floor(Math.random() * q.length)]; return finish();
    }
    if (cmd === "note") {
      if (!args) out = notes.length ? notes.join("\n") : "No notes yet. Add one with: note <text>";
      else { notes.push("[" + new Date().toTimeString().slice(0, 8) + "] " + args); out = "Saved note."; }
      return finish();
    }
    if (cmd === "hist") { out = history.map(function (h, i) { return (i + 1) + "  " + h; }).join("\n"); return finish(); }
    if (cmd === "updater") { out = "TermiFast Updater\nCurrent version: v0.3.0\n[OK] You are running the latest trybox version (v0.3.0)!"; return finish(); }
    if (cmd === "iex") {
      var sc = (args || stdinText || "").trim();
      if (sc) runLine(sc);
      return { out: "", err: "" };
    }
    if (cmd === "xargs") {
      var baseC = args || "echo";
      (stdinText || "").split("\n").forEach(function (l) { if (l.trim()) runLine(baseC + " " + l.trim()); });
      return { out: "", err: "" };
    }
    if (cmd === "fetch" || cmd === "neofetch") {
      out = [
        "  ########  ########   demo@DEMO-PC",
        "  ########  ########   ------------",
        "  ########  ########   OS: Windows 11 (Trybox)",
        "                       Shell: TermiFast 0.3.0",
        "  ########  ########   Dir Color: " + settings.dir_color,
        "  ########  ########   Items in FS: " + Object.keys(fs).length,
        "  ########  ########   License: MIT"
      ].join("\n");
      return finish();
    }
    if (cmd === "clear-autocomplete" || cmd === "clearac") {
      history = []; histIdx = -1; out = "Autocomplete history cleared."; return finish();
    }

    err = "'" + cmd + "' is not recognized in the browser trybox. Type 'help' for supported commands.";
    return finish();
  }

  function runLine(raw) {
    var trimmed = raw.trim();
    if (!trimmed) return;
    printPromptEcho(trimmed);
    if (history[history.length - 1] !== trimmed) history.push(trimmed);
    histIdx = history.length;

    var chains = trimmed.split("&&");
    for (var i = 0; i < chains.length; i++) {
      var stages = chains[i].split("|");
      var piped = "";
      var hadErr = false;
      for (var j = 0; j < stages.length; j++) {
        var res = execSingle(stages[j], piped);
        if (res.err) { print(res.err, "err"); hadErr = true; break; }
        piped = res.out;
      }
      if (!hadErr && piped) print(piped);
      if (hadErr) break;
    }
    updateGhost();
  }

  function getSuggestion(val) {
    if (!settings.autosuggest || !val) return "";
    var trailing = /\s$/.test(val);
    var parts = val.trimStart().split(/\s+/).filter(Boolean);
    if (!parts.length) return "";
    if (parts.length === 1 && !trailing) {
      var low = parts[0].toLowerCase();
      for (var i = 0; i < BUILTINS.length; i++) {
        if (BUILTINS[i].startsWith(low) && BUILTINS[i].length > parts[0].length) {
          return val + BUILTINS[i].slice(parts[0].length);
        }
      }
      return "";
    }
    var cmd = parts[0].toLowerCase();
    if (NO_GUESS[cmd] || cmd.endsWith(".exe")) return "";
    var list = SUBCMDS[cmd] || [];
    var partial = trailing ? "" : parts[parts.length - 1];
    var plow = partial.toLowerCase();
    for (var j = 0; j < list.length; j++) {
      if (list[j].toLowerCase().startsWith(plow) && list[j].length > partial.length) {
        return val + list[j].slice(partial.length);
      }
    }
    return "";
  }

  function updateGhost() { ghostEl.textContent = getSuggestion(inputEl.value); }

  formEl.addEventListener("submit", function (e) {
    e.preventDefault();
    var v = inputEl.value;
    inputEl.value = "";
    ghostEl.textContent = "";
    runLine(v);
  });
  inputEl.addEventListener("input", updateGhost);
  inputEl.addEventListener("keydown", function (e) {
    if ((e.key === "ArrowRight" || e.key === "End") && inputEl.selectionStart === inputEl.value.length) {
      var s = getSuggestion(inputEl.value);
      if (s) { e.preventDefault(); inputEl.value = s; updateGhost(); }
    } else if (e.key === "Tab") {
      e.preventDefault();
      var sug = getSuggestion(inputEl.value);
      if (sug) { inputEl.value = sug; updateGhost(); }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (history.length > 0 && histIdx > 0) { histIdx--; inputEl.value = history[histIdx]; updateGhost(); }
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (histIdx < history.length - 1) { histIdx++; inputEl.value = history[histIdx]; }
      else { histIdx = history.length; inputEl.value = ""; }
      updateGhost();
    } else if (e.key === "l" && e.ctrlKey) {
      e.preventDefault();
      outputEl.innerHTML = "";
    }
  });

  clearBtn.addEventListener("click", function () { outputEl.innerHTML = ""; inputEl.focus(); });
  resetBtn.addEventListener("click", function () {
    fs = createInitialFS();
    cwd = "C:\\Users\\demo";
    applyConsoleColor("default");
    updatePrompt();
    renderTree();
    print("Virtual filesystem reset to defaults.", "ok");
    inputEl.focus();
  });

  Array.prototype.slice.call(document.querySelectorAll(".quick-cmd")).forEach(function (btn) {
    btn.addEventListener("click", function () { runLine(btn.getAttribute("data-cmd")); inputEl.focus(); });
  });

  updatePrompt();
  renderTree();
  openFileInEditor("C:\\Users\\demo\\README.txt");
  print("TermiFast [Version 0.3.0] Browser Trybox", "ok");
  print("Try: help, dir/s, qr termifast, color 0A, properties, settings set dir_color green, cd %1, cd %2", "muted");
})();
