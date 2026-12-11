"""`vz check --links` on a test book Zensical built under a path: glossary and chapter links resolve, a broken anchor
fails."""

import subprocess
import sys
from pathlib import Path

import pytest

BIN = Path(sys.executable).parent


def write_book(root):
    docs = root / "docs"
    (docs / "basic").mkdir(parents=True)
    (docs / "index.md").write_text("---\nlevel: basic\n---\n\n# Demo\n\nA [[plug]]; see [power](basic/power.md).\n")
    (docs / "basic/power.md").write_text(
        "---\nlevel: basic\n---\n\n# Power\n\nA [[plug]] feeds it.\n\nSee [the socket](../glossary.md#term-socket).\n"
    )
    (docs / "glossary.md").write_text("---\nlevel: basic\n---\n\n# Glossary\n\n<!-- glossary -->\n")
    (docs / "glossary.toml").write_text(
        '[[term]]\nname = "plug"\nshort = "What goes in."\nchapter = "../basic/power/"\n'
    )
    (root / "zensical.toml").write_text(
        """[project]
site_name = "Demo book"
site_url = "https://books.example/demo/"
nav = [{ "Basic" = ["index.md", "basic/power.md", "glossary.md"] }]

[project.markdown_extensions]
"vhrd_zensical.glossary" = {}
"""
    )
    (root / "book_checks.toml").write_text('outside = []\n[[part]]\ntitle = "Basic"\nlevel = "basic"\n')


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    write_book(root)
    build = subprocess.run([BIN / "zensical", "build", "--clean"], cwd=root, capture_output=True, text=True)
    assert build.returncode == 0, build.stdout + build.stderr
    return root


def test_a_term_links_relative_to_its_page(built):
    html = (built / "site/basic/power/index.html").read_text()
    assert 'href="../../glossary/#term-plug"' in html


def test_a_chapter_links_relative_to_the_glossary_page(built):
    html = (built / "site/glossary/index.html").read_text()
    assert 'href="../basic/power/">More</a>' in html


def test_check_links_names_only_the_broken_anchor(built):
    out = subprocess.run(
        [BIN / "vz", "--color", "never", "check", "--links", "--root", built], capture_output=True, text=True
    )
    assert out.returncode == 1, out.stdout + out.stderr
    problems = [line for line in out.stdout.splitlines() if line.startswith("problem ")]
    assert len(problems) == 1, out.stdout
    assert problems[0].startswith("problem basic/power/index.html:")
    assert problems[0].endswith("`glossary/index.html` has no anchor `term-socket`")
