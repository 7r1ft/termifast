(function () {
  var BUILTINS = [
    "help", "dir", "ls", "cd", "chdir", "pwd", "md", "mkdir", "mkcd", "rd", "rmdir",
    "touch", "type", "cat", "echo", "del", "rm", "copy", "cp", "move", "mv", "tree",
    "find", "grep", "calc", "math", "uuid", "base64", "seq", "rev", "upper", "lower",
    "rot13", "box", "banner", "json", "fetch", "neofetch", "ver", "uname", "whoami",
    "hostname", "date", "time", "cal", "fortune", "settings", "clear-autocomplete",
    "clearac", "cls", "clear", "reset", ".."
  ];

  var NO_GUESS = {
    echo: true, cd: true, chdir: true, sl: true, mkdir: true, md: true,
    notepad: true, cat: true, type: true, calc: true, math: true, touch: true
  };

  var SUBCMDS = {
    settings: ["list", "get", "set", "reset", "path"],
    dir: ["/b", "/w", "/s", "/a"],
    ls: ["-Name", "-Force", "-Recurse"],
    fetch: ["--color", "--no-color"],
    neofetch: ["--color", "--no-color"],
    base64: ["-d"],
    tree: ["/f", "/a"]
  };

  function createInitialFS() {
    return {
      "C:\\": { type: "dir" },
      "C:\\Users": { type: "dir" },
      "C:\\Users\\demo": { type: "dir" },
      "C:\\Users\\demo\\README.txt": {
        type: "file",
        content: "Welcome to TermiFast Trybox.\nEverything here runs in browser memory.\nTry: dir, tree, cd projects, calc (2+3)^2, fetch\n"
      },
      "C:\\Users\\demo\\data.json": {
        type: "file",
        content: "{\"name\":\"termifast\",\"version\":\"0.1.0\",\"crates\":0,\"license\":\"MIT\"}"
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
  var settings = {
    prompt: "$P$G",
    autosuggest: true
  };

  var outputEl = document.getElementById("term-output");
  var formEl = document.getElementById("term-form");
  var inputEl = document.getElementById("term-input");
  var promptEl = document.getElementById("term-prompt");
  var ghostEl = document.getElementById("term-ghost");
  var treeEl = document.getElementById("fs-tree");
  var fsCountEl = document.getElementById("fs-count");
  var clearBtn = document.getElementById("btn-clear");
  var resetBtn = document.getElementById("btn-reset-fs");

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
        if (rest[i] === "..") {
          if (parts.length > 1) parts.pop();
        } else {
          parts.push(rest[i]);
        }
      }
      return parts.length === 1 ? parts[0] + "\\" : parts.join("\\");
    }
    var base = cwd === "C:\\" ? ["C:"] : cwd.split("\\");
    var rel = s.split("\\").filter(Boolean);
    for (var j = 0; j < rel.length; j++) {
      if (rel[j] === ".") continue;
      if (rel[j] === "..") {
        if (base.length > 1) base.pop();
      } else {
        base.push(rel[j]);
      }
    }
    return base.length === 1 ? base[0] + "\\" : base.join("\\");
  }

  function findKeyCaseInsensitive(target) {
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
    if (idx <= 2) return "C:\\";
    return p.slice(0, idx);
  }

  function baseName(p) {
    if (p === "C:\\") return "C:\\";
    var idx = p.lastIndexOf("\\");
    return idx === -1 ? p : p.slice(idx + 1);
  }

  function childrenOf(dir) {
    var normDir = dir.toLowerCase();
    var prefix = dir === "C:\\" ? "c:\\" : normDir + "\\";
    var out = [];
    Object.keys(fs).forEach(function (k) {
      var kl = k.toLowerCase();
      if (kl === normDir || !kl.startsWith(prefix)) return;
      var rest = k.slice(prefix.length);
      if (rest.indexOf("\\") === -1) out.push(k);
    });
    out.sort(function (a, b) {
      if (fs[a].type !== fs[b].type) return fs[a].type === "dir" ? -1 : 1;
      return a.toLowerCase().localeCompare(b.toLowerCase());
    });
    return out;
  }

  function print(text, cls) {
    var p = document.createElement("div");
    p.className = "term-line" + (cls ? " " + cls : "");
    p.textContent = text;
    outputEl.appendChild(p);
    outputEl.scrollTop = outputEl.scrollHeight;
  }

  function printPromptEcho(cmdText) {
    var p = document.createElement("div");
    p.className = "term-line prompt-echo";
    var span = document.createElement("span");
    span.className = "p";
    span.textContent = cwd + ">";
    p.appendChild(span);
    p.appendChild(document.createTextNode(cmdText));
    outputEl.appendChild(p);
    outputEl.scrollTop = outputEl.scrollHeight;
  }

  function updatePrompt() {
    promptEl.textContent = settings.prompt === "$N$G" ? "C:>" : cwd + ">";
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
        } else {
          runLine('type "' + k + '"');
        }
        inputEl.focus();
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
        if (s[pos] === "*" && s[pos + 1] !== "*") {
          pos++;
          left *= parsePow();
        } else if (s[pos] === "/") {
          pos++;
          var d = parsePow();
          if (d === 0) throw new Error("division by zero");
          left /= d;
        } else if (s[pos] === "%") {
          pos++;
          left %= parsePow();
        } else if (s[pos] === "(") {
          left *= parsePow();
        } else {
          break;
        }
      }
      return left;
    }
    function parsePow() {
      var base = parseUnary();
      if (s[pos] === "^") {
        pos++;
        return Math.pow(base, parsePow());
      }
      if (s[pos] === "*" && s[pos + 1] === "*") {
        pos += 2;
        return Math.pow(base, parsePow());
      }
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
      if (m) {
        pos += m[0].length;
        return parseFloat(m[0]);
      }
      throw new Error("invalid expression");
    }
    var val = parseAdd();
    if (pos < s.length) throw new Error("unexpected token: " + s.slice(pos));
    return Math.abs(val - Math.round(val)) < 1e-12 ? String(Math.round(val)) : String(Number(val.toFixed(10)));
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
    var cmd = (sp === -1 ? s : s.slice(0, sp)).toLowerCase();
    var args = sp === -1 ? "" : s.slice(sp + 1).trim();
    var out = "";
    var err = "";

    function finish() {
      if (redir && !err) {
        var dest = normPath(redir.target);
        var existing = findKeyCaseInsensitive(dest);
        var key = existing || dest;
        if (fs[key] && fs[key].type === "dir") {
          return { out: "", err: "Cannot redirect to a directory." };
        }
        var payload = out + (out && !out.endsWith("\n") ? "\n" : "");
        if (redir.mode === ">>" && fs[key]) {
          fs[key].content += payload;
        } else {
          var parent = parentOf(key);
          if (!findKeyCaseInsensitive(parent)) {
            return { out: "", err: "The system cannot find the path specified." };
          }
          fs[key] = { type: "file", content: payload };
        }
        renderTree();
        return { out: "", err: "" };
      }
      return { out: out, err: err };
    }

    if (cmd === "cls" || cmd === "clear" || cmd === "reset") {
      outputEl.innerHTML = "";
      return { out: "", err: "" };
    }
    if (cmd === "help") {
      out = [
        "TermiFast Trybox (simulated browser shell)",
        "Files:   dir, ls, cd, .., pwd, md/mkdir, mkcd, rd/rmdir, touch, type/cat, del/rm, copy/cp, move/mv, tree",
        "Text:    echo (supports > and >>), find, grep, upper, lower, rev, rot13, base64 [-d], json, box, banner",
        "Tools:   calc (PEMDAS), uuid, seq, fetch, ver, uname, whoami, hostname, date, time, cal, fortune",
        "Shell:   settings, clear-autocomplete, cls/clear, pipes (|), chaining (&&)"
      ].join("\n");
      return finish();
    }
    if (cmd === "echo") {
      out = args === "." ? "" : args;
      return finish();
    }
    if (cmd === "pwd") {
      out = cwd;
      return finish();
    }
    if (cmd === "..") {
      cwd = parentOf(cwd);
      updatePrompt();
      renderTree();
      return finish();
    }
    if (cmd === "cd" || cmd === "chdir" || cmd === "sl") {
      if (!args) { out = cwd; return finish(); }
      var clean = args.replace(/^\/d\s+/i, "").trim();
      var tgt = normPath(clean);
      var key = findKeyCaseInsensitive(tgt);
      if (!key || fs[key].type !== "dir") {
        err = "The system cannot find the path specified.";
      } else {
        cwd = key;
        updatePrompt();
        renderTree();
      }
      return finish();
    }
    if (cmd === "dir" || cmd === "ls") {
      var bare = /\/b|-name/i.test(args);
      var targetArg = args.replace(/(\/b|\/w|\/s|\/a|-Name|-Force|-Recurse)/gi, "").trim();
      var listDir = targetArg ? (findKeyCaseInsensitive(normPath(targetArg)) || normPath(targetArg)) : cwd;
      if (!fs[listDir] || fs[listDir].type !== "dir") {
        err = "File Not Found";
        return finish();
      }
      var kids = childrenOf(listDir);
      if (bare) {
        out = kids.map(baseName).join("\n");
      } else {
        var lines = [" Directory of " + listDir, ""];
        var files = 0, dirs = 0, bytes = 0;
        kids.forEach(function (k) {
          var n = fs[k];
          if (n.type === "dir") {
            dirs++;
            lines.push("  <DIR>           " + baseName(k));
          } else {
            files++;
            var sz = n.content.length;
            bytes += sz;
            lines.push("  " + String(sz).padStart(14) + "  " + baseName(k));
          }
        });
        lines.push("");
        lines.push("  " + files + " File(s)  " + bytes + " bytes,  " + dirs + " Dir(s)");
        out = lines.join("\n");
      }
      return finish();
    }
    if (cmd === "tree") {
      var linesTree = [cwd];
      function walk(dir, prefix) {
        var kidsT = childrenOf(dir);
        kidsT.forEach(function (k, idx) {
          var last = idx === kidsT.length - 1;
          linesTree.push(prefix + (last ? "\\---" : "+---") + baseName(k));
          if (fs[k].type === "dir") {
            walk(k, prefix + (last ? "    " : "|   "));
          }
        });
      }
      walk(cwd, "");
      out = linesTree.join("\n");
      return finish();
    }
    if (cmd === "md" || cmd === "mkdir" || cmd === "mkcd") {
      if (!args) { err = "The syntax of the command is incorrect."; return finish(); }
      var np = normPath(args);
      var existsK = findKeyCaseInsensitive(np);
      if (!existsK) {
        var chain = np.split("\\").filter(Boolean);
        var cur = chain[0];
        for (var i = 1; i < chain.length; i++) {
          cur += "\\" + chain[i];
          if (!findKeyCaseInsensitive(cur)) fs[cur] = { type: "dir" };
        }
      }
      if (cmd === "mkcd") {
        cwd = findKeyCaseInsensitive(np) || np;
        updatePrompt();
      }
      renderTree();
      return finish();
    }
    if (cmd === "touch") {
      if (!args) { err = "touch: missing file operand"; return finish(); }
      var fp = normPath(args);
      var fk = findKeyCaseInsensitive(fp) || fp;
      if (!fs[fk]) fs[fk] = { type: "file", content: "" };
      renderTree();
      return finish();
    }
    if (cmd === "type" || cmd === "cat") {
      if (!args) { err = "The syntax of the command is incorrect."; return finish(); }
      var tf = findKeyCaseInsensitive(normPath(args));
      if (!tf || fs[tf].type !== "file") {
        err = "The system cannot find the file specified.";
      } else {
        out = fs[tf].content.replace(/\n$/, "");
      }
      return finish();
    }
    if (cmd === "del" || cmd === "rm") {
      if (!args) { err = "The syntax of the command is incorrect."; return finish(); }
      var dp = findKeyCaseInsensitive(normPath(args));
      if (!dp) {
        err = "Could Not Find " + args;
      } else if (fs[dp].type === "dir") {
        err = "Use rmdir to remove a directory.";
      } else {
        delete fs[dp];
        renderTree();
      }
      return finish();
    }
    if (cmd === "rd" || cmd === "rmdir") {
      if (!args) { err = "The syntax of the command is incorrect."; return finish(); }
      var rp = findKeyCaseInsensitive(normPath(args));
      if (!rp || fs[rp].type !== "dir" || rp === "C:\\") {
        err = "The system cannot find the path specified.";
      } else {
        var rprefix = rp.toLowerCase() + "\\";
        Object.keys(fs).forEach(function (k) {
          if (k.toLowerCase() === rp.toLowerCase() || k.toLowerCase().startsWith(rprefix)) {
            delete fs[k];
          }
        });
        if (cwd.toLowerCase().startsWith(rprefix) || cwd.toLowerCase() === rp.toLowerCase()) {
          cwd = parentOf(rp);
          updatePrompt();
        }
        renderTree();
      }
      return finish();
    }
    if (cmd === "copy" || cmd === "cp") {
      var cpArgs = args.match(/"[^"]+"|\S+/g) || [];
      if (cpArgs.length < 2) { err = "The syntax of the command is incorrect."; return finish(); }
      var sk = findKeyCaseInsensitive(normPath(cpArgs[0]));
      if (!sk || fs[sk].type !== "file") { err = "The system cannot find the file specified."; return finish(); }
      var dk = normPath(cpArgs[1]);
      var existingD = findKeyCaseInsensitive(dk);
      if (existingD && fs[existingD].type === "dir") dk = existingD + "\\" + baseName(sk);
      fs[dk] = { type: "file", content: fs[sk].content };
      out = "        1 file(s) copied.";
      renderTree();
      return finish();
    }
    if (cmd === "move" || cmd === "mv") {
      var mvArgs = args.match(/"[^"]+"|\S+/g) || [];
      if (mvArgs.length < 2) { err = "The syntax of the command is incorrect."; return finish(); }
      var msk = findKeyCaseInsensitive(normPath(mvArgs[0]));
      if (!msk || fs[msk].type !== "file") { err = "The system cannot find the file specified."; return finish(); }
      var mdk = normPath(mvArgs[1]);
      var existingM = findKeyCaseInsensitive(mdk);
      if (existingM && fs[existingM].type === "dir") mdk = existingM + "\\" + baseName(msk);
      fs[mdk] = { type: "file", content: fs[msk].content };
      delete fs[msk];
      out = "        1 file(s) moved.";
      renderTree();
      return finish();
    }
    if (cmd === "calc" || cmd === "math") {
      if (!args) { err = "calc: usage: calc <expression>"; return finish(); }
      try { out = evalPemdas(args); } catch (e) { err = "calc: " + e.message; }
      return finish();
    }
    if (cmd === "find" || cmd === "grep") {
      var gArgs = args.match(/"[^"]+"|\S+/g) || [];
      if (gArgs.length === 0) { err = "Missing search pattern."; return finish(); }
      var pat = gArgs[0].replace(/^"+|"+$/g, "").toLowerCase();
      var src = stdinText;
      if (gArgs.length >= 2) {
        var gk = findKeyCaseInsensitive(normPath(gArgs[1]));
        if (!gk || fs[gk].type !== "file") { err = "File not found: " + gArgs[1]; return finish(); }
        src = fs[gk].content;
      }
      out = (src || "").split("\n").filter(function (l) { return l.toLowerCase().indexOf(pat) !== -1; }).join("\n");
      return finish();
    }
    if (cmd === "upper") { out = (args || stdinText || "").toUpperCase(); return finish(); }
    if (cmd === "lower") { out = (args || stdinText || "").toLowerCase(); return finish(); }
    if (cmd === "rev") {
      out = (args || stdinText || "").split("\n").map(function (l) { return l.split("").reverse().join(""); }).join("\n");
      return finish();
    }
    if (cmd === "rot13") {
      out = (args || stdinText || "").replace(/[a-zA-Z]/g, function (c) {
        var base = c <= "Z" ? 65 : 97;
        return String.fromCharCode(((c.charCodeAt(0) - base + 13) % 26) + base);
      });
      return finish();
    }
    if (cmd === "base64") {
      var decode = args.indexOf("-d") === 0;
      var payloadB = decode ? args.slice(2).trim() : (args || stdinText || "");
      try {
        out = decode ? atob(payloadB.trim()) : btoa(payloadB);
      } catch (e) {
        err = "base64: invalid input";
      }
      return finish();
    }
    if (cmd === "uuid") {
      var u = "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, function (c) {
        var r = Math.random() * 16 | 0;
        var v = c === "x" ? r : (r & 0x3 | 0x8);
        return v.toString(16);
      });
      out = u;
      return finish();
    }
    if (cmd === "seq") {
      var nums = args.split(/\s+/).filter(Boolean).map(Number);
      var st = 1, step = 1, end = 1;
      if (nums.length === 1) end = nums[0];
      else if (nums.length === 2) { st = nums[0]; end = nums[1]; }
      else if (nums.length >= 3) { st = nums[0]; step = nums[1]; end = nums[2]; }
      var seqOut = [];
      for (var n = st; step > 0 ? n <= end : n >= end; n += step) {
        seqOut.push(n);
        if (seqOut.length > 200) break;
      }
      out = seqOut.join("\n");
      return finish();
    }
    if (cmd === "json") {
      try {
        out = JSON.stringify(JSON.parse(stdinText || args), null, 2);
      } catch (e) {
        err = "json: invalid JSON";
      }
      return finish();
    }
    if (cmd === "box") {
      var t = args || "termifast";
      var bar = "-".repeat(t.length + 2);
      out = "+" + bar + "+\n| " + t + " |\n+" + bar + "+";
      return finish();
    }
    if (cmd === "banner") {
      var bt = (args || "TERMIFAST").toUpperCase();
      var bs = "=".repeat(bt.length * 2 + 4);
      out = bs + "\n  " + bt.split("").join(" ") + "\n" + bs;
      return finish();
    }
    if (cmd === "ver" || cmd === "uname") {
      out = "TermiFast [Version 0.1.0] (Browser Trybox Simulation)";
      return finish();
    }
    if (cmd === "whoami") { out = "demo-pc\\demo"; return finish(); }
    if (cmd === "hostname") { out = "DEMO-PC"; return finish(); }
    if (cmd === "date") { out = new Date().toDateString(); return finish(); }
    if (cmd === "time") { out = new Date().toTimeString().slice(0, 8); return finish(); }
    if (cmd === "fortune") {
      var quotes = [
        "Simplicity is the soul of efficiency. (Austin Freeman)",
        "Make it work, make it right, make it fast. (Kent Beck)",
        "Zero dependencies, zero surprises.",
        "Fast software feels like magic."
      ];
      out = quotes[Math.floor(Math.random() * quotes.length)];
      return finish();
    }
    if (cmd === "fetch" || cmd === "neofetch") {
      out = [
        "  ########  ########   demo@DEMO-PC",
        "  ########  ########   ------------",
        "  ########  ########   OS: Windows 11 (Trybox)",
        "                       Shell: TermiFast 0.1.0",
        "  ########  ########   Mode: Browser in-memory FS",
        "  ########  ########   Items in FS: " + Object.keys(fs).length,
        "  ########  ########   License: MIT"
      ].join("\n");
      return finish();
    }
    if (cmd === "settings") {
      var stoks = args.split(/\s+/).filter(Boolean);
      if (!stoks.length || stoks[0] === "list") {
        out = "prompt        " + settings.prompt + "\nautosuggest   " + settings.autosuggest;
      } else if (stoks[0] === "set" && stoks[1] === "autosuggest") {
        settings.autosuggest = stoks[2] === "on" || stoks[2] === "true";
        out = "Saved: autosuggest = " + settings.autosuggest;
      } else if (stoks[0] === "set" && stoks[1] === "prompt" && stoks[2]) {
        settings.prompt = stoks[2];
        updatePrompt();
        out = "Saved: prompt = " + settings.prompt;
      } else if (stoks[0] === "reset") {
        settings = { prompt: "$P$G", autosuggest: true };
        updatePrompt();
        out = "Settings reset to defaults.";
      } else {
        err = "Usage: settings [list | set <prompt|autosuggest> <val> | reset]";
      }
      return finish();
    }
    if (cmd === "clear-autocomplete" || cmd === "clearac") {
      history = [];
      histIdx = -1;
      out = "Autocomplete history cleared.";
      return finish();
    }

    err = "'" + cmd + "' is not available in the browser trybox. Type 'help' for supported commands.";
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
        if (res.err) {
          print(res.err, "err");
          hadErr = true;
          break;
        }
        piped = res.out;
      }
      if (!hadErr && piped) {
        print(piped);
      }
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

  function updateGhost() {
    ghostEl.textContent = getSuggestion(inputEl.value);
  }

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
      if (s) {
        e.preventDefault();
        inputEl.value = s;
        updateGhost();
      }
    } else if (e.key === "Tab") {
      e.preventDefault();
      var sug = getSuggestion(inputEl.value);
      if (sug) {
        inputEl.value = sug;
        updateGhost();
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (history.length > 0 && histIdx > 0) {
        histIdx--;
        inputEl.value = history[histIdx];
        updateGhost();
      }
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (histIdx < history.length - 1) {
        histIdx++;
        inputEl.value = history[histIdx];
      } else {
        histIdx = history.length;
        inputEl.value = "";
      }
      updateGhost();
    } else if (e.key === "l" && e.ctrlKey) {
      e.preventDefault();
      outputEl.innerHTML = "";
    }
  });

  clearBtn.addEventListener("click", function () {
    outputEl.innerHTML = "";
    inputEl.focus();
  });

  resetBtn.addEventListener("click", function () {
    fs = createInitialFS();
    cwd = "C:\\Users\\demo";
    updatePrompt();
    renderTree();
    print("Virtual filesystem reset to defaults.", "ok");
    inputEl.focus();
  });

  Array.prototype.slice.call(document.querySelectorAll(".quick-cmd")).forEach(function (btn) {
    btn.addEventListener("click", function () {
      runLine(btn.getAttribute("data-cmd"));
      inputEl.focus();
    });
  });

  updatePrompt();
  renderTree();
  print("TermiFast [Version 0.1.0] Browser Trybox", "ok");
  print("Type 'help' to list commands, or click a sample command below.", "muted");
})();
