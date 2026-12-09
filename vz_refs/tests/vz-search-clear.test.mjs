// Tests of assets/vz-search-clear.js on a small fake page: `node --test vz_refs/tests/vz-search-clear.test.mjs` (`just test-js`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SCRIPT = readFileSync(new URL("../assets/vz-search-clear.js", import.meta.url), "utf8");

// a page at `href` with `marks` highlighted words; `late`: the marks arrive after the script ran
function page(href, { marks = 0, late = false } = {}) {
  const listeners = {};
  const replaced = [];
  let markList = [];
  const makeMarks = () =>
    Array.from({ length: marks }, (_, i) => ({
      textContent: `word${i}`,
      replaceWith(node) {
        replaced.push(node.data);
        markList = markList.filter((m) => m !== this);
      },
    }));
  if (!late) markList = makeMarks();
  const inserted = [];
  const content = { prepend: (b) => inserted.push(b) };
  let observerFn = null;
  let observing = false;
  const document = {
    body: {},
    querySelector: (sel) => (sel === "mark[data-md-highlight]" ? markList[0] ?? null : sel === ".md-content__inner" ? content : null),
    querySelectorAll: (sel) => (sel === "mark[data-md-highlight]" ? [...markList] : []),
    createTextNode: (data) => ({ data }),
    createElement: () => {
      const b = {
        listeners: {},
        removed: false,
        addEventListener(t, fn) { this.listeners[t] = fn; },
        remove() { this.removed = true; },
      };
      return b;
    },
    addEventListener: (type, fn) => (listeners[type] ??= []).push(fn),
    removeEventListener: (type, fn) => (listeners[type] = (listeners[type] ?? []).filter((f) => f !== fn)),
  };
  const history = { state: null, urls: [], replaceState(s, t, u) { this.urls.push(String(u)); } };
  class MutationObserver {
    constructor(fn) { observerFn = fn; }
    observe() { observing = true; }
    disconnect() { observing = false; }
  }
  const window = { location: { href } };
  vm.runInNewContext(SCRIPT, { document, window, history, URL, MutationObserver });
  return {
    inserted, replaced, history,
    button: () => inserted[0],
    esc: () => (listeners.keydown ?? []).forEach((fn) => fn({ key: "Escape" })),
    other: () => (listeners.keydown ?? []).forEach((fn) => fn({ key: "r" })),
    keyListeners: () => (listeners.keydown ?? []).length,
    observing: () => observing,
    land: () => { markList = makeMarks(); observerFn(); },
  };
}

test("a page without ?h= gets no button", () => {
  const p = page("https://x.test/a/", { marks: 2 });
  assert.equal(p.inserted.length, 0);
  assert.equal(p.keyListeners(), 0);
});

test("a page with ?h= and marks gets the button", () => {
  const p = page("https://x.test/a/?h=foo", { marks: 2 });
  assert.equal(p.inserted.length, 1);
  assert.equal(p.button().className, "vz-search-clear");
  assert.equal(p.button().type, "button");
});

test("the button removes the marks and ?h= and itself", () => {
  const p = page("https://x.test/a/?h=foo&x=1#top", { marks: 2 });
  p.button().listeners.click();
  assert.deepEqual(p.replaced, ["word0", "word1"]);
  assert.equal(p.history.urls[0], "https://x.test/a/?x=1#top");
  assert.equal(p.button().removed, true);
  assert.equal(p.keyListeners(), 0);
});

test("Esc does the same, another key nothing", () => {
  const p = page("https://x.test/a/?h=foo", { marks: 1 });
  p.other();
  assert.equal(p.history.urls.length, 0);
  p.esc();
  assert.deepEqual(p.replaced, ["word0"]);
  assert.equal(p.history.urls[0], "https://x.test/a/");
  assert.equal(p.button().removed, true);
});

test("marks that arrive later show the button once and stop the observer", () => {
  const p = page("https://x.test/a/?h=foo", { marks: 1, late: true });
  assert.equal(p.inserted.length, 0);
  assert.equal(p.observing(), true);
  p.land();
  assert.equal(p.inserted.length, 1);
  assert.equal(p.observing(), false);
});
