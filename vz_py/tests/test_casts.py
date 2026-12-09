"""The terminal recordings extension on a page rendered in a fake Zensical context: a block becomes a figure with the
recording's URL relative to the page, the transcript as a highlighted `console` block and the caption, and a block
naming a missing or unfit file fails the build.
"""

import markdown
import pytest

from vhrd_zensical.casts import CastError

PAGE = """# Power

/// cast | `pw power watch`: the rails, once a second
    recording: docs/casts/w.cast
    transcript: docs/casts/w.txt
///

After.
"""


@pytest.fixture
def book(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "docs" / "casts").mkdir(parents=True)
    (tmp_path / "docs" / "casts" / "w.cast").write_text('{"version": 2, "width": 80, "height": 24}\n[0.1, "o", "x"]\n')
    (tmp_path / "docs" / "casts" / "w.txt").write_text("$ pw power watch\n3V3  3.31 V\n")
    return tmp_path


def render(text, page="guide/power.md", url="guide/power/", extensions=("md_in_html",)):
    class Page:
        path = page

    Page.url = url

    class Context(markdown.preprocessors.Preprocessor):
        page = Page()
        config = {"docs_dir": "docs"}

        def run(self, lines):
            return lines

    class ContextExt(markdown.Extension):
        def extendMarkdown(self, md):
            md.preprocessors.register(Context(md), "rendering_context", 0)

    return markdown.markdown(
        text,
        extensions=[*extensions, "pymdownx.highlight", "pymdownx.superfences", ContextExt(), "vhrd_zensical.casts"],
        extension_configs={"pymdownx.highlight": {"extend_pygments_lang": [{"name": "console", "lang": "vz-console"}]}},
    )


def test_a_block_becomes_a_figure_with_its_transcript_and_caption(book):
    html = render(PAGE)
    assert '<figure class="vz-figure vz-cast" data-vz-cast="../../casts/w.cast" data-vz-cast-size="80x24">' in html
    assert '<div class="vz-cast-transcript">\n<div class="highlight">' in html
    assert '<span class="gp">$ </span>' in html
    assert "<figcaption><code>pw power watch</code>: the rails, once a second</figcaption>" in html
    assert "<p>After.</p>" in html
    assert "/// cast" not in html


def test_the_recordings_url_follows_the_pages_url(book):
    assert 'data-vz-cast="casts/w.cast"' in render(PAGE, page="index.md", url="")
    assert 'data-vz-cast="../casts/w.cast"' in render(PAGE, page="guide/power.md", url="guide/power.html")


def test_a_missing_transcript_fails_the_build(book):
    (book / "docs" / "casts" / "w.txt").unlink()
    with pytest.raises(CastError, match=r"^guide/power.md: line 3: the transcript `docs/casts/w.txt`: no such file$"):
        render(PAGE)


def test_a_recording_that_is_no_asciicast_fails_the_build(book):
    (book / "docs" / "casts" / "w.cast").write_text('{"version": 1}\n')
    with pytest.raises(CastError, match=r"the recording `docs/casts/w.cast`: "):
        render(PAGE)


def test_a_page_with_a_block_needs_md_in_html(book):
    with pytest.raises(CastError, match="needs the md_in_html extension"):
        render(PAGE, extensions=())


def test_a_page_without_blocks_is_left_alone(book):
    (book / "docs" / "casts" / "w.txt").unlink()
    assert render("# Plain\n\n```text\n/// cast\n```\n", extensions=()).startswith("<h1>Plain</h1>")
