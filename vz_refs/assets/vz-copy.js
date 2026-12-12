// vz: a copy button on each command of a shell session (vz-copy.css), written by `vz` (do not edit). In a
// `.highlight` block with two or more commands (the vz-console lexer marks each prompt `.gp`), each command gets its
// own button beside the first line of the command: it copies that command alone, without the prompt, the output or
// the other commands; a line after a trailing backslash is part of the command. A block with one command keeps the
// theme's button for the whole block. A recording's transcript is such a block too. Pages that instant navigation
// loads later are scanned too.
(function () {
  var PROMPT = "$ ";
  var DONE_MS = 1500;

  // The commands of a session's text: each is its line number and its text, prompt and continuation backslashes dropped
  function commands(text) {
    var lines = text.split("\n");
    var out = [];
    for (var i = 0; i < lines.length; i++) {
      if (lines[i].indexOf(PROMPT) !== 0) continue;
      var line = i;
      var parts = [];
      var cur = lines[i].slice(PROMPT.length);
      parts.push(cur);
      while (/\\\s*$/.test(cur) && i + 1 < lines.length) {
        i++;
        cur = lines[i];
        parts.push(cur);
      }
      out.push({ line: line, text: parts.join("\n").replace(/\s+$/, "") });
    }
    return out;
  }

  function copy(text) {
    if (window.navigator && window.navigator.clipboard && typeof window.navigator.clipboard.writeText === "function") {
      return window.navigator.clipboard.writeText(text);
    }
    return new Promise(function (resolve, reject) {
      var area = document.createElement("textarea");
      area.value = text;
      document.body.appendChild(area);
      area.select();
      var ok = document.execCommand("copy");
      document.body.removeChild(area);
      if (ok) resolve();
      else reject(new Error("copy refused"));
    });
  }

  function button(command) {
    var b = document.createElement("button");
    b.type = "button";
    b.className = "vz-copy";
    b.setAttribute("aria-label", "Copy this command");
    b.setAttribute("title", "Copy this command");
    b.addEventListener("click", function () {
      copy(command.text).then(function () {
        b.classList.add("vz-copy-done");
        b.setAttribute("title", "Copied");
        setTimeout(function () {
          b.classList.remove("vz-copy-done");
          b.setAttribute("title", "Copy this command");
        }, DONE_MS);
      }, function () {
        // the page may not use the clipboard: no mark of success
      });
    });
    return b;
  }

  function decorate(block) {
    if (block.getAttribute("data-vz-copy")) return;
    var code = block.querySelector("pre code");
    if (!code) return;
    var found = commands(code.textContent);
    block.setAttribute("data-vz-copy", String(found.length));
    if (found.length < 2) return;
    var lineHeight = parseFloat(window.getComputedStyle(code).lineHeight);
    if (!(lineHeight > 0)) return;
    var top = code.getBoundingClientRect().top - block.getBoundingClientRect().top;
    for (var i = 0; i < found.length; i++) {
      var b = button(found[i]);
      b.style.top = top + found[i].line * lineHeight + "px";
      b.style.height = lineHeight + "px";
      block.appendChild(b);
    }
  }

  function scan() {
    var blocks = document.querySelectorAll(".highlight");
    for (var i = 0; i < blocks.length; i++) decorate(blocks[i]);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", scan);
  else scan();
  if (window.document$ && typeof window.document$.subscribe === "function") window.document$.subscribe(scan);
})();
