"""Comments and suggestions (COMMENT-1): a built test book's blocks carry their source file and line, an included
block names the file that holds it, and the page carries the settings its script reads."""

import json
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

import pytest

BIN = Path(sys.executable).parent
SITE = "https://books.example/demo/"

PAGE = """---
level: basic
---

# Usage

A paragraph
on two lines.

!!! note

    Inside a note.

| name | kind |
|---|---|
| alpha | first |
| beta | second |

--8<-- "parts/shared.md"

```rust
fn main() {
    run();
}
```
"""

SHARED = """Shared text.

## Shared heading
"""


class Marks(HTMLParser):
    """The `data-vz-src` of each element that has one, by tag; the page's settings"""

    def __init__(self):
        super().__init__()
        self.marks = []
        self.settings = None

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if "data-vz-src" in a:
            self.marks.append((tag, a["data-vz-src"]))
        if "data-vz-comments" in a:
            assert "hidden" in a, "the settings' holder is hidden"
            self.settings = json.loads(a["data-vz-comments"])


# the comments' stylesheet and script, as a book registers them (`vz assets` writes them)
SCRIPTS = """extra_css = ["stylesheets/vz-comments.css"]
extra_javascript = ["javascripts/vz-comments.js"]

[project.theme]
features = ["navigation.instant"]
"""


def write_book(root, extra, *, scripts=False):
    docs = root / "docs"
    (docs / "parts").mkdir(parents=True)
    (docs / "index.md").write_text("---\nlevel: basic\n---\n\n# Demo\n\nHome.\n")
    (docs / "usage.md").write_text(PAGE)
    (docs / "parts/shared.md").write_text(SHARED)
    (root / "zensical.toml").write_text(
        f'''[project]
site_name = "Demo book"
site_url = "{SITE}"
repo_url = "https://github.com/o/demo"
edit_uri = "edit/main/docs/"
nav = [{{ "Basic" = ["index.md", "usage.md"] }}]
{SCRIPTS if scripts else ""}
[project.extra]
{extra}

[project.markdown_extensions]
admonition = {{}}
tables = {{}}
"pymdownx.superfences" = {{}}
"pymdownx.snippets" = {{ base_path = ["docs"] }}
"vhrd_zensical.comments" = {{}}
'''
    )


def vz_bin(root, *args):
    return subprocess.run([BIN / "vz", *args, "--root", root], capture_output=True, text=True)


def build(root):
    return subprocess.run([BIN / "zensical", "build", "--clean"], cwd=root, capture_output=True, text=True)


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    write_book(root, 'vz_comments = { github = "o/demo", labels = ["docs"] }')
    run = build(root)
    assert run.returncode == 0, run.stdout + run.stderr
    return root / "site"


def marks(site, page):
    parser = Marks()
    parser.feed((site / page / "index.html").read_text())
    return parser


def test_each_block_names_its_file_and_first_line(built):
    m = marks(built, "usage")
    assert m.marks == [
        ("h1", "docs/usage.md:5"),
        ("p", "docs/usage.md:7"),
        ("div", "docs/usage.md:10"),
        ("table", "docs/usage.md:14"),
        ("p", "docs/parts/shared.md:1"),
        ("h2", "docs/parts/shared.md:3"),
        ("div", "docs/usage.md:21"),
    ]


def test_the_page_carries_the_settings(built):
    assert marks(built, "usage").settings == {
        "github": "o/demo",
        "labels": ["docs"],
        "edit": "https://github.com/o/demo/edit/main/",
        "view": "https://github.com/o/demo/blob/main/",
        "site": SITE,
        "book": "Demo book",
        "url": "usage/",
        "file": "docs/usage.md",
    }


def test_a_malformed_setting_fails_the_build(tmp_path):
    write_book(tmp_path, 'vz_comments = { github = "not-a-repo" }')
    run = build(tmp_path)
    assert run.returncode != 0
    assert "not OWNER/REPO" in run.stdout + run.stderr


def test_check_names_a_malformed_setting(tmp_path):
    write_book(tmp_path, 'vz_comments = { github = "o/demo", discourse = { url = "https://f.x" } }')
    (tmp_path / "book_checks.toml").write_text('outside = []\n[[part]]\ntitle = "Basic"\nlevel = "basic"\n')
    run = subprocess.run([BIN / "vz", "check", "--root", tmp_path], capture_output=True, text=True)
    assert run.returncode != 0
    assert "names both github and discourse" in run.stdout, run.stdout + run.stderr
