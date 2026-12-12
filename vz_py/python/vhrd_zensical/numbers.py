"""Numbered figures, tables and recordings: a number in each caption, and references that show it.

A ``<figure>`` whose ``id`` is a label gets its number at the start of its ``<figcaption>``: ``fig:NAME`` a figure
(a drawing, a chart, a diagram), ``tbl:NAME`` a table, ``cast:NAME`` a terminal recording, whose ``/// cast`` block
takes it as ``label: cast:NAME``. NAME is lowercase letters, digits and ``-``.

    <figure class="vz-figure" id="fig:wire-sizes" markdown="0">
    --8<-- "docs/generated/wire_sizes.svg"
    <figcaption>Mean size over the smallest encoding, per format.</figcaption>
    </figure>

A chapter is a top-level section of the nav, counted from 1: ``Figure 2.14`` is the fourteenth figure of the second
section, in click order. A page refers to an item with ``[[fig:wire-sizes]]``, which shows ``Figure 2.14`` linked to
the figure, on its own page or another.

Each page reads the numbers of the whole book from ``zensical.toml`` (setting ``config``) and the pages of its nav,
again when one of them changes. A label that is malformed, carried twice, on a page outside the nav or without a
caption, and a reference to a label no item carries, fail the build; ``vz check`` names the same problems. The
numbers are read and written by ``vz_core::numbers`` and ``vz_refs::numbers``, through ``vhrd_zensical._vz``.
"""

from __future__ import annotations

import xml.etree.ElementTree as etree

from markdown import Extension
from markdown.inlinepatterns import InlineProcessor
from markdown.preprocessors import Preprocessor

from vhrd_zensical import _vz, card
from vhrd_zensical._vz import NumberError

__all__ = ["NumberError", "makeExtension"]

PATTERN = r"\[\[((?:" + "|".join(_vz.LABEL_KINDS) + r"):[^\[\]|`\n]+)\]\]"

_books: dict[str, _vz.BookNumbers] = {}


def book(config: str) -> _vz.BookNumbers:
    """The book's numbers, read again when ``config`` or a page of the nav changed"""
    found = _books.get(config)
    if found is None or not found.fresh():
        found = _vz.BookNumbers(config)
        _books[config] = found
    return found


class Captions(Preprocessor):
    """Puts each numbered item's number at the start of its caption"""

    def __init__(self, md, config: str):
        super().__init__(md)
        self.config = config

    def run(self, lines: list[str]) -> list[str]:
        page = card.page(self.md)
        if page is None or not any("<figure" in line for line in lines):
            return lines
        try:
            return book(self.config).expand(lines, page)
        except NumberError as e:
            raise NumberError(f"{page}: {e}") from None


class ReferencePattern(InlineProcessor):
    """``[[fig:NAME]]``: the item's name and number, linked to it"""

    def __init__(self, md, config: str):
        super().__init__(PATTERN, md)
        self.config = config

    @card.located
    def handleMatch(self, m, data):
        found = book(self.config).find(m.group(1), card.page(self.md))
        link = etree.Element("a", {"class": _vz.NUMBER_REF_CLASS, "href": found.href})
        link.text = found.text
        return link, m.start(0), m.end(0)


class NumbersExtension(Extension):
    def __init__(self, **kwargs):
        self.config = {"config": ["zensical.toml", "the book's configuration, from the project root"]}
        super().__init__(**kwargs)

    def extendMarkdown(self, md):
        md.registerExtension(self)
        config = str(self.getConfig("config"))
        # after the recording blocks (30), whose figures it numbers, and the includes (snippets, 32); before the
        # fences (25), so a figure written inside a fence is its text
        md.preprocessors.register(Captions(md, config), "vz_numbers", 29)
        # before the glossary's `[[term]]` (185) and the link pattern (160); after the backtick pattern (190), so a
        # code span keeps `[[fig:x]]` as written
        md.inlinePatterns.register(ReferencePattern(md, config), "vz_number_ref", 186)


def makeExtension(**kwargs):
    return NumbersExtension(**kwargs)
