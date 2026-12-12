"""Numbered figures, tables and recordings (REFS-12): a built test book numbers each labelled figure per top-level
nav section in its caption, a reference shows that number linked to the item on its own page or another, and a
reference to an unknown label fails the build and `vz check`."""

import subprocess
import sys
from pathlib import Path

import markdown
import pytest

from vhrd_zensical.numbers import NumberError

BIN = Path(sys.executable).parent

INTRO = """---
level: basic
---

# Intro

See [[tbl:sizes]] and [[cast:watch]], not `[[fig:code]]`.

<figure class="vz-figure" id="fig:loop" markdown="0">
<svg aria-label="A loop" viewBox="0 0 10 10"></svg>
<figcaption>The loop.</figcaption>
</figure>
"""

USAGE = """---
level: basic
---

# Usage

<figure id="tbl:sizes" markdown="1">
<figcaption markdown="span">Sizes per `format`</figcaption>

| format | bytes |
|---|---|
| a | 1 |

</figure>

<figure class="vz-figure" id="fig:wire" markdown="0">
<svg aria-label="Wire" viewBox="0 0 10 10"></svg>
<figcaption>The wire.</figcaption>
</figure>

As [[fig:wire]] and [[fig:loop]] show.

/// cast | `pw watch`
    recording: docs/casts/w.cast
    transcript: docs/casts/w.txt
    label: cast:watch
///
"""

NAV = '[{ "Basic" = ["index.md"] }, { "Advanced" = ["guide/usage.md"] }]'


def write_book(root, intro=INTRO):
    docs = root / "docs"
    (docs / "guide").mkdir(parents=True)
    (docs / "casts").mkdir()
    (docs / "casts" / "w.cast").write_text('{"version": 2, "width": 80, "height": 24}\n[0.1, "o", "x"]\n')
    (docs / "casts" / "w.txt").write_text("$ pw watch\n3V3 3.31 V\n")
    (docs / "index.md").write_text(intro)
    (docs / "guide" / "usage.md").write_text(USAGE)
    (root / "book_checks.toml").write_text(
        'outside = []\n\n[[part]]\ntitle = "Basic"\nlevel = "basic"\n\n[[part]]\ntitle = "Advanced"\nlevel = "basic"\n'
    )
    (root / "zensical.toml").write_text(
        f"""[project]
site_name = "Demo book"
site_url = "https://books.example/demo/"
nav = {NAV}
extra_css = ["stylesheets/vz-casts.css", "stylesheets/vz-figures.css"]
extra_javascript = ["javascripts/vz-casts.js"]

[project.markdown_extensions]
md_in_html = {{}}
tables = {{}}
"pymdownx.superfences" = {{}}
"vhrd_zensical.casts" = {{}}
"vhrd_zensical.numbers" = {{}}
"""
    )


def build(root):
    return subprocess.run([BIN / "vz", "build"], cwd=root, capture_output=True, text=True)


def vz_bin(root, *args):
    return subprocess.run([BIN / "vz", *args, "--root", root], capture_output=True, text=True)


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    write_book(root)
    run = build(root)
    assert run.returncode == 0, run.stdout + run.stderr
    return root


def test_captions_carry_their_numbers_per_section(built):
    intro = (built / "site" / "index.html").read_text()
    usage = (built / "site" / "guide" / "usage" / "index.html").read_text()
    assert '<figcaption><span class="vz-number">Figure 1.1:</span> The loop.</figcaption>' in intro
    assert '<span class="vz-number">Table 2.1:</span> Sizes per <code>format</code></figcaption>' in usage
    assert '<figcaption><span class="vz-number">Figure 2.1:</span> The wire.</figcaption>' in usage
    assert '<span class="vz-number">Recording 2.1:</span> <code>pw watch</code></figcaption>' in usage
    assert 'id="cast:watch"' in usage


def test_references_link_to_the_item_on_its_page(built):
    intro = (built / "site" / "index.html").read_text()
    usage = (built / "site" / "guide" / "usage" / "index.html").read_text()
    assert '<a class="vz-number-ref" href="guide/usage/#tbl:sizes">Table 2.1</a>' in intro
    assert '<a class="vz-number-ref" href="guide/usage/#cast:watch">Recording 2.1</a>' in intro
    assert "<code>[[fig:code]]</code>" in intro
    assert '<a class="vz-number-ref" href="#fig:wire">Figure 2.1</a>' in usage
    assert '<a class="vz-number-ref" href="../../#fig:loop">Figure 1.1</a>' in usage


def test_the_built_links_and_anchors_resolve(built):
    run = vz_bin(built, "check", "--links")
    assert run.returncode == 0, run.stdout + run.stderr


def test_an_unknown_label_fails_the_build_and_the_check(tmp_path):
    write_book(tmp_path, INTRO.replace("[[tbl:sizes]]", "[[tbl:gone]]"))
    run = build(tmp_path)
    assert run.returncode != 0
    assert "index.md:7: no figure, table or recording of the book is labelled `tbl:gone`" in run.stdout + run.stderr
    run = vz_bin(tmp_path, "check")
    assert run.returncode == 1, run.stdout + run.stderr
    assert "index.md:7: no figure, table or recording of the book is labelled `tbl:gone`" in run.stdout + run.stderr


def render(text, page):
    class Page:
        path = page
        url = None

    class Context(markdown.preprocessors.Preprocessor):
        page = Page()
        config = {"docs_dir": "docs"}

        def run(self, lines):
            return lines

    class ContextExt(markdown.Extension):
        def extendMarkdown(self, md):
            md.preprocessors.register(Context(md), "rendering_context", 0)

    return markdown.markdown(text, extensions=["md_in_html", ContextExt(), "vhrd_zensical.numbers"])


def test_a_page_reads_the_book_again_when_a_page_changes(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    write_book(tmp_path)
    assert ">Figure 2.1</a>" in render("[[fig:wire]]", "index.md")
    usage = tmp_path / "docs" / "guide" / "usage.md"
    usage.write_text(USAGE.replace('id="fig:wire"', 'id="fig:wire2"'))
    with pytest.raises(NumberError, match="labelled `fig:wire`"):
        render("[[fig:wire]]", "index.md")
    assert ">Figure 2.1</a>" in render("[[fig:wire2]]", "index.md")
