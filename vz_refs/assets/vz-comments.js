// vz: comments and suggestions on a selection (vz-comments.css), written by `vz` (do not edit). Selecting text in a
// page of a book with the `vhrd_zensical.comments` extension shows two buttons below it: "Comment" adds the selection
// to a review, "Suggest a change" opens its source file in the forge's editor. The review collects comments across
// the book's pages in localStorage, under the book's address (`site_url`), and every change is saved at once. The
// counter at the bottom of each page opens the review's panel: each comment with its note, a link back to its spot,
// Send (one prefilled GitHub issue or Discourse topic, opened in this tab), Download (.md) and Clear. Sending never
// deletes; the review stays, marked sent, until the reader clears it. A review too long for an address goes to the
// clipboard, and the form opens with a line that says to paste it. Nothing is requested until the reader acts. The
// page carries its settings in `div.vz-comments[data-vz-comments]`, and each block its source as
// `data-vz-src="path:line"`. The pure parts are on `window.vzComments` for the tests.
(function () {
  "use strict";

  // the longest address Send opens; past it the review goes to the clipboard (GitHub refuses longer ones)
  var ADDRESS_CHARS_MAX = 8000;
  // the most comments one review holds, and the longest quote one keeps
  var COMMENTS_MAX = 200;
  var QUOTE_CHARS_MAX = 1500;
  // a selection of at most this many words in one block is its text fragment whole; longer ones are a start and an
  // end of this many words each, and a repeated start gets this many words of context on each side
  var EXACT_WORDS_MAX = 10;
  var TERM_WORDS_MAX = 4;
  var CONTEXT_WORDS_MAX = 3;
  // the text around a selection read for its context
  var CONTEXT_CHARS_MAX = 200;
  var SETTLE_MS = 250;
  var KEY_PREFIX = "vz-comments:";
  var FORMAT = 1;

  // ---- text fragments (#:~:text=), https://wicg.github.io/scroll-to-text-fragment/

  var segmenter =
    typeof Intl !== "undefined" && typeof Intl.Segmenter === "function"
      ? new Intl.Segmenter(undefined, { granularity: "word" })
      : null;
  var FALLBACK_SEGMENTS = /[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu;

  // the word segments of `text`: {index, segment, isWordLike}
  function segments(text) {
    if (segmenter) {
      return Array.from(segmenter.segment(text));
    }
    var out = [];
    var m;
    FALLBACK_SEGMENTS.lastIndex = 0;
    while ((m = FALLBACK_SEGMENTS.exec(text)) !== null) {
      out.push({ index: m.index, segment: m[0], isWordLike: /[\p{L}\p{N}_]/u.test(m[0]) });
    }
    return out;
  }

  // the selection widened to whole words at both ends, taking the cut word's rest from `before` and `after`
  function expand(quote, before, after) {
    var tail = before.slice(-CONTEXT_CHARS_MAX);
    var head = after.slice(0, CONTEXT_CHARS_MAX);
    var at = tail.length;
    segments(tail + quote).forEach(function (s) {
      if (s.isWordLike && s.index < at && s.index + s.segment.length > at) {
        quote = tail.slice(s.index) + quote;
        before = before.slice(0, before.length - (at - s.index));
      }
    });
    var end = quote.length;
    segments(quote + head).forEach(function (s) {
      if (s.isWordLike && s.index < end && s.index + s.segment.length > end) {
        var more = s.index + s.segment.length - end;
        quote = quote + head.slice(0, more);
        after = after.slice(more);
      }
    });
    return { quote: quote, before: before, after: after };
  }

  function normalize(text) {
    return text.replace(/\s+/g, " ").trim();
  }

  // the first (or, `fromEnd`, the last) `count` words of `text`, with what lies between them
  function words(text, count, fromEnd) {
    var list = segments(text).filter(function (s) {
      return s.isWordLike;
    });
    if (!list.length) {
      return normalize(text);
    }
    var picked = fromEnd ? list.slice(-count) : list.slice(0, count);
    var first = picked[0];
    var last = picked[picked.length - 1];
    var start = fromEnd ? first.index : 0;
    var end = fromEnd ? text.length : last.index + last.segment.length;
    return normalize(text.slice(start, end));
  }

  function wordCount(text) {
    return segments(text).filter(function (s) {
      return s.isWordLike;
    }).length;
  }

  function encodeTerm(text) {
    return encodeURIComponent(text).replace(/-/g, "%2D");
  }

  function occurrences(haystack, needle) {
    var h = normalize(haystack).toLowerCase();
    var n = needle.toLowerCase();
    var first = h.indexOf(n);
    return first < 0 ? 0 : h.indexOf(n, first + 1) < 0 ? 1 : 2;
  }

  // The text directive for a selection: `text=` and the encoded terms. `before` and `after`: the text of the
  // selection's block around it; `page`: the page's whole text, to see whether the start repeats.
  function textDirective(quote, before, after, page) {
    var e = expand(quote, before, after);
    var lines = e.quote.split(/\n/).map(normalize).filter(Boolean);
    if (!lines.length) {
      return "";
    }
    var start = lines[0];
    var end = "";
    if (lines.length > 1 || wordCount(start) > EXACT_WORDS_MAX) {
      start = words(lines[0], TERM_WORDS_MAX, false);
      end = words(lines[lines.length - 1], TERM_WORDS_MAX, true);
    }
    var out = encodeTerm(start) + (end ? "," + encodeTerm(end) : "");
    if (page && occurrences(page, start) > 1) {
      var prefix = normalize(e.before) ? words(e.before, CONTEXT_WORDS_MAX, true) : "";
      var suffix = normalize(e.after) ? words(e.after, CONTEXT_WORDS_MAX, false) : "";
      out = (prefix ? encodeTerm(prefix) + "-," : "") + out + (suffix ? ",-" + encodeTerm(suffix) : "");
    }
    return "text=" + out;
  }

  // the address of a spot: the page, the heading's id, the text directive
  function spotLink(page, headingId, directive) {
    if (!directive) {
      return headingId ? page + "#" + headingId : page;
    }
    return page + "#" + (headingId || "") + ":~:" + directive;
  }

  // ---- the review

  function emptyReview() {
    return { format: FORMAT, seq: 0, comments: [], sentAt: null, changedAt: null };
  }

  function readReview(text) {
    var r;
    try {
      r = JSON.parse(text);
    } catch (e) {
      return null;
    }
    if (!r || r.format !== FORMAT || !Array.isArray(r.comments) || typeof r.seq !== "number") {
      return null;
    }
    return r;
  }

  // A review kept under `key` in `storage` (localStorage, or what stood in its place). Each change reads the stored
  // review first, so changes made in another tab stay. `problem` says why it is kept in memory only: no storage, a
  // refused write, or a stored review this script cannot read (left untouched).
  function Store(storage, key) {
    this.storage = storage;
    this.key = key;
    this.memory = emptyReview();
    this.problem = null;
    if (!storage || typeof storage.setItem !== "function") {
      this.problem = PROBLEMS.none;
      return;
    }
    try {
      storage.setItem(key + ":probe", "1");
      storage.removeItem(key + ":probe");
    } catch (e) {
      this.problem = PROBLEMS.none;
      return;
    }
    this.load();
  }

  var PROBLEMS = {
    none:
      "This browser keeps nothing for this site (storage is off, or this is a private window). Comments last until you leave or reload the page: send or download them first.",
    write:
      "This browser refused to save the review (its storage may be full). Changes from now on last until you leave or reload the page: send or download the review first.",
    unreadable:
      "The review saved in this browser could not be read, and is left as it is. New comments last until you leave or reload the page: send or download them first.",
  };

  Store.prototype.load = function () {
    if (this.problem) {
      return this.memory;
    }
    var text;
    try {
      text = this.storage.getItem(this.key);
    } catch (e) {
      this.problem = PROBLEMS.none;
      return this.memory;
    }
    if (text === null) {
      this.memory = emptyReview();
      return this.memory;
    }
    var r = readReview(text);
    if (r === null) {
      this.problem = PROBLEMS.unreadable;
      this.memory = emptyReview();
      return this.memory;
    }
    this.memory = r;
    return r;
  };

  // applies `change` to the latest review and saves it; `now` marks it changed unless `keepChanged`
  Store.prototype.update = function (change, now, keepChanged) {
    var r = this.load();
    change(r);
    if (!keepChanged) {
      r.changedAt = now;
    }
    this.memory = r;
    if (!this.problem) {
      try {
        this.storage.setItem(this.key, JSON.stringify(r));
      } catch (e) {
        this.problem = PROBLEMS.write;
      }
    }
    return r;
  };

  Store.prototype.clear = function () {
    this.memory = emptyReview();
    if (!this.problem) {
      try {
        this.storage.removeItem(this.key);
      } catch (e) {
        this.problem = PROBLEMS.write;
      }
    }
  };

  // adds `comment` (its id set here); false when the review is full
  function addComment(review, comment) {
    if (review.comments.length >= COMMENTS_MAX) {
      return false;
    }
    review.seq += 1;
    comment.id = "c" + review.seq;
    review.comments.push(comment);
    return true;
  }

  function setNote(review, id, note) {
    review.comments.forEach(function (c) {
      if (c.id === id) {
        c.note = note;
      }
    });
  }

  // removes the comment `id`: what `restoreComment` takes to put it back, or null
  function removeComment(review, id) {
    for (var i = 0; i < review.comments.length; i++) {
      if (review.comments[i].id === id) {
        return { comment: review.comments.splice(i, 1)[0], index: i };
      }
    }
    return null;
  }

  function restoreComment(review, removed) {
    var at = Math.min(removed.index, review.comments.length);
    review.comments.splice(at, 0, removed.comment);
  }

  function markSent(review, now) {
    review.sentAt = now;
  }

  // "sent", "changed" (sent, changed since) or "" (never sent)
  function sentState(review) {
    if (review.sentAt === null) {
      return "";
    }
    return review.changedAt !== null && review.changedAt > review.sentAt ? "changed" : "sent";
  }

  // ---- the review as Markdown, and the address that opens the form

  function plural(n, one, many) {
    return n + " " + (n === 1 ? one : many);
  }

  // the comments, grouped by page in the order each page was first commented on
  function ordered(review) {
    var pages = [];
    review.comments.forEach(function (c) {
      if (pages.indexOf(c.page) < 0) {
        pages.push(c.page);
      }
    });
    var out = [];
    pages.forEach(function (p) {
      review.comments.forEach(function (c) {
        if (c.page === p) {
          out.push(c);
        }
      });
    });
    return { comments: out, pages: pages.length };
  }

  function bookName(s) {
    return s.book || s.site || "the book";
  }

  function reviewTitle(review, s) {
    return "Review of " + bookName(s) + ": " + plural(review.comments.length, "comment", "comments");
  }

  function summary(review, s) {
    var o = ordered(review);
    return (
      "Review of " +
      bookName(s) +
      (s.site ? " (" + s.site + ")" : "") +
      ": " +
      plural(o.comments.length, "comment", "comments") +
      " on " +
      plural(o.pages, "page", "pages") +
      "."
    );
  }

  // the source as Markdown: a link to its line in the forge's file view where the book has one
  function sourceRef(s, src) {
    var mark = src.line ? src.path + ":" + src.line : src.path;
    if (!s.view) {
      return "`" + mark + "`";
    }
    return "[" + mark + "](" + s.view + src.path + (src.line ? "?plain=1#L" + src.line : "") + ")";
  }

  // the address that opens `src` in the forge's editor
  function editLink(s, src) {
    return s.edit + (src ? src.path : s.file);
  }

  function place(c) {
    if (!c.heading || c.heading.text === c.title) {
      return c.title;
    }
    return c.title + " › " + c.heading.text;
  }

  function reviewMarkdown(review, s) {
    var out = [summary(review, s), ""];
    ordered(review).comments.forEach(function (c, i) {
      out.push("### " + (i + 1) + ". " + place(c), "", c.link, "");
      c.quote.split("\n").forEach(function (line) {
        out.push(line.trim() ? "> " + line : ">");
      });
      out.push("");
      if (c.src) {
        out.push("Source: " + sourceRef(s, c.src), "");
      }
      out.push(c.note.trim() ? c.note.trim() : "_No note._", "");
    });
    return out.join("\n").trim() + "\n";
  }

  function shortBody(review, s) {
    return (
      summary(review, s) +
      "\n\nThe comments are on the clipboard: paste them here, in place of this line (Ctrl+V or Cmd+V).\n"
    );
  }

  function formAddress(s, title, body) {
    var q = "?title=" + encodeURIComponent(title) + "&body=" + encodeURIComponent(body);
    if (s.github) {
      var labels = (s.labels || []).map(encodeURIComponent).join(",");
      return "https://github.com/" + s.github + "/issues/new" + q + (labels ? "&labels=" + labels : "");
    }
    return s.discourse + "/new-topic" + q + (s.category ? "&category=" + encodeURIComponent(s.category) : "");
  }

  // What Send does: the address to open and, when the whole review does not fit in it, the Markdown for the
  // clipboard (the address then carries a short body that says to paste it).
  function sendPlan(review, s) {
    var title = reviewTitle(review, s);
    var markdown = reviewMarkdown(review, s);
    var url = formAddress(s, title, markdown);
    if (url.length <= ADDRESS_CHARS_MAX) {
      return { url: url, clipboard: null };
    }
    return { url: formAddress(s, title, shortBody(review, s)), clipboard: markdown };
  }

  function fileName(s, now) {
    var slug = normalize(String(s.book || "book"))
      .toLowerCase()
      .replace(/[^\p{L}\p{N}]+/gu, "-")
      .replace(/^-+|-+$/g, "");
    return (slug || "book") + "-review-" + new Date(now).toISOString().slice(0, 10) + ".md";
  }

  window.vzComments = {
    ADDRESS_CHARS_MAX: ADDRESS_CHARS_MAX,
    COMMENTS_MAX: COMMENTS_MAX,
    expand: expand,
    textDirective: textDirective,
    spotLink: spotLink,
    Store: Store,
    PROBLEMS: PROBLEMS,
    addComment: addComment,
    setNote: setNote,
    removeComment: removeComment,
    restoreComment: restoreComment,
    markSent: markSent,
    sentState: sentState,
    reviewTitle: reviewTitle,
    reviewMarkdown: reviewMarkdown,
    editLink: editLink,
    formAddress: formAddress,
    sendPlan: sendPlan,
    fileName: fileName,
  };

  // ---- the page

  if (typeof document === "undefined" || typeof document.addEventListener !== "function") {
    return;
  }

  var BLOCKS = "p,li,td,th,h1,h2,h3,h4,h5,h6,pre,dt,dd,figcaption,summary,blockquote";
  var ui = {
    settings: null,
    store: null,
    bar: null,
    spot: null,
    counter: null,
    panel: null,
    removed: null,
    notice: null,
    copyText: null,
    stale: false,
    pointerDown: false,
    // the selection whose buttons the reader put away: [startContainer, startOffset, endContainer, endOffset]
    dismissed: null,
    timer: 0,
  };

  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) {
      e.className = cls;
    }
    if (text !== undefined) {
      e.textContent = text;
    }
    return e;
  }

  function pill(tag, text, onClick) {
    var b = el(tag, "vz-comments-pill", text);
    if (tag === "button") {
      b.type = "button";
    }
    if (onClick) {
      b.addEventListener("click", onClick);
    }
    return b;
  }

  function content() {
    return document.querySelector(".md-content__inner") || document.querySelector("article");
  }

  function canComment() {
    return !!(ui.settings && (ui.settings.github || ui.settings.discourse));
  }

  function pageAddress() {
    var s = ui.settings;
    if (s.site) {
      return new URL(s.url || "", s.site).href;
    }
    return window.location.origin + window.location.pathname;
  }

  function localStorageOrNull() {
    try {
      return window.localStorage;
    } catch (e) {
      return null;
    }
  }

  function elementOf(node) {
    return node.nodeType === 1 ? node : node.parentElement;
  }

  function headingText(h) {
    var copy = h.cloneNode(true);
    copy.querySelectorAll(".headerlink").forEach(function (a) {
      a.remove();
    });
    return normalize(copy.textContent);
  }

  // the last heading at or before the selection's start
  function headingBefore(root, range) {
    var found = null;
    var hs = root.querySelectorAll("h1,h2,h3,h4,h5,h6");
    for (var i = 0; i < hs.length; i++) {
      var h = hs[i];
      // 4: Node.DOCUMENT_POSITION_FOLLOWING, the start comes after the heading
      if (h.contains(range.startContainer) || h.compareDocumentPosition(range.startContainer) & 4) {
        found = h;
      } else {
        break;
      }
    }
    return found ? { id: found.id || "", text: headingText(found) } : null;
  }

  function newlinesBefore(container, range) {
    var r = document.createRange();
    r.setStart(container, 0);
    r.setEnd(range.startContainer, range.startOffset);
    return (r.toString().match(/\n/g) || []).length;
  }

  // the selection's line inside its marked block: a code line, a paragraph's line, a table row
  function lineOffset(marked, start, range) {
    var code =
      marked.classList.contains("highlight") && !marked.querySelector(".linenos, .linenodiv")
        ? marked.querySelector("pre > code")
        : null;
    if (code && code.contains(range.startContainer)) {
      return 1 + newlinesBefore(code, range);
    }
    if (marked.tagName === "P") {
      return newlinesBefore(marked, range);
    }
    var row = start.closest("tr");
    if (marked.tagName === "TABLE" && row && marked.contains(row)) {
      var group = row.parentElement;
      if (group.tagName === "THEAD") {
        return 0;
      }
      return 2 + Array.prototype.indexOf.call(group.children, row);
    }
    return 0;
  }

  function sourceOf(start, range, root) {
    var marked = start.closest("[data-vz-src]");
    if (!marked || !root.contains(marked)) {
      return ui.settings.file ? { path: ui.settings.file, line: null } : null;
    }
    var m = /^(.*):(\d+)$/.exec(marked.getAttribute("data-vz-src"));
    if (!m) {
      return null;
    }
    return { path: m[1], line: Number(m[2]) + lineOffset(marked, start, range) };
  }

  function textAround(block, range, side) {
    var r = document.createRange();
    if (side === "before") {
      r.setStart(block, 0);
      r.setEnd(range.startContainer, range.startOffset);
      return r.toString().slice(-CONTEXT_CHARS_MAX);
    }
    r.setStart(range.endContainer, range.endOffset);
    r.setEnd(block, block.childNodes.length);
    return r.toString().slice(0, CONTEXT_CHARS_MAX);
  }

  function blockOf(e, root) {
    var b = e.closest(BLOCKS);
    return b && root.contains(b) ? b : e;
  }

  // what a comment keeps of the selection `range`
  function describe(range, root) {
    var raw = range.toString();
    if (!raw.trim()) {
      return null;
    }
    var start = elementOf(range.startContainer);
    var end = elementOf(range.endContainer);
    var before = textAround(blockOf(start, root), range, "before");
    var after = textAround(blockOf(end, root), range, "after");
    var heading = headingBefore(root, range);
    var directive = textDirective(raw, before, after, root.textContent);
    var quote = expand(raw, before, after).quote.trim();
    var h1 = root.querySelector("h1");
    return {
      page: pageAddress(),
      title: h1 ? headingText(h1) : document.title,
      heading: heading,
      quote: quote.length > QUOTE_CHARS_MAX ? quote.slice(0, QUOTE_CHARS_MAX) + "…" : quote,
      link: spotLink(pageAddress(), heading && heading.id, directive),
      src: sourceOf(start, range, root),
      note: "",
    };
  }

  // ---- the buttons beside a selection

  function hideBar() {
    if (ui.bar) {
      ui.bar.remove();
      ui.bar = null;
    }
    ui.spot = null;
  }

  // the child of `root` holding `e`: the bar goes after it, so Tab reaches the bar after the selection
  function topBlock(e, root) {
    var b = e;
    while (b.parentElement && b.parentElement !== root) {
      b = b.parentElement;
    }
    return b.parentElement === root ? b : null;
  }

  function placeBar(bar, range, root) {
    var rects = range.getClientRects();
    var last = rects.length ? rects[rects.length - 1] : range.getBoundingClientRect();
    var parent = bar.offsetParent || document.body;
    var p = parent.getBoundingClientRect();
    var bounds = root.getBoundingClientRect();
    var left = Math.min(last.right, bounds.right) - bar.offsetWidth;
    left = Math.max(left, bounds.left);
    bar.style.top = last.bottom - p.top + parent.scrollTop + 6 + "px";
    bar.style.left = left - p.left + parent.scrollLeft + "px";
  }

  function showBar(range, root, spot) {
    var bar = el("div", "vz-comments-bar");
    bar.setAttribute("role", "toolbar");
    bar.setAttribute("aria-label", "Selected text");
    if (canComment()) {
      bar.append(pill("button", "Comment", onComment));
    }
    if (ui.settings.edit) {
      var suggest = pill("a", "Suggest a change");
      suggest.href = editLink(ui.settings, spot.src);
      suggest.title = "Edit " + (spot.src ? spot.src.path : ui.settings.file) + " in the repository's editor";
      bar.append(suggest);
    }
    if (!bar.children.length) {
      return;
    }
    // a press on the bar keeps the selection
    bar.addEventListener("mousedown", function (event) {
      event.preventDefault();
    });
    var after = topBlock(elementOf(range.endContainer), root);
    if (after) {
      after.after(bar);
    } else {
      root.append(bar);
    }
    ui.bar = bar;
    ui.spot = spot;
    placeBar(bar, range, root);
  }

  function check() {
    if (ui.pointerDown || !ui.settings) {
      return;
    }
    var sel = window.getSelection();
    if (!sel || sel.isCollapsed || !sel.rangeCount) {
      hideBar();
      return;
    }
    if (ui.bar && (ui.bar.contains(sel.anchorNode) || ui.bar.contains(sel.focusNode))) {
      return;
    }
    var range = sel.getRangeAt(0);
    var root = content();
    hideBar();
    if (isDismissed(range)) {
      return;
    }
    ui.dismissed = null;
    if (!root || !root.contains(range.startContainer) || !root.contains(range.endContainer)) {
      return;
    }
    var spot = describe(range, root);
    if (spot) {
      showBar(range, root, spot);
    }
  }

  // Escape, or a press on the counter or the panel, puts the buttons away until the selection changes
  function dismiss() {
    hideBar();
    var sel = window.getSelection();
    if (sel && sel.rangeCount && !sel.isCollapsed) {
      var r = sel.getRangeAt(0);
      ui.dismissed = [r.startContainer, r.startOffset, r.endContainer, r.endOffset];
    }
  }

  function isDismissed(r) {
    var d = ui.dismissed;
    return !!d && d[0] === r.startContainer && d[1] === r.startOffset && d[2] === r.endContainer && d[3] === r.endOffset;
  }

  function onComment() {
    var spot = ui.spot;
    if (!spot) {
      return;
    }
    var added = false;
    var r = ui.store.update(function (review) {
      added = addComment(review, spot);
    }, Date.now());
    hideBar();
    window.getSelection().removeAllRanges();
    ui.notice = added
      ? null
      : "The review holds " + COMMENTS_MAX + " comments, the most it can: send or download it, then clear it.";
    openPanel(added ? r.comments[r.comments.length - 1].id : null);
  }

  // ---- the counter and the panel; `render(focus)` moves the focus only when asked: to a comment's note by its id,
  // or "close"

  function ensureFrame() {
    if (ui.counter && document.body.contains(ui.counter)) {
      return;
    }
    ui.counter = pill("button", "", function () {
      if (ui.panel.hidden) {
        openPanel(null);
      } else {
        closePanel();
      }
    });
    ui.counter.classList.add("vz-comments-counter");
    ui.counter.setAttribute("aria-controls", "vz-comments-panel");
    ui.panel = el("aside", "vz-comments-panel");
    ui.panel.id = "vz-comments-panel";
    ui.panel.setAttribute("aria-label", "Review");
    ui.panel.hidden = true;
    ui.panel.addEventListener("focusout", function (event) {
      if (ui.stale && !ui.panel.contains(event.relatedTarget)) {
        ui.stale = false;
        render(null);
      }
    });
    document.body.append(ui.counter, ui.panel);
  }

  function openPanel(focusId) {
    ui.panel.hidden = false;
    render(focusId || "close");
  }

  function closePanel() {
    ui.panel.hidden = true;
    ui.copyText = null;
    render(null);
    ui.counter.focus();
  }

  function when(t) {
    return new Date(t).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  }

  function statusLine(review) {
    var target = ui.settings.github ? "a new GitHub issue" : "a new forum topic";
    var state = sentState(review);
    if (state === "sent") {
      return "Sent " + when(review.sentAt) + ". The review stays here until you clear it.";
    }
    if (state === "changed") {
      return "Sent " + when(review.sentAt) + ", changed since: send it again to include the changes.";
    }
    return "Send opens " + target + " in this tab, filled in; nothing is posted until you submit it there.";
  }

  function commentItem(c) {
    var li = el("li", "vz-comments-item");
    var a = el("a", "vz-comments-place", place(c));
    a.href = c.link;
    li.append(a, el("blockquote", "vz-comments-quote", c.quote));
    if (c.src) {
      li.append(el("p", "vz-comments-src", c.src.line ? c.src.path + ":" + c.src.line : c.src.path));
    }
    var label = el("label", "vz-comments-label", "Note");
    var note = el("textarea", "vz-comments-note");
    note.value = c.note;
    note.rows = 3;
    note.setAttribute("data-id", c.id);
    note.addEventListener("input", function () {
      var r = ui.store.update(function (review) {
        setNote(review, c.id, note.value);
      }, Date.now());
      showStatus(r);
    });
    label.append(note);
    var remove = pill("button", "Remove", function () {
      var removed = null;
      ui.store.update(function (review) {
        removed = removeComment(review, c.id);
      }, Date.now());
      ui.removed = removed;
      render("close");
    });
    li.append(label, remove);
    return li;
  }

  function showStatus(review) {
    var status = ui.panel.querySelector(".vz-comments-status");
    if (status) {
      status.textContent = statusLine(review);
    }
    if (ui.store.problem && !ui.panel.querySelector(".vz-comments-warn")) {
      status.before(warning(ui.store.problem));
    }
  }

  function warning(text) {
    var warn = el("p", "vz-comments-warn", text);
    warn.setAttribute("role", "alert");
    return warn;
  }

  function actions(review) {
    var empty = !review.comments.length;
    var why = "Select text on a page and choose Comment first";
    var send = pill("button", ui.settings.github ? "Send as GitHub issue" : "Send as forum topic", onSend);
    send.classList.add("vz-comments-primary");
    var download = pill("button", "Download .md", onDownload);
    var clear = pill("button", "Clear", onClear);
    [send, download, clear].forEach(function (b) {
      b.disabled = empty;
      b.title = empty ? why : "";
    });
    var footer = el("div", "vz-comments-actions");
    footer.append(send, download, clear);
    return footer;
  }

  function copyBox() {
    var box = el("div", "vz-comments-copy");
    box.append(
      el(
        "p",
        null,
        "The review is longer than an address can hold, and this page may not use the clipboard. Copy the text below (Ctrl+C or Cmd+C), then open the form and paste it there.",
      ),
    );
    var text = el("textarea", "vz-comments-note");
    text.readOnly = true;
    text.value = ui.copyText.clipboard;
    text.rows = 6;
    var open = pill("a", "Open the form");
    open.href = ui.copyText.url;
    open.addEventListener("click", function () {
      ui.store.update(function (review) {
        markSent(review, Date.now());
      }, Date.now(), true);
    });
    box.append(text, open);
    return box;
  }

  function render(focusId) {
    if (!ui.settings || !canComment()) {
      ui.counter.hidden = true;
      ui.panel.hidden = true;
      return;
    }
    var review = ui.store.load();
    var n = review.comments.length;
    ui.counter.textContent = "Review · " + n;
    ui.counter.setAttribute("aria-expanded", String(!ui.panel.hidden));
    ui.counter.hidden = n === 0 && !ui.store.problem && ui.panel.hidden;
    if (ui.panel.hidden) {
      return;
    }
    var p = ui.panel;
    p.textContent = "";
    var head = el("div", "vz-comments-head");
    head.append(el("h2", null, "Review: " + plural(n, "comment", "comments")));
    var close = pill("button", "Close", closePanel);
    head.append(close);
    p.append(head);
    [ui.store.problem, ui.notice].forEach(function (text) {
      if (text) {
        p.append(warning(text));
      }
    });
    var status = el("p", "vz-comments-status", statusLine(review));
    status.setAttribute("aria-live", "polite");
    p.append(status);
    if (ui.removed) {
      var undo = el("p", "vz-comments-undo", "Removed the comment on “" + ui.removed.comment.quote.slice(0, 40) + "”. ");
      undo.append(
        pill("button", "Undo", function () {
          var removed = ui.removed;
          ui.removed = null;
          ui.store.update(function (r) {
            restoreComment(r, removed);
          }, Date.now());
          render(removed.comment.id);
        }),
      );
      p.append(undo);
    }
    if (n === 0) {
      p.append(el("p", "vz-comments-empty", "No comments yet: select text on a page, then choose Comment."));
    }
    var list = el("ol", "vz-comments-list");
    ordered(review).comments.forEach(function (c) {
      list.append(commentItem(c));
    });
    p.append(list);
    if (ui.copyText) {
      p.append(copyBox());
    }
    p.append(actions(review));
    if (focusId) {
      var note = p.querySelector('textarea[data-id="' + focusId + '"]');
      (note || close).focus();
    }
  }

  // ---- send, download, clear

  function copyToClipboard(text) {
    if (!navigator.clipboard || typeof navigator.clipboard.writeText !== "function") {
      return Promise.resolve(false);
    }
    return navigator.clipboard.writeText(text).then(
      function () {
        return true;
      },
      function () {
        return false;
      },
    );
  }

  function onSend() {
    var review = ui.store.load();
    if (!review.comments.length) {
      return;
    }
    var plan = sendPlan(review, ui.settings);
    var copied = plan.clipboard === null ? Promise.resolve(true) : copyToClipboard(plan.clipboard);
    copied.then(function (ok) {
      if (!ok) {
        ui.copyText = plan;
        render(null);
        ui.panel.querySelector(".vz-comments-copy textarea").select();
        return;
      }
      ui.store.update(function (r) {
        markSent(r, Date.now());
      }, Date.now(), true);
      window.location.assign(plan.url);
    });
  }

  function onDownload() {
    var review = ui.store.load();
    var blob = new Blob([reviewMarkdown(review, ui.settings)], { type: "text/markdown" });
    var a = el("a");
    a.href = URL.createObjectURL(blob);
    a.download = fileName(ui.settings, Date.now());
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(function () {
      URL.revokeObjectURL(a.href);
    }, 0);
  }

  function onClear() {
    var review = ui.store.load();
    var n = review.comments.length;
    var unsent = sentState(review) === "sent" ? "" : " They have not been sent as they are now.";
    if (!window.confirm("Clear the review's " + plural(n, "comment", "comments") + " from this browser?" + unsent)) {
      return;
    }
    ui.store.clear();
    ui.removed = null;
    ui.copyText = null;
    render("close");
  }

  // ---- wiring

  function setup() {
    hideBar();
    var holder = document.querySelector("div.vz-comments[data-vz-comments]");
    var settings = null;
    if (holder) {
      try {
        settings = JSON.parse(holder.getAttribute("data-vz-comments"));
      } catch (e) {
        settings = null;
      }
    }
    ui.settings = settings;
    if (!settings) {
      if (ui.counter) {
        ui.counter.hidden = true;
        ui.panel.hidden = true;
      }
      return;
    }
    var key = KEY_PREFIX + (settings.site || window.location.origin + "/");
    if (!ui.store || ui.store.key !== key) {
      ui.store = new Store(localStorageOrNull(), key);
    }
    ensureFrame();
    // the theme's instant navigation keeps the body: a new page closes the panel, as a reload does
    ui.panel.hidden = true;
    ui.copyText = null;
    render(null);
  }

  document.addEventListener("selectionchange", function () {
    clearTimeout(ui.timer);
    ui.timer = setTimeout(check, SETTLE_MS);
  });
  // a press on the page starts a new selection: the old one's buttons go at once
  document.addEventListener("pointerdown", function (event) {
    if (ui.bar && ui.bar.contains(event.target)) {
      return;
    }
    if ((ui.counter && ui.counter.contains(event.target)) || (ui.panel && ui.panel.contains(event.target))) {
      dismiss();
      return;
    }
    hideBar();
    if (event.pointerType === "mouse") {
      ui.pointerDown = true;
    }
  });
  document.addEventListener("pointerup", function () {
    if (ui.pointerDown) {
      ui.pointerDown = false;
      clearTimeout(ui.timer);
      ui.timer = setTimeout(check, 0);
    }
  });
  document.addEventListener("keydown", function (event) {
    if (event.key !== "Escape") {
      return;
    }
    if (ui.panel && !ui.panel.hidden && ui.panel.contains(document.activeElement)) {
      closePanel();
    } else if (ui.bar) {
      dismiss();
    }
  });
  window.addEventListener("resize", hideBar);
  window.addEventListener("storage", function (event) {
    if (!ui.store || (event.key !== ui.store.key && event.key !== null)) {
      return;
    }
    var active = document.activeElement;
    if (ui.panel && ui.panel.contains(active) && active.tagName === "TEXTAREA") {
      ui.stale = true;
    } else if (ui.settings) {
      render(null);
    }
  });

  if (window.document$ && typeof window.document$.subscribe === "function") {
    window.document$.subscribe(setup);
  } else {
    setup();
  }
})();
