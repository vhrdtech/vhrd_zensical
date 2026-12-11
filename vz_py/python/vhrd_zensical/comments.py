"""Comments and suggestions on a selection (COMMENT-1): each block marked with its source file and line, and the
page's settings for the script that offers the buttons.

- Each top-level block gets `data-vz-src="docs/user/usage.md:12"`: the file that holds its Markdown, from the
  project root, and its first line. A block a snippet line includes names the included file and its own line. When
  the page's Markdown does not split into as many blocks as it rendered, no block is marked, and a selection maps
  to the page's file alone.
- A hidden `div.vz-comments` at the end of the page carries `data-vz-comments`, a JSON object: where the review goes
  (`extra.vz_comments`: `github` and `labels`, or `discourse` and `category`), the project root in the forge's
  editor (`edit`, from `repo_url` and `edit_uri`) and the page (`site`, `book`, `url`, `file`). A book with neither a
  target nor an editor address gets none.

The script (`vz assets`, `javascripts/vz-comments.js`) shows the buttons beside a selection and keeps the review.
Settings come from Zensical's rendering context: rendered outside it, a page gets nothing. A malformed
`extra.vz_comments` fails the build. The logic is `vz_refs::comments`, through `vhrd_zensical._vz`.
"""

from __future__ import annotations

import html
import json
import re
import xml.etree.ElementTree as etree

from markdown import Extension, util
from markdown.treeprocessors import Treeprocessor

from vhrd_zensical import _vz
from vhrd_zensical._vz import CommentsError

__all__ = ["CommentsError", "makeExtension"]

# blocks the kit and Python-Markdown append after the content: no source of their own
APPENDED = {"vz-cards", "footnote", "vz-comments"}


def appended(el: etree.Element) -> bool:
    """Whether `el` is a block appended after the page's content"""
    return bool(APPENDED.intersection((el.get("class") or "").split()))


def _context(md):
    """Zensical's rendering context: the page and the project's configuration"""
    for p in md.preprocessors:
        page = getattr(p, "page", None)
        config = getattr(p, "config", None)
        if isinstance(getattr(page, "path", None), str) and isinstance(config, dict):
            return page, config
    return None, None


def _snippet_bases(md) -> list[str]:
    """The folders the snippets extension includes from, in its order; none without it"""
    for p in md.preprocessors:
        bases = getattr(p, "base_path", None)
        if isinstance(bases, list) and type(p).__name__ == "SnippetPreprocessor":
            return [str(b) for b in bases]
    return []


_PLACEHOLDER = re.compile(util.HTML_PLACEHOLDER % r"(\d+)")
_OPENING = re.compile(r"\s*<([A-Za-z][A-Za-z0-9-]*)")


def _mark_stashed(md, el: etree.Element, mark: str) -> bool:
    """Marks a block held in the HTML stash, a fence or raw HTML: its paragraph only holds the placeholder and is
    dropped on output, so the mark goes into the stashed block's first tag. False when `el` is no such paragraph."""
    if el.tag != "p" or len(el) or not el.text:
        return False
    found = _PLACEHOLDER.fullmatch(el.text.strip())
    if found is None:
        return False
    i = int(found.group(1))
    stash = md.htmlStash.rawHtmlBlocks
    if i >= len(stash):
        return False
    block = stash[i]
    if isinstance(block, etree.Element):
        block.set("data-vz-src", mark)
        return True
    tag = _OPENING.match(block)
    if tag is not None:
        at = tag.end()
        stash[i] = f'{block[:at]} data-vz-src="{html.escape(mark)}"{block[at:]}'
    # a block that opens with no tag (text, a comment) stays unmarked
    return True


class Marks(Treeprocessor):
    """Marks each block with its source and appends the page's settings"""

    def run(self, root: etree.Element) -> None:
        page, config = _context(self.md)
        if page is None:
            return
        setting = (config.get("extra") or {}).get(_vz.COMMENTS_KEY)
        docs = str(config.get("docs_dir") or "docs")
        settings = _vz.comments_settings(
            None if setting is None else json.dumps(setting),
            config.get("repo_url") or None,
            config.get("edit_uri") or None,
            docs,
            page.path,
            getattr(page, "url", "") or "",
            config.get("site_url") or None,
            config.get("site_name") or None,
        )
        if settings is None:
            return
        blocks = [el for el in root if not appended(el)]
        marks = _vz.block_sources(
            str(config.get("root_dir") or "."), _snippet_bases(self.md), docs, page.path, len(blocks)
        )
        for el, mark in zip(blocks, marks or [], strict=False):
            if not _mark_stashed(self.md, el, mark):
                el.set("data-vz-src", mark)
        holder = etree.SubElement(root, "div", {"class": "vz-comments", "hidden": "hidden"})
        holder.set("data-vz-comments", settings)


class CommentsExtension(Extension):
    def extendMarkdown(self, md):
        md.registerExtension(self)
        # before the review marks (4), which move blocks into runs; after toc (5), the cards (15) and footnotes (50)
        md.treeprocessors.register(Marks(md), "vz_comments", 4.5)


def makeExtension(**kwargs):
    return CommentsExtension(**kwargs)
