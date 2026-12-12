"""A transcript's and a recording's ANSI colours (CAST-2) on a built test book in a real browser: the transcript's
`console` block and the player show green and bold in the page's code colours, one set for the light scheme and one
for the dark, and a playing recording follows the reader's switch between them. Without Chromium on PATH the tests
skip and say so."""

import functools
import http.server
import json
import threading

import pytest
from chromium import Chromium, find
from test_comments import build, vz_bin

EXE = find()
pytestmark = pytest.mark.skipif(EXE is None, reason="skipped: chromium missing")

# GitHub's terminal green, as vz-casts.css gives it to each scheme
GREEN = {"default": "rgb(17, 99, 41)", "slate": "rgb(63, 185, 80)"}

PAGE = """---
level: basic
---

# Power

/// cast | `pw power watch`: the rails
    recording: docs/casts/w.cast
    transcript: docs/casts/w.txt
///
"""

TRANSCRIPT = "$ pw power watch\n\x1b[1mrail\x1b[0m  \x1b[32mok\x1b[0m\n"

# the line once, then a minute of empty output, so the screen holds it while the test reads the colours
RECORDING = "\n".join(
    [
        json.dumps({"version": 2, "width": 40, "height": 4}),
        json.dumps([0.1, "o", "\x1b[1mrail\x1b[0m  \x1b[32mok\x1b[0m\r\n"]),
        *(json.dumps([1.0 + i, "o", ""]) for i in range(60)),
    ]
)

BOOK = """[project]
site_name = "Demo book"
nav = ["index.md"]
extra_css = ["stylesheets/vz-code.css", "stylesheets/vz-casts.css"]
extra_javascript = ["javascripts/vz-casts.js"]

[[project.theme.palette]]
media = "(prefers-color-scheme: light)"
scheme = "default"
toggle = { icon = "lucide/sun", name = "Switch to dark mode" }

[[project.theme.palette]]
media = "(prefers-color-scheme: dark)"
scheme = "slate"
toggle = { icon = "lucide/moon", name = "Switch to light mode" }

[project.markdown_extensions]
md_in_html = {}
"pymdownx.highlight" = { extend_pygments_lang = [{ name = "console", lang = "vz-console" }] }
"pymdownx.superfences" = {}
"vhrd_zensical.casts" = {}
"""

# the computed colour and weight of the first element under `root` whose own text, trimmed, is `text`
STYLE_OF = """((root, text) => {
  for (const e of document.querySelectorAll(root + " *")) {
    if (e.children.length === 0 && e.textContent.trim() === text) {
      const s = getComputedStyle(e);
      return [s.color, Number(s.fontWeight) >= 600];
    }
  }
  return null;
})"""


@pytest.fixture(scope="module")
def site(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    (root / "docs" / "casts").mkdir(parents=True)
    (root / "docs" / "index.md").write_text(PAGE)
    (root / "docs" / "casts" / "w.txt").write_text(TRANSCRIPT)
    (root / "docs" / "casts" / "w.cast").write_text(RECORDING + "\n")
    (root / "zensical.toml").write_text(BOOK)
    assets = vz_bin(root, "assets")
    assert assets.returncode == 0, assets.stdout + assets.stderr
    run = build(root)
    assert run.returncode == 0, run.stdout + run.stderr
    handler = functools.partial(QuietHandler, directory=str(root / "site"))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}/", root / "site"
    server.shutdown()


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@pytest.fixture
def browser(tmp_path):
    b = Chromium(EXE, str(tmp_path / "profile"))
    yield b
    b.close()


def style(b, root, text):
    return b.js(f"JSON.stringify({STYLE_OF}({json.dumps(root)}, {json.dumps(text)}))")


def scheme(b, name):
    b.js(f"document.body.setAttribute('data-md-color-scheme', {json.dumps(name)})")


def test_the_built_transcript_carries_spans_not_escapes(site):
    _, out = site
    html = (out / "index.html").read_text()
    assert '<span class="vz-ansi vz-ansi-fg2">ok</span>' in html
    assert '<span class="vz-ansi vz-ansi-bold">rail</span>' in html
    assert "\x1b" not in html


def test_transcript_and_player_show_the_colours_in_both_schemes(site, browser):
    url, _ = site
    b = browser
    b.open(url)
    b.wait("!!document.querySelector('.vz-cast-live')", "the player in place of the transcript")
    for name, green in GREEN.items():
        scheme(b, name)
        assert json.loads(style(b, ".vz-cast-transcript", "ok")) == [green, False], name
        assert json.loads(style(b, ".vz-cast-transcript", "rail"))[1] is True, name
        player_ok = f"{STYLE_OF}('.vz-cast-player', 'ok')"
        b.wait(
            f"({player_ok} || [])[0] === {json.dumps(green)}",
            f"the recording's green in the {name} scheme",
        )
        assert json.loads(style(b, ".vz-cast-player", "rail"))[1] is True, name
