// Tests of assets/vz-casts.js on a small fake page: `node --test vz_refs/tests/vz-casts.test.mjs` (`just test-js`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SCRIPT = readFileSync(new URL("../assets/vz-casts.js", import.meta.url), "utf8");
const SRC = "https://x.test/book/javascripts/vz-casts.js";

function element(tag, attrs = {}) {
  return {
    tagName: tag.toUpperCase(),
    attrs: { ...attrs },
    children: [],
    hidden: false,
    className: "",
    classList: {
      set: new Set(),
      add(c) { this.set.add(c); },
      contains(c) { return this.set.has(c); },
    },
    get firstChild() { return this.children[0] ?? null; },
    getAttribute(name) { return name in this.attrs ? this.attrs[name] : null; },
    setAttribute(name, value) { this.attrs[name] = String(value); },
    appendChild(child) { this.children.push(child); return child; },
    replaceChild(child, old) {
      this.children[this.children.indexOf(old)] = child;
      return old;
    },
    insertBefore(child, before) {
      const i = this.children.indexOf(before);
      this.children.splice(i < 0 ? this.children.length : i, 0, child);
      return child;
    },
    querySelector(sel) {
      if (sel === ".vz-cast-transcript") return this.transcript ?? null;
      if (sel === ".vz-cast-player") return this.children.find((c) => c.className === "vz-cast-player") ?? null;
      return null;
    },
  };
}

// A page at `href` with `casts` recording figures. `wide`, `calm`: the media queries' answers. `document$`: instant
// navigation's page stream. `currentScript`: false for a script the browser does not name as current.
function page({ href = "https://x.test/book/power/", casts = 1, font = ' "Roboto Mono", monospace ', wide = true, calm = false, instant = false, observer = true, currentScript = true } = {}) {
  const figures = Array.from({ length: casts }, (_, i) => {
    const f = element("figure", { "data-vz-cast": `../casts/run${i}.cast` });
    f.transcript = element("div", { class: "vz-cast-transcript" });
    f.children.push(f.transcript);
    return f;
  });
  const head = element("head");
  const body = element("body");
  const observed = new Set();
  let observerFn = null;
  let observerOptions = null;
  const created = [];
  const media = { "(min-width: 40rem)": wide, "(prefers-reduced-motion: reduce)": calm };
  const disposed = [];
  let mutationFn = null;
  let mutationTarget = null;
  let mutationOptions = null;
  const window = {
    matchMedia: (q) => ({ matches: media[q] ?? false }),
    getComputedStyle: () => ({ getPropertyValue: (n) => (n === "--md-code-font-family" ? font : "") }),
  };
  window.MutationObserver = class {
    constructor(fn) { mutationFn = fn; }
    observe(target, options) { mutationTarget = target; mutationOptions = options; }
  };
  if (observer) {
    window.IntersectionObserver = class {
      constructor(fn, options) { observerFn = fn; observerOptions = options; }
      observe(el) { observed.add(el); }
      unobserve(el) { observed.delete(el); }
    };
  }
  let subscriber = null;
  if (instant) window.document$ = { subscribe(fn) { subscriber = fn; fn(); } };
  const document = {
    readyState: "complete",
    baseURI: href,
    currentScript: currentScript ? { src: SRC } : null,
    head,
    body,
    createElement: (tag) => element(tag),
    querySelector: (sel) => {
      if (sel === 'script[src*="vz-casts.js"]') return { src: SRC };
      if (sel === "link[data-vz-cast-style]") return head.children.find((c) => c.getAttribute("data-vz-cast-style") !== null) ?? null;
      return null;
    },
    querySelectorAll: (sel) => {
      if (sel === "figure.vz-cast[data-vz-cast]") return figures;
      if (sel === "figure.vz-cast-live") return figures.filter((f) => f.classList.contains("vz-cast-live"));
      return [];
    },
    addEventListener: () => {},
  };
  vm.runInNewContext(SCRIPT, { window, document, URL, Promise, Error });
  const p = {
    figures, head, body, observed, created, media, disposed,
    watched: () => [mutationTarget, mutationOptions],
    options: () => observerOptions,
    // the figures come into view (or leave it)
    see: (els = figures, isIntersecting = true) => observerFn(els.map((target) => ({ target, isIntersecting }))),
    // the player's stylesheet in the head finishes loading, or fails
    loadStyle: async (ok = true) => {
      const link = head.children.find((c) => c.tagName === "LINK");
      if (ok) link.onload();
      else link.onerror(new Error("404"));
      await new Promise((r) => setTimeout(r, 0));
    },
    // the player's script finishes loading, or fails; `style`: its stylesheet loads too
    loadPlayer: async (ok = true, style = true) => {
      if (style) head.children.filter((c) => c.tagName === "LINK").forEach((link) => link.onload());
      const script = body.children.find((c) => c.tagName === "SCRIPT");
      if (ok) {
        window.AsciinemaPlayer = {
          create: (src, mount, opts) => {
            const n = created.push({ src, mount, opts });
            return { getCurrentTime: () => 4.5, dispose: () => disposed.push(n - 1) };
          },
        };
        script.onload();
      } else {
        script.onerror(new Error("404"));
      }
      await new Promise((r) => setTimeout(r, 0));
    },
    // instant navigation loads a page with `more` figures; it swaps the head, which drops what the script added there
    navigate: (more) => { head.children.length = 0; figures.push(...more); subscriber(); },
    // the reader switches between light and dark
    switchScheme: async () => {
      mutationFn([{ type: "attributes", attributeName: "data-md-color-scheme" }]);
      await new Promise((r) => setTimeout(r, 0));
    },
  };
  return p;
}

test("a recording is watched once it is on the page, and nothing loads before it comes into view", () => {
  const p = page({ casts: 2 });
  assert.equal(p.observed.size, 2);
  assert.deepEqual({ ...p.options() }, { rootMargin: "200px" });
  assert.equal(p.body.children.length, 0);
  assert.equal(p.head.children.length, 0);
  assert.equal(p.figures[0].getAttribute("data-vz-cast-url"), "https://x.test/book/casts/run0.cast");
});

test("in view on a wide screen, the player loads once and replaces the transcript", async () => {
  const p = page({ casts: 2 });
  p.see();
  assert.equal(p.body.children.length, 1, "one player script for the page");
  assert.equal(p.body.children[0].src, "https://x.test/book/javascripts/vz-asciinema-player.js");
  assert.equal(p.head.children[0].href, "https://x.test/book/stylesheets/vz-asciinema-player.css");
  assert.equal(p.head.children[0].rel, "stylesheet");
  await p.loadPlayer();
  assert.equal(p.created.length, 2);
  const [first] = p.created;
  assert.equal(first.src, "https://x.test/book/casts/run0.cast");
  assert.deepEqual({ ...first.opts }, {
    theme: "vz", fit: "width", autoPlay: true, loop: true, idleTimeLimit: 2,
    terminalFontFamily: '"Roboto Mono", monospace',
  });
  assert.equal(first.mount.className, "vz-cast-player");
  assert.equal(p.figures[0].children[0], first.mount, "the player goes first in the figure");
  assert.equal(p.figures[0].transcript.hidden, true);
  assert.ok(p.figures[0].classList.contains("vz-cast-live"));
  assert.equal(p.observed.size, 0);
});

test("a narrow screen keeps the transcript and plays once it is wide and the figure is in view again", async () => {
  const p = page({ wide: false });
  p.see();
  assert.equal(p.body.children.length, 0);
  assert.equal(p.observed.size, 1);
  p.media["(min-width: 40rem)"] = true;
  p.see();
  await p.loadPlayer();
  assert.equal(p.created.length, 1);
});

test("a figure out of view is left alone", () => {
  const p = page();
  p.see(p.figures, false);
  assert.equal(p.body.children.length, 0);
  assert.equal(p.figures[0].transcript.hidden, false);
});

test("reduced motion, no IntersectionObserver or no recording on the page load nothing", () => {
  for (const options of [{ calm: true }, { observer: false }, { casts: 0 }]) {
    const p = page(options);
    assert.equal(p.observed.size, 0, JSON.stringify(options));
    assert.equal(p.figures.every((f) => f.getAttribute("data-vz-cast-url") === null), true);
  }
});

test("a player that fails to load keeps the transcript", async () => {
  const p = page();
  p.see();
  await p.loadPlayer(false);
  assert.equal(p.created.length, 0);
  assert.equal(p.figures[0].transcript.hidden, false);
});

test("a player starts only once its stylesheet has loaded", async () => {
  const p = page();
  p.see();
  await p.loadPlayer(true, false);
  assert.equal(p.created.length, 0, "unstyled, the player would measure its cells wrong");
  assert.equal(p.figures[0].transcript.hidden, false);
  await p.loadStyle();
  assert.equal(p.created.length, 1);
  assert.equal(p.figures[0].transcript.hidden, true);
});

test("a stylesheet that fails to load keeps the transcript", async () => {
  const p = page();
  p.see();
  await p.loadPlayer(true, false);
  await p.loadStyle(false);
  assert.equal(p.created.length, 0);
  assert.equal(p.figures[0].transcript.hidden, false);
});

test("the script finds itself by its tag when the browser names no current script", () => {
  const p = page({ currentScript: false });
  p.see();
  assert.equal(p.body.children[0].src, "https://x.test/book/javascripts/vz-asciinema-player.js");
});

test("instant navigation's next page is scanned, and a figure already seen is not watched twice", async () => {
  const p = page({ instant: true });
  assert.equal(p.observed.size, 1);
  const next = element("figure", { "data-vz-cast": "other.cast" });
  next.transcript = element("div");
  p.navigate([next]);
  assert.equal(p.observed.size, 2);
  assert.equal(next.getAttribute("data-vz-cast-url"), "https://x.test/book/power/other.cast");
  p.see();
  await p.loadPlayer();
  assert.equal(p.created.length, 2);
});

test("a recording on a page instant navigation loads adds the player's stylesheet again, once", async () => {
  const p = page({ instant: true });
  p.see();
  await p.loadPlayer();
  assert.equal(p.head.children.length, 1);
  const next = [element("figure", { "data-vz-cast": "a.cast" }), element("figure", { "data-vz-cast": "b.cast" })];
  for (const f of next) f.transcript = element("div");
  p.navigate(next);
  assert.equal(p.head.children.length, 0, "the swapped head holds no stylesheet");
  p.see(next);
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(p.created.length, 1, "the next page's players wait for the stylesheet");
  await p.loadStyle();
  assert.equal(p.created.length, 3);
  assert.equal(p.head.children.length, 1, "one stylesheet for both recordings");
  assert.equal(p.head.children[0].href, "https://x.test/book/stylesheets/vz-asciinema-player.css");
  assert.equal(p.body.children.filter((c) => c.tagName === "SCRIPT").length, 1, "the player's script loads once");
});

test("a page without a code font variable leaves the player's own font", async () => {
  const p = page({ font: "" });
  p.see();
  await p.loadPlayer();
  assert.equal("terminalFontFamily" in p.created[0].opts, false);
});

test("a switch between light and dark starts each playing recording again where it was", async () => {
  const p = page({ casts: 2 });
  p.see([p.figures[0]]);
  await p.loadPlayer();
  const [target, options] = p.watched();
  assert.equal(target, p.body);
  assert.deepEqual({ ...options, attributeFilter: [...options.attributeFilter] }, {
    attributes: true, attributeFilter: ["data-md-color-scheme"],
  });
  await p.switchScheme();
  assert.deepEqual(p.disposed, [0], "the first player is let go, the figure not playing is left alone");
  assert.equal(p.created.length, 2);
  const again = p.created[1];
  assert.equal(again.src, "https://x.test/book/casts/run0.cast");
  assert.equal(again.opts.startAt, 4.5);
  assert.equal(p.figures[0].children[0], again.mount, "the new player takes the old one's place");
  assert.equal(p.figures[0].children.filter((c) => c.className === "vz-cast-player").length, 1);
  assert.equal(p.figures[0].transcript.hidden, true);
});
