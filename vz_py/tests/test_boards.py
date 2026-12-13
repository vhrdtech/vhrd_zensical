"""Board diagrams (BOARD-4): a built test book shows the view of each `/// board` block as an inline SVG figure with
its caption and number; a block that cannot be drawn fails the build and `vz check`."""

import re
import shutil
import subprocess
import sys
from pathlib import Path

import markdown
import pytest

from vhrd_zensical import _vz
from vhrd_zensical.boards import BoardError

BIN = Path(sys.executable).parent
FIXTURES = Path(__file__).parents[2] / "vz_core" / "tests" / "fixtures" / "board"

PAGE = """---
level: basic
---

# Board

The back view is [[fig:back]].

/// board | ok
    view: back
    highlight: J2
    dim: rooms
    caption: The header, seen from *below*; see `J2`.
    label: fig:back
///

/// board | ok
///

```text
/// board | gone
///
```

After the `figures`.
"""


def write_book(root, page=PAGE):
    figures = root / "docs" / "figures"
    figures.mkdir(parents=True)
    for name in ("ok.board.toml", "ok.diagram.toml"):
        shutil.copy(FIXTURES / name, figures / name)
    (root / "docs" / "index.md").write_text(page)
    (root / "book_checks.toml").write_text('outside = []\n\n[[part]]\ntitle = "Basic"\nlevel = "basic"\n')
    (root / "zensical.toml").write_text(
        """[project]
site_name = "Demo book"
site_url = "https://books.example/demo/"
nav = [{ "Basic" = ["index.md"] }]
extra_css = ["stylesheets/vz-figures.css"]

[project.markdown_extensions]
md_in_html = {}
"pymdownx.superfences" = {}
"vhrd_zensical.boards" = {}
"vhrd_zensical.numbers" = {}
"""
    )


def vz(root, *args):
    return subprocess.run([BIN / "vz", *args], cwd=root, capture_output=True, text=True)


def render(text, monkeypatch, root, extensions=("md_in_html", "vhrd_zensical.boards"), **config):
    monkeypatch.chdir(root)
    return markdown.markdown(text, extensions=list(extensions), extension_configs={"vhrd_zensical.boards": config})


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    write_book(root)
    run = vz(root, "build")
    assert run.returncode == 0, run.stdout + run.stderr
    return root


@pytest.fixture
def book(tmp_path):
    write_book(tmp_path)
    return tmp_path


def test_a_block_is_an_inline_svg_figure_with_caption_and_number(built):
    html = (built / "site" / "index.html").read_text()
    figures = re.findall(r"<figure.*?</figure>", html, re.S)
    assert len(figures) == 2
    back, plain = figures
    assert back.startswith('<figure class="vz-figure" id="fig:back">')
    assert 'aria-label="board ok, view back"' in back
    assert ">Header</text>" in back and "accent-line" in back and 'class="dim"' in back
    caption = re.search(r"<figcaption>(.*)</figcaption>", back, re.S).group(1)
    assert "Figure 1.1" in caption
    assert "seen from <em>below</em>; see <code>J2</code>." in caption
    assert 'aria-label="board ok"' in plain and "<figcaption" not in plain
    assert "markdown=" not in html
    assert "/// board | gone" in html  # in a fence: shown, not drawn
    assert "After the <code>figures</code>." in html


def test_the_reference_links_the_board_figure(built):
    html = (built / "site" / "index.html").read_text()
    assert re.search(r'<a [^>]*href="#fig:back"[^>]*>Figure 1\.1</a>', html)


def test_the_stylesheet_the_figure_needs_is_written(built):
    css = (built / "site" / "stylesheets" / "vz-figures.css").read_text()
    assert ".dim" in css and ".accent-line" in css


def test_vz_check_passes_the_book(book):
    run = vz(book, "check")
    assert run.returncode == 0, run.stdout + run.stderr
    assert "the layout of 2 figures" in run.stdout


@pytest.mark.parametrize(
    ("block", "problem"),
    [
        ("/// board | gone\n///", "`docs/figures/gone.diagram.toml`: no such file"),
        ("/// board | ok\n    view: gone\n///", 'the diagram declares no view "gone"'),
        ("/// board | ok\n    dim: Q9\n///", '"Q9" names no element'),
        ("/// board | ok\n    zoom: 2\n///", "zoom"),
    ],
)
def test_a_block_that_cannot_be_drawn_fails_build_and_check(book, block, problem):
    (book / "docs" / "index.md").write_text(f"---\nlevel: basic\n---\n\n# Board\n\n{block}\n")
    for command in ("build", "check"):
        run = vz(book, command)
        out = run.stdout + run.stderr
        assert run.returncode != 0, f"{command}: {out}"
        assert "index.md" in out and problem in out, f"{command}: {out}"


def test_the_folder_setting_names_the_diagrams(book, monkeypatch):
    (book / "docs" / "figures").rename(book / "boards")
    html = render("/// board | ok\n///", monkeypatch, book, folder="boards")
    assert 'aria-label="board ok"' in html


def test_without_md_in_html_a_block_fails(book, monkeypatch):
    with pytest.raises(BoardError, match="md_in_html"):
        render("/// board | ok\n///", monkeypatch, book, extensions=["vhrd_zensical.boards"])


def test_labels_are_measured_in_the_books_font(book, monkeypatch):
    monkeypatch.chdir(book)
    lines = ["/// board | ok", "///"]
    default = _vz.board_svg(lines, _vz.DEFAULT_BOARDS, "a.md")
    assert _vz.board_svg(lines, _vz.DEFAULT_BOARDS, "a.md", "Inter") == default
    assert _vz.board_svg(lines, _vz.DEFAULT_BOARDS, "a.md", "Roboto") != default


def test_the_build_measures_in_the_themes_font(book, monkeypatch):
    config = (book / "zensical.toml").read_text()
    (book / "zensical.toml").write_text(config + '\n[project.theme.font]\ntext = "Roboto"\n')
    run = vz(book, "build")
    assert run.returncode == 0, run.stdout + run.stderr
    monkeypatch.chdir(book)
    svg = "\n".join(_vz.board_svg(["/// board | ok", "///"], _vz.DEFAULT_BOARDS, "index.md", "Roboto")[2:-2])
    assert svg in (book / "site" / "index.html").read_text()
