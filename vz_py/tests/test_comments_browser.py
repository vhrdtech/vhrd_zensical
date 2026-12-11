"""Comments and suggestions (COMMENT-1) in a real browser, as a reader uses them: a built test book served locally,
text selected with the mouse, the buttons reached with Tab, a review over two pages kept across a reload, and Send
opening one prefilled GitHub issue. Without Chromium on PATH the tests skip and say so."""

import functools
import http.server
import json
import threading
from urllib.parse import parse_qs, urlsplit

import pytest
from chromium import Chromium, find
from test_comments import SITE, build, write_book, vz_bin

KEY = "vz-comments:" + SITE
EXE = find()
pytestmark = pytest.mark.skipif(EXE is None, reason="skipped: chromium missing")

# the client rectangle of `text` inside the first element `selector` matches: [left, middle, right, middle]
TEXT_AT = """((selector, text) => {
  const root = document.querySelector(selector);
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const i = n.data.indexOf(text);
    if (i < 0) continue;
    const r = document.createRange();
    r.setStart(n, i);
    r.setEnd(n, i + text.length);
    const rects = r.getClientRects();
    const a = rects[0], b = rects[rects.length - 1];
    return [a.left + 1, a.top + a.height / 2, b.right - 1, b.top + b.height / 2];
  }
  return null;
})"""


@pytest.fixture(scope="module")
def site(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    write_book(root, 'vz_comments = { github = "o/demo", labels = ["docs"] }', scripts=True)
    assets = vz_bin(root, "assets")
    assert assets.returncode == 0, assets.stdout + assets.stderr
    run = build(root)
    assert run.returncode == 0, run.stdout + run.stderr
    handler = functools.partial(QuietHandler, directory=str(root / "site"))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}/"
    server.shutdown()


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@pytest.fixture
def browser(tmp_path):
    b = Chromium(EXE, str(tmp_path / "profile"))
    yield b
    b.close()


def select(b, selector, text):
    """Selects `text` with the mouse and waits for the buttons below it"""
    x1, y1, x2, y2 = b.wait(f"{TEXT_AT}({json.dumps(selector)}, {json.dumps(text)})", text)
    b.drag((x1, y1), (x2, y2))
    assert b.js("getSelection().toString()") == text
    b.wait("!!document.querySelector('.vz-comments-bar')", "the buttons below the selection")


def review(b):
    return json.loads(b.js(f"localStorage.getItem({json.dumps(KEY)})") or "null")


def comment(b, selector, text, note):
    select(b, selector, text)
    b.click(".vz-comments-bar button")
    b.wait("document.activeElement.classList.contains('vz-comments-note')", "the new comment's note in focus")
    b.type(note)


def test_a_review_over_two_pages_opens_one_prefilled_issue(site, browser):
    b = browser
    b.open(site + "usage/")
    assert b.js("document.querySelector('.vz-comments-counter').hidden"), "no counter before the first comment"

    comment(b, ".md-content__inner p", "two lines", "Say which lines.")
    comment(b, ".md-content__inner table", "second", "Second what?")
    comment(b, ".md-content__inner .highlight", "run", "Explain run.")
    saved = review(b)
    assert [(c["quote"], c["src"], c["note"]) for c in saved["comments"]] == [
        ("two lines", {"path": "docs/usage.md", "line": 8}, "Say which lines."),
        ("second", {"path": "docs/usage.md", "line": 17}, "Second what?"),
        ("run", {"path": "docs/usage.md", "line": 23}, "Explain run."),
    ]
    first = saved["comments"][0]
    assert first["heading"] == {"id": "usage", "text": "Usage"}
    assert first["link"] == SITE + "usage/#usage:~:text=two%20lines"

    # Suggest a change: the included block's own file; Escape puts the buttons away
    select(b, ".md-content__inner", "Shared text.")
    href = b.js("document.querySelector('.vz-comments-bar a').href")
    assert href == "https://github.com/o/demo/edit/main/docs/parts/shared.md"
    b.key("Escape", "Escape", 27)
    b.wait("!document.querySelector('.vz-comments-bar')", "the buttons gone after Escape")

    b.open(site + "usage/")
    b.wait("document.querySelector('.vz-comments-counter').textContent === 'Review · 3'", "the counter after a reload")

    # the second page, by keyboard: Tab from the selection reaches Comment, Enter adds it
    b.open(site)
    select(b, ".md-content__inner", "Home")
    b.key("Tab", "Tab", 9)
    assert b.js("document.activeElement.textContent") == "Comment"
    b.key("Enter", "Enter", 13, text="\r")
    b.wait("document.activeElement.classList.contains('vz-comments-note')", "the note in focus")
    b.type("Keyboard note.")
    assert b.js("document.querySelector('.vz-comments-counter').textContent") == "Review · 4"

    # a page change through the theme's instant navigation closes the panel, as a reload does
    b.js("document.querySelector('.md-nav a[href$=\"usage/\"]').click()")
    b.wait("document.querySelector('.md-content h1')?.textContent.startsWith('Usage')", "the usage page")
    assert b.js("location.href") == site + "usage/", "instant navigation, no reload"
    assert b.js("document.querySelector('#vz-comments-panel').hidden"), "the panel closed with the page change"
    assert b.js("document.querySelector('.vz-comments-counter').textContent") == "Review · 4"
    b.click(".vz-comments-counter")

    b.call("Fetch.enable", patterns=[{"urlPattern": "https://github.com/*"}])
    b.click(".vz-comments-primary")
    paused = b.event("Fetch.requestPaused")
    b.call("Fetch.failRequest", requestId=paused["requestId"], errorReason="Aborted")
    b.call("Fetch.disable")
    url = urlsplit(paused["request"]["url"])
    q = {k: v[0] for k, v in parse_qs(url.query).items()}
    assert (url.netloc, url.path) == ("github.com", "/o/demo/issues/new")
    assert q["title"] == "Review of Demo book: 4 comments"
    assert q["labels"] == "docs"
    body = q["body"]
    assert body.startswith(f"Review of Demo book ({SITE}): 4 comments on 2 pages.\n"), body
    for part in (
        "### 1. Usage",
        "> two lines",
        "[docs/usage.md:8](https://github.com/o/demo/blob/main/docs/usage.md?plain=1#L8)",
        "Say which lines.",
        "[docs/usage.md:23](https://github.com/o/demo/blob/main/docs/usage.md?plain=1#L23)",
        "### 4. Demo",
        SITE + "#demo:~:text=Home",
        "Keyboard note.",
    ):
        assert part in body, part

    b.open(site)
    sent = review(b)
    assert len(sent["comments"]) == 4, "sending deletes nothing"
    assert sent["sentAt"] is not None

    # Clear asks first; no keeps the review
    b.click(".vz-comments-counter")
    b.wait("document.querySelector('.vz-comments-status').textContent.startsWith('Sent ')", "the sent state")
    b.click(".vz-comments-actions button:last-child", opens_dialog=True)
    assert "Clear the review's 4 comments" in b.event("Page.javascriptDialogOpening")["message"]
    b.call("Page.handleJavaScriptDialog", accept=False)
    assert len(review(b)["comments"]) == 4
    b.click(".vz-comments-actions button:last-child", opens_dialog=True)
    b.event("Page.javascriptDialogOpening")
    b.call("Page.handleJavaScriptDialog", accept=True)
    b.wait(f"localStorage.getItem({json.dumps(KEY)}) === null", "the review cleared")


def test_a_failing_storage_is_said_before_the_reader_writes(site, browser):
    b = browser
    b.call(
        "Page.addScriptToEvaluateOnNewDocument",
        source="Object.defineProperty(window, 'localStorage', {get() { throw new DOMException('no', 'SecurityError'); }});",
    )
    b.open(site + "usage/")
    b.wait("!document.querySelector('.vz-comments-counter').hidden", "the counter shown at once")
    select(b, ".md-content__inner p", "two lines")
    b.click(".vz-comments-bar button")
    warn = b.wait("document.querySelector('.vz-comments-warn')?.textContent", "the warning")
    assert "keeps nothing for this site" in warn
    assert b.js("document.activeElement.classList.contains('vz-comments-note')"), "the note is ready to write"


def test_a_dismissed_bar_stays_away_for_that_selection(site, browser):
    b = browser
    b.open(site + "usage/")
    comment(b, ".md-content__inner p", "two lines", "A note.")
    b.key("Escape", "Escape", 27)
    b.wait("document.querySelector('#vz-comments-panel').hidden", "the panel closed")
    select(b, ".md-content__inner table", "second")
    b.key("Escape", "Escape", 27)
    b.wait("!document.querySelector('.vz-comments-bar')", "the buttons gone after Escape")

    # a press on the counter is no new selection: the page's timers run out, the buttons stay away
    b.click(".vz-comments-counter")
    b.wait("!document.querySelector('#vz-comments-panel').hidden", "the panel open")
    b.call("Emulation.setVirtualTimePolicy", policy="advance", budget=2000)
    b.event("Emulation.virtualTimeBudgetExpired")
    assert b.js("getSelection().toString()") == "second", "the selection is still there"
    assert not b.js("!!document.querySelector('.vz-comments-bar')"), "the buttons stay away"
