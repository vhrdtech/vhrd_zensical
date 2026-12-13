"""Board diagrams: a view of a circuit board, drawn in the page from a block.

A block names a diagram file, ``NAME.diagram.toml`` in the setting ``folder`` (default ``docs/figures``), and one of
its views; every option is optional, and the lists apply on top of the view:

    /// board | b153
        view: power
        show: power, connectors
        hide: J101
        dim: usb
        highlight: Q201
        caption: VBUS runs from the plug to the receptacle through the switch.
        label: fig:vbus-path
    ///

It becomes a ``figure.vz-figure`` with the view as an inline SVG, drawn with the classes of ``vz-figures.css``, so it
follows the page's light or dark scheme, and the caption as its ``figcaption``. The label numbers it
(``vhrd_zensical.numbers``) and lets the text refer to it as ``[[fig:vbus-path]]``.

The ``md_in_html`` extension must be on: the figure is HTML with Markdown in its caption. Each page reads its diagram
files and their board snapshots anew. A block that does not read, and a diagram, view or element that is unknown or
cannot be drawn, fail the build; ``vz check`` names the same problems and runs the figures' layout rules on each
block's drawing. The blocks are parsed by ``vz_core::board`` and drawn by ``vz_diagram``, through
``vhrd_zensical._vz``.
"""

from __future__ import annotations

from markdown import Extension
from markdown.preprocessors import Preprocessor

from vhrd_zensical import _vz, card
from vhrd_zensical._vz import BoardError

__all__ = ["BoardError", "makeExtension"]


class Figures(Preprocessor):
    """Writes each board block as its figure"""

    def __init__(self, md, folder: str):
        super().__init__(md)
        self.folder = folder

    def run(self, lines: list[str]) -> list[str]:
        if not any(line.startswith("/// board") for line in lines):
            return lines
        out = _vz.board_svg(lines, self.folder, card.page(self.md) or "", card.text_font(self.md))
        if out != lines and "markdown_block" not in self.md.parser.blockprocessors:
            raise BoardError(
                "vhrd_zensical.boards needs the md_in_html extension: add `md_in_html = {}` to markdown_extensions"
            )
        return out


class BoardsExtension(Extension):
    def __init__(self, **kwargs):
        self.config = {
            "folder": [_vz.DEFAULT_BOARDS, "the folder of the diagram files NAME.diagram.toml, from the project root"]
        }
        super().__init__(**kwargs)

    def extendMarkdown(self, md):
        md.registerExtension(self)
        # after the includes (snippets, 32) and before the numbers (29), which number its figures by their label
        md.preprocessors.register(Figures(md, str(self.getConfig("folder"))), "vz_boards", 31)


def makeExtension(**kwargs):
    return BoardsExtension(**kwargs)
