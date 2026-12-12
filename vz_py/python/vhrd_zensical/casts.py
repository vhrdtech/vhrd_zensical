"""Terminal recordings: a running command's live output, played in place of its transcript.

A block names an asciicast v2 recording and the transcript of the same run, both from the project root; the caption
after `|` is optional:

    /// cast | pw power watch: the rails, once a second
        recording: docs/casts/power-watch.cast
        transcript: docs/casts/power-watch.txt
    ///

It becomes a `figure.vz-cast` holding the transcript as a `console` fence, so it takes the page's highlighting
(the `vz-console` lexer), and the caption as its `figcaption`. In the browser `vz-casts.js` swaps the self-hosted
asciinema-player in for the transcript once the figure comes into view, on a wide screen, without reduced motion.
The recording lies under the docs folder, which the site serves.

The transcript's output may carry the tool's colours as SGR escapes: the page shows them as styled spans, in the
page's code colours for the light and the dark scheme (`vz-casts.css`), as the player shows the recording's. The
spans are written for every code block of the page, so a transcript a snippet includes in a `console` fence shows
its colours too.

The `md_in_html` extension must be on: the figure is HTML with Markdown inside. A block that does not read, or a
recording or transcript that is missing or unfit (a transcript with an escape the page cannot show among them),
fails the build; `vz check` names the same problems. The blocks are parsed and written by `vz_core::casts` and
`vz_refs::casts`, the escapes by `vz_core::ansi` and `vz_refs::ansi`, through `vhrd_zensical._vz`.
"""

from __future__ import annotations

from markdown import Extension
from markdown.postprocessors import Postprocessor
from markdown.preprocessors import Preprocessor

from vhrd_zensical import _vz, card
from vhrd_zensical._vz import CastError

__all__ = ["CastError", "makeExtension"]

ESC = "\x1b"


class Figures(Preprocessor):
    """Writes each recording block as its figure"""

    def run(self, lines: list[str]) -> list[str]:
        if not any(line.startswith("/// cast") for line in lines):
            return lines
        page, docs = card._context(self.md)
        out = _vz.expand_casts(lines, docs, page or "", card.url(self.md))
        if out != lines and "markdown_block" not in self.md.parser.blockprocessors:
            raise CastError(
                "vhrd_zensical.casts needs the md_in_html extension: add `md_in_html = {}` to markdown_extensions"
            )
        return out


class Colours(Postprocessor):
    """Writes the terminal escapes in the page's code blocks as styled spans"""

    def run(self, text: str) -> str:
        if ESC not in text:
            return text
        return _vz.render_ansi(text, card.page(self.md) or "")


class CastsExtension(Extension):
    def extendMarkdown(self, md):
        md.registerExtension(self)
        # before the fences (superfences and fenced_code at 25), so the transcript's fence is highlighted
        md.preprocessors.register(Figures(md), "vz_casts", 30)
        # after the stashed code blocks come back (raw_html at 30)
        md.postprocessors.register(Colours(md), "vz_casts_colours", 15)


def makeExtension(**kwargs):
    return CastsExtension(**kwargs)
