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

The `md_in_html` extension must be on: the figure is HTML with Markdown inside. A block that does not read, or a
recording or transcript that is missing or unfit, fails the build; `vz check` names the same problems. The blocks
are parsed and written by `vz_core::casts` and `vz_refs::casts`, through `vhrd_zensical._vz`.
"""

from __future__ import annotations

from markdown import Extension
from markdown.preprocessors import Preprocessor

from vhrd_zensical import _vz, card
from vhrd_zensical._vz import CastError

__all__ = ["CastError", "makeExtension"]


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


class CastsExtension(Extension):
    def extendMarkdown(self, md):
        md.registerExtension(self)
        # before the fences (superfences and fenced_code at 25), so the transcript's fence is highlighted
        md.preprocessors.register(Figures(md), "vz_casts", 30)


def makeExtension(**kwargs):
    return CastsExtension(**kwargs)
