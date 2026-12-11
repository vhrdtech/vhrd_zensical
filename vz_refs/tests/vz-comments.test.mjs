// Tests of assets/vz-comments.js: text fragments, the review kept in a fake localStorage, its Markdown and the form's
// address. `node --test vz_refs/tests/vz-comments.test.mjs` or `deno test -A ...` (`just test-js`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SCRIPT = readFileSync(new URL("../assets/vz-comments.js", import.meta.url), "utf8");

// the script's pure parts, loaded with no page; `globals` replace the context's own
function load(globals = {}) {
  const window = {};
  vm.runInNewContext(SCRIPT, { window, ...globals });
  return window.vzComments;
}

const vz = load();

// a value from the script's context as one of this one: arrays there have another Array.prototype
const plain = (v) => JSON.parse(JSON.stringify(v));

// a localStorage stand-in; `failAt`: the setItem call (1-based) that throws, as a full or closed storage does
function storage({ failAt = 0, items = {} } = {}) {
  const map = new Map(Object.entries(items));
  let sets = 0;
  return {
    map,
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem(k, v) {
      sets += 1;
      if (failAt && sets >= failAt) throw new Error("QuotaExceededError");
      map.set(k, String(v));
    },
    removeItem: (k) => map.delete(k),
  };
}

const GITHUB = {
  github: "o/demo",
  labels: ["docs", "from readers"],
  edit: "https://github.com/o/demo/edit/main/",
  view: "https://github.com/o/demo/blob/main/",
  site: "https://books.example/demo/",
  book: "Demo book",
  url: "usage/",
  file: "docs/usage.md",
};

function comment(page, quote, note = "", line = 7) {
  return {
    page: `https://books.example/demo/${page}/`,
    title: page === "usage" ? "Usage" : "Tracks",
    heading: { id: "setup", text: "Setup" },
    quote,
    link: `https://books.example/demo/${page}/#setup:~:text=${encodeURIComponent(quote)}`,
    src: { path: `docs/${page}.md`, line },
    note,
  };
}

// ---- text fragments

test("a short selection is its fragment whole, cut words completed", () => {
  assert.equal(vz.textDirective("ick brown f", "The qu", "ox jumps.", ""), "text=quick%20brown%20fox");
  assert.equal(vz.expand("ick brown f", "The qu", "ox jumps.").quote, "quick brown fox");
});

test("a long selection is a start and an end of four words", () => {
  const quote = "one two three four five six seven eight nine ten eleven twelve";
  assert.equal(vz.textDirective(quote, "", "", ""), "text=one%20two%20three%20four,nine%20ten%20eleven%20twelve");
});

test("a selection over blocks takes its start from the first and its end from the last", () => {
  assert.equal(vz.textDirective("Shared text.\n\nShared heading", "", "", ""), "text=Shared%20text,Shared%20heading");
});

test("dashes, commas and ampersands are escaped in a term", () => {
  assert.equal(vz.textDirective("a-b, c & d", "", "", ""), "text=a%2Db%2C%20c%20%26%20d");
});

test("a repeated start gets the words around it", () => {
  const page = "Run the build. Then run the build again.";
  assert.equal(
    vz.textDirective("the build", "Then run ", " again.", page),
    "text=Then%20run-,the%20build,-again",
  );
  assert.equal(vz.textDirective("the build", "Then run ", " again.", "Then run the build again."), "text=the%20build");
});

test("unicode: Cyrillic words complete, CJK and emoji stay as selected", () => {
  assert.equal(vz.expand("ивет ми", "Пр", "р", "").quote, "Привет мир");
  assert.equal(vz.textDirective("ивет ми", "Пр", "р", ""), "text=" + encodeURIComponent("Привет мир"));
  const cjk = vz.textDirective("日本語", "これは", "です", "");
  assert.ok(cjk.startsWith("text=%E"), cjk);
  assert.equal(vz.textDirective("ok 🎉 done", "", "", ""), "text=ok%20%F0%9F%8E%89%20done");
});

test("without Intl.Segmenter the words still complete", () => {
  const old = load({ Intl: {} });
  assert.equal(old.expand("ick brown f", "The qu", "ox").quote, "quick brown fox");
  assert.equal(old.textDirective("ивет", "Пр", "", ""), "text=" + encodeURIComponent("Привет"));
});

test("a spot is the page, the heading's id and the directive", () => {
  assert.equal(vz.spotLink("https://x.org/a/", "setup", "text=b"), "https://x.org/a/#setup:~:text=b");
  assert.equal(vz.spotLink("https://x.org/a/", "", "text=b"), "https://x.org/a/#:~:text=b");
  assert.equal(vz.spotLink("https://x.org/a/", "setup", ""), "https://x.org/a/#setup");
});

// ---- the review

test("a comment is saved at once and is there after a reload", () => {
  const s = storage();
  const store = new vz.Store(s, "vz-comments:https://books.example/demo/");
  assert.equal(store.problem, null);
  store.update((r) => vz.addComment(r, comment("usage", "the build")), 1000);
  const again = new vz.Store(s, "vz-comments:https://books.example/demo/");
  const r = again.load();
  assert.equal(r.comments.length, 1);
  assert.equal(r.comments[0].quote, "the build");
  assert.equal(r.comments[0].id, "c1");
  assert.equal(s.map.has("vz-comments:https://books.example/demo/:probe"), false, "the probe is removed");
});

test("each change of a note is saved, and a change from another tab is kept", () => {
  const s = storage();
  const tab1 = new vz.Store(s, "k");
  const tab2 = new vz.Store(s, "k");
  tab1.update((r) => vz.addComment(r, comment("usage", "one")), 1);
  tab2.update((r) => vz.addComment(r, comment("tracks", "two")), 2);
  tab1.update((r) => vz.setNote(r, "c1", "F"), 3);
  tab1.update((r) => vz.setNote(r, "c1", "Fix"), 4);
  const r = new vz.Store(s, "k").load();
  assert.deepEqual(
    plain(r.comments.map((c) => [c.id, c.note])),
    [["c1", "Fix"], ["c2", ""]],
  );
});

test("books on one origin keep separate reviews", () => {
  const s = storage();
  new vz.Store(s, "vz-comments:https://x.org/a/").update((r) => vz.addComment(r, comment("usage", "a")), 1);
  assert.equal(new vz.Store(s, "vz-comments:https://x.org/b/").load().comments.length, 0);
});

test("a removed comment comes back in its place", () => {
  const store = new vz.Store(storage(), "k");
  for (const q of ["a", "b", "c"]) store.update((r) => vz.addComment(r, comment("usage", q)), 1);
  let removed = null;
  store.update((r) => (removed = vz.removeComment(r, "c2")), 2);
  assert.deepEqual(plain(store.load().comments.map((c) => c.quote)), ["a", "c"]);
  store.update((r) => vz.restoreComment(r, removed), 3);
  assert.deepEqual(plain(store.load().comments.map((c) => c.quote)), ["a", "b", "c"]);
  store.update((r) => vz.addComment(r, comment("usage", "d")), 4);
  assert.equal(store.load().comments[3].id, "c4", "ids are never reused");
});

test("sending marks the review sent and keeps it; an edit after it shows", () => {
  const store = new vz.Store(storage(), "k");
  store.update((r) => vz.addComment(r, comment("usage", "a")), 10);
  assert.equal(vz.sentState(store.load()), "");
  store.update((r) => vz.markSent(r, 20), 20, true);
  assert.equal(vz.sentState(store.load()), "sent");
  assert.equal(store.load().comments.length, 1, "sending deletes nothing");
  store.update((r) => vz.setNote(r, "c1", "more"), 30);
  assert.equal(vz.sentState(store.load()), "changed");
  store.update((r) => vz.markSent(r, 40), 40, true);
  assert.equal(vz.sentState(store.load()), "sent");
  store.clear();
  assert.equal(store.load().comments.length, 0);
});

test("a review holds at most COMMENTS_MAX comments", () => {
  const store = new vz.Store(storage(), "k");
  let added = true;
  for (let i = 0; i <= vz.COMMENTS_MAX; i++) store.update((r) => (added = vz.addComment(r, comment("usage", "q"))), i);
  assert.equal(added, false);
  assert.equal(store.load().comments.length, vz.COMMENTS_MAX);
});

// ---- failing storage

test("no storage: the problem is known before the first comment, and comments live in memory", () => {
  const store = new vz.Store(null, "k");
  assert.equal(store.problem, vz.PROBLEMS.none);
  store.update((r) => vz.addComment(r, comment("usage", "a")), 1);
  assert.equal(store.load().comments.length, 1);
});

test("a storage that refuses writes is found by the probe", () => {
  const store = new vz.Store(storage({ failAt: 1 }), "k");
  assert.equal(store.problem, vz.PROBLEMS.none);
});

test("a full storage: the write fails, the problem is said and the comment stays in memory", () => {
  const s = storage({ failAt: 3 });
  const store = new vz.Store(s, "k");
  store.update((r) => vz.addComment(r, comment("usage", "a")), 1);
  assert.equal(store.problem, null);
  store.update((r) => vz.addComment(r, comment("usage", "b")), 2);
  assert.equal(store.problem, vz.PROBLEMS.write);
  assert.deepEqual(plain(store.load().comments.map((c) => c.quote)), ["a", "b"]);
  assert.equal(JSON.parse(s.map.get("k")).comments.length, 1, "the saved review is the last one saved");
});

test("a saved review this script cannot read is left untouched", () => {
  const s = storage({ items: { k: "{not json" } });
  const store = new vz.Store(s, "k");
  assert.equal(store.problem, vz.PROBLEMS.unreadable);
  store.update((r) => vz.addComment(r, comment("usage", "a")), 1);
  store.clear();
  assert.equal(s.map.get("k"), "{not json");
});

// ---- the review as Markdown and the form's address

function review(...comments) {
  const store = new vz.Store(storage(), "k");
  for (const c of comments) store.update((r) => vz.addComment(r, c), 1);
  return store.load();
}

test("the Markdown groups by page and carries link, heading, quote, source and note", () => {
  const r = review(comment("usage", "a\nb", "Say more."), comment("tracks", "c", "", 3), comment("usage", "d"));
  const md = vz.reviewMarkdown(r, GITHUB);
  assert.equal(
    md,
    [
      "Review of Demo book (https://books.example/demo/): 3 comments on 2 pages.",
      "",
      "### 1. Usage › Setup",
      "",
      "https://books.example/demo/usage/#setup:~:text=a%0Ab",
      "",
      "> a",
      "> b",
      "",
      "Source: [docs/usage.md:7](https://github.com/o/demo/blob/main/docs/usage.md?plain=1#L7)",
      "",
      "Say more.",
      "",
      "### 2. Usage › Setup",
      "",
      "https://books.example/demo/usage/#setup:~:text=d",
      "",
      "> d",
      "",
      "Source: [docs/usage.md:7](https://github.com/o/demo/blob/main/docs/usage.md?plain=1#L7)",
      "",
      "_No note._",
      "",
      "### 3. Tracks › Setup",
      "",
      "https://books.example/demo/tracks/#setup:~:text=c",
      "",
      "> c",
      "",
      "Source: [docs/tracks.md:3](https://github.com/o/demo/blob/main/docs/tracks.md?plain=1#L3)",
      "",
      "_No note._",
      "",
    ].join("\n"),
  );
  assert.equal(vz.reviewTitle(r, GITHUB), "Review of Demo book: 3 comments");
});

test("a GitHub review opens a new issue with title, body and labels", () => {
  const r = review(comment("usage", "Ünïcode — “quotes”", "note & more"));
  const plan = vz.sendPlan(r, GITHUB);
  assert.equal(plan.clipboard, null);
  const url = new URL(plan.url);
  assert.equal(url.origin + url.pathname, "https://github.com/o/demo/issues/new");
  assert.equal(url.searchParams.get("title"), "Review of Demo book: 1 comment");
  assert.equal(url.searchParams.get("body"), vz.reviewMarkdown(r, GITHUB));
  assert.ok(url.searchParams.get("body").includes("> Ünïcode — “quotes”"));
  assert.equal(url.searchParams.get("labels"), "docs,from readers");
});

test("a Discourse review opens a new topic in its category", () => {
  const s = { discourse: "https://forum.example", category: "docs/demo", site: GITHUB.site, book: "Demo book" };
  const r = review(comment("usage", "a"));
  const url = new URL(vz.sendPlan(r, s).url);
  assert.equal(url.origin + url.pathname, "https://forum.example/new-topic");
  assert.equal(url.searchParams.get("category"), "docs/demo");
  assert.ok(url.searchParams.get("body").includes("`docs/usage.md:7`"), "no file view: the source as code");
});

test("over the address limit the review goes to the clipboard and the form says to paste it", () => {
  const long = "word ".repeat(400);
  const r = review(comment("usage", long, "n1"), comment("usage", long, "n2"), comment("tracks", long, "n3"));
  const plan = vz.sendPlan(r, GITHUB);
  assert.ok(plan.url.length <= vz.ADDRESS_CHARS_MAX, `${plan.url.length}`);
  assert.equal(plan.clipboard, vz.reviewMarkdown(r, GITHUB));
  const body = new URL(plan.url).searchParams.get("body");
  assert.ok(body.startsWith("Review of Demo book (https://books.example/demo/): 3 comments on 2 pages."), body);
  assert.ok(body.includes("on the clipboard: paste them here"), body);
});

test("unicode counts as its encoded length against the limit", () => {
  // 1000 CJK characters: 1000 in the text, 9000 encoded
  const r = review(comment("usage", "日".repeat(1000)));
  assert.notEqual(vz.sendPlan(r, GITHUB).clipboard, null);
});

test("Suggest a change opens the block's own file, or the page's", () => {
  assert.equal(vz.editLink(GITHUB, { path: "docs/parts/shared.md", line: 3 }), "https://github.com/o/demo/edit/main/docs/parts/shared.md");
  assert.equal(vz.editLink(GITHUB, null), "https://github.com/o/demo/edit/main/docs/usage.md");
});

test("a download is named after the book and the day", () => {
  assert.equal(vz.fileName({ book: "Demo book: Ünï" }, Date.UTC(2026, 11, 11, 15)), "demo-book-ünï-review-2026-12-11.md");
  assert.equal(vz.fileName({}, 0), "book-review-1970-01-01.md");
});

test("with no page the script only sets up its pure parts", () => {
  assert.equal(typeof vz.sendPlan, "function");
});
