"""The per-command copy buttons (THEME-7) in a real browser, on a built test book: a `console` block with several
commands gets one button per command that copies that command alone, a block with one command gets none, and a
cast's transcript is such a block. Without Chromium on PATH the tests skip and say so."""

import functools
import http.server
import json
import threading

import pytest
from chromium import Chromium, find
from test_comments import build, vz_bin

EXE = find()
pytestmark = pytest.mark.skipif(EXE is None, reason="skipped: chromium missing")

PAGE = """# Session

```console
$ pw power on
ok
$ pw rail set 3v3 \\
    --max 3.4
rail 3v3 set
# a comment
$ pw power off | tee log
```

```console
$ pw only
done
```

```console
no prompt here
```

/// cast | `pw power watch`: the rails
    recording: docs/casts/w.cast
    transcript: docs/casts/w.txt
///
"""

TRANSCRIPT = "$ pw power watch\n3V3  3.31 V\n$ pw power stop\nstopped\n"

CONFIG = """[project]
site_name = "Demo book"
extra_css = ["stylesheets/vz-copy.css", "stylesheets/vz-code.css", "stylesheets/vz-casts.css"]
extra_javascript = ["javascripts/vz-copy.js"]

[project.markdown_extensions]
md_in_html = {}
"pymdownx.superfences" = {}
"vhrd_zensical.casts" = {}

[project.markdown_extensions.pymdownx.highlight]
extend_pygments_lang = [{ name = "console", lang = "vz-console" }]
"""

# the line of each button below the block's first line, per block, in page order
BUTTONS = """(() => [...document.querySelectorAll('.highlight')].map((h) => [...h.querySelectorAll('button.vz-copy')].map((b) => {
  const code = h.querySelector('pre code');
  const lh = parseFloat(getComputedStyle(code).lineHeight);
  return Math.round((b.getBoundingClientRect().top - code.getBoundingClientRect().top) / lh);
})))()"""


@pytest.fixture(scope="module")
def site(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    (root / "docs" / "casts").mkdir(parents=True)
    (root / "docs" / "index.md").write_text(PAGE)
    (root / "docs" / "casts" / "w.cast").write_text('{"version": 2, "width": 80, "height": 24}\n[0.1, "o", "x"]\n')
    (root / "docs" / "casts" / "w.txt").write_text(TRANSCRIPT)
    (root / "zensical.toml").write_text(CONFIG)
    assets = vz_bin(root, "assets")
    assert assets.returncode == 0, assets.stdout + assets.stderr
    run = build(root)
    assert run.returncode == 0, run.stdout + run.stderr
    handler = functools.partial(Quiet, directory=str(root / "site"))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}/"
    server.shutdown()


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


@pytest.fixture
def browser(tmp_path):
    b = Chromium(EXE, str(tmp_path / "profile"))
    yield b
    b.close()


def open_page(b, site):
    b.open(site)
    b.wait("!!document.querySelector('button.vz-copy')", "the copy buttons")
    # the page may not use the clipboard in a test browser: record what the buttons write
    b.js("window.copied = []; Object.defineProperty(navigator, 'clipboard', "
         "{ value: { writeText: (t) => { window.copied.push(t); return Promise.resolve(); } } })")


def test_each_command_of_a_block_has_its_own_button(site, browser):
    b = browser
    open_page(b, site)
    # three commands in the first block (the second spans two lines), none in the one-command, the prompt-less
    # blocks; two in the transcript
    assert b.js(BUTTONS) == [[0, 2, 6], [], [], [0, 2]]


def test_a_button_copies_its_command_alone(site, browser):
    b = browser
    open_page(b, site)
    clicks = [
        ("pw power on", 0),
        ("pw rail set 3v3 \\\n    --max 3.4", 1),
        ("pw power off | tee log", 2),
    ]
    for i, (text, index) in enumerate(clicks):
        b.js(f"document.querySelectorAll('.highlight')[0].querySelectorAll('button.vz-copy')[{index}].click()")
        b.wait(f"window.copied.length === {i + 1}", "the copy")
        assert b.js("window.copied[window.copied.length - 1]") == text
    b.js("document.querySelectorAll('.highlight')[3].querySelectorAll('button.vz-copy')[1].click()")
    b.wait("window.copied.length === 4", "the transcript's copy")
    assert b.js("window.copied[3]") == "pw power stop"
    b.wait("!!document.querySelector('button.vz-copy.vz-copy-done')", "the mark that it copied")
    assert json.loads(b.js("JSON.stringify(window.copied.length)")) == 4
