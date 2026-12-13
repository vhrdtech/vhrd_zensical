"""The extension module: the ``vz`` command and the Markdown extensions' logic, built from the Rust workspace."""

from collections.abc import Callable

Render = Callable[[str], str]

DEFAULT_GLOSSARY: str
DEFAULT_GLOSSARY_PAGE: str
DEFAULT_CODE_INDEX: str
DEFAULT_ABBREVIATIONS: str
DEFAULT_REVIEW: str
DEFAULT_BOARDS: str
DEFAULT_CARD_LINES_MAX: int
DEFAULT_CARD_DOC_CHARS_MAX: int

class RefError(Exception):
    """A reference that cannot be resolved, or a book file that does not read; it fails the build"""

class GlossaryError(RefError): ...
class CodeRefError(RefError): ...
class AbbreviationError(RefError): ...
class ReviewError(RefError): ...
class CastError(RefError): ...
class BoardError(RefError): ...
class NumberError(RefError): ...
class CommentsError(RefError): ...

def main(argv: list[str] | None = None) -> int:
    """Run ``vz`` with ``argv`` (program name first; ``sys.argv`` when omitted) and return its exit status."""

def card_id(key: str) -> str:
    """The id of the card for ``key``"""

def locate(page: str | None, docs: str, source: list[str], text: str) -> str:
    """``page:line`` of the first line holding ``text``: the page's file read from ``docs``, else ``source``"""

class Term:
    key: str
    href: str

class Glossary:
    def __init__(self, file: str, page: str) -> None: ...
    def find(self, form: str, page: str | None = None) -> Term: ...
    @staticmethod
    def card(card_id: str, term: Term, render: Render) -> str: ...
    def expand(self, lines: list[str], render: Render, abbr: bool, page: str | None = None) -> list[str]: ...

class Item:
    key: str
    href: str
    text: str

class File:
    key: str
    href: str
    text: str

class CodeIndex:
    def __init__(self, file: str, sources: str | None = None) -> None: ...
    def item(
        self, name: str, kind: str | None = None, cfg: str | None = None, suffix: str = "", page: str | None = None
    ) -> Item: ...
    def file(self, name: str, section: str | None = None, page: str | None = None) -> File: ...
    def item_card(self, card_id: str, item: Item, render: Render, lines_max: int, doc_chars_max: int) -> str: ...
    def file_card(self, card_id: str, file: File, render: Render, lines_max: int) -> str: ...

class Abbreviations:
    def __init__(self, file: str) -> None: ...
    def define(self, lines: list[str]) -> list[str]: ...

class ReviewPage:
    @property
    def badge(self) -> tuple[str, str, int, bool] | None:
        """``(text, tooltip, percent, stale)`` of the page's badge; ``None`` when no line is proofread"""
    def marks(self, blocks: list[tuple[str, str | None]]) -> list[tuple[str, str] | None]:
        """Each block's mark, ``(state, tooltip)`` with state ``read``, ``stale`` or ``partial``, or ``None``; a block is ``("title", None)``,
        ``("heading", id)`` or ``("other", None)``"""

    def block_marks(self, source: str, count: int, included: dict[str, int]) -> list[tuple[str, str] | None] | None:
        """Each of the ``count`` top-level blocks' mark from the page's read and stale lines, ``source`` its Markdown;
        ``None`` when the source does not split into ``count`` blocks or the file has no lines"""

def md_blocks(source: str, included: dict[str, int] = ...) -> list[tuple[int, int]]:
    """The first and last line, 1-based, of each top-level block of a page's Markdown; ``included``: the blocks of
    each file a snippet line includes"""

def expand_casts(lines: list[str], docs: str, page: str, url: str | None = None) -> list[str]:
    """A page's lines with each ``/// cast`` block written as its figure, files named from the project root"""

def render_ansi(html: str, page: str) -> str:
    """A page's HTML with the terminal escapes in its code blocks written as styled spans; ``page`` names the page
    in the error"""

def board_svg(lines: list[str], folder: str, page: str, text_font: str | None = None) -> list[str]:
    """A page's lines with each ``/// board`` block written as its figure, an SVG of the view; the diagram files are
    in ``folder``, from the project root, and the labels are measured in ``text_font``, the ``theme.font.text``"""

LABEL_KINDS: list[str]
NUMBER_REF_CLASS: str

class Numbered:
    text: str
    href: str

class BookNumbers:
    """A book's numbered items, read from ``config`` (``zensical.toml``) and the pages of its nav"""

    def __init__(self, config: str) -> None: ...
    def fresh(self) -> bool: ...
    def expand(self, lines: list[str], page: str) -> list[str]: ...
    def find(self, label: str, page: str | None = None) -> Numbered: ...

class Review:
    def __init__(self, file: str) -> None: ...
    def page(self, page: str) -> ReviewPage | None: ...

COMMENTS_KEY: str

def comments_settings(
    setting: str | None,
    repo_url: str | None,
    edit_uri: str | None,
    docs_dir: str,
    page: str,
    url: str,
    site_url: str | None = None,
    site_name: str | None = None,
) -> str | None:
    """The JSON text a page carries in ``data-vz-comments``; ``setting`` is ``extra.vz_comments`` as JSON. ``None``
    when there is nothing to offer"""

def block_sources(root: str, bases: list[str], docs_dir: str, page: str, count: int) -> list[str] | None:
    """The ``path:line`` mark of each of the ``count`` top-level blocks of the page; ``None`` when its Markdown does
    not split into ``count`` blocks"""
