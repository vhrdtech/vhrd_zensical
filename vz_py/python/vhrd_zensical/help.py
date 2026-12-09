"""A command's `--help` as clap lays it out: the usage line, the section headings, the names and their descriptions.

Left as `text`, the help of a command is one colour. This lexer (alias `vz-help`) marks the parts a reader looks for,
with the tokens `vz-console` uses: the program (`Name.Function`), its subcommands (`Name.Tag`), the flags
(`Name.Attribute`), placeholders such as `<FILE>` and `[OPTIONS]` (`Name.Variable`). Section headings (`Commands:`,
`Options:`, any `Word:` at column 0) are `Generic.Heading`. A section's entry is a name column and a description:
the description stays plain, except `[env: X=]`, `[default: x]` and `[possible values: a, b]` (`Name.Decorator`)
and the `Possible values:` list of the long layout (`Generic.Subheading`, each value `Name.Constant`).

The fence is `help`, mapped to it by pymdownx.highlight:

    [project.markdown_extensions.pymdownx.highlight]
    extend_pygments_lang = [{ name = "help", lang = "vz-help" }]

Pygments finds it through the package's `pygments.lexers` entry point.
"""

from __future__ import annotations

import re

from pygments.lexer import Lexer
from pygments.token import Generic, Name, Punctuation, Text, Whitespace

USAGE = re.compile(r"Usage:")
HEADING = re.compile(r"\S.*:\s*$")
# A flag starts an entry at any indent: short-only columns pad a long flag to line up
FLAG_ENTRY = re.compile(r"\s*-{1,2}[A-Za-z]")
VALUE_ITEM = re.compile(r"(\s+)(-)( )([^\s:]+)(.*)")
POSSIBLE = re.compile(r"\s+Possible values:\s*$")
ANNOTATION = re.compile(r"\[(?:env|default|possible values): [^\]]*\]")
GAP = re.compile(r"\s{2,}")
WORD = re.compile(r"\s+|[^\s,]+|,")
ENTRY_INDENT = 2


class HelpLexer(Lexer):
    name = "Command help (vz)"
    aliases = ["vz-help"]
    filenames = []
    mimetypes = []

    def get_tokens_unprocessed(self, text):
        pos, in_section, in_values = 0, False, False
        for line in text.splitlines(keepends=True):
            body = line.rstrip("\r\n")
            if USAGE.match(body):
                in_section, in_values = False, False
                yield pos, Generic.Heading, "Usage:"
                yield from _words(body[len("Usage:") :], pos + len("Usage:"), program=True)
            elif HEADING.match(body):
                in_section, in_values = True, False
                yield pos, Generic.Heading, body
            elif not in_section or not body.strip():
                in_values = in_values and bool(body.strip())
                yield pos, Text, body
            elif POSSIBLE.match(body):
                in_values = True
                yield pos, Generic.Subheading, body
            elif in_values and VALUE_ITEM.match(body):
                yield from _value_item(body, pos)
            elif FLAG_ENTRY.match(body) or _indent(body) == ENTRY_INDENT:
                in_values = False
                yield from _entry(body, pos)
            else:
                yield from _description(body, pos)
            tail = line[len(body) :]
            if tail:
                yield pos + len(body), Whitespace, tail
            pos += len(line)


def _indent(body):
    return len(body) - len(body.lstrip(" "))


def _entry(body, pos):
    """An entry line: the name column up to the first gap, then its description"""
    indent = _indent(body)
    if indent:
        yield pos, Whitespace, body[:indent]
    gap = GAP.search(body, indent)
    end = gap.start() if gap else len(body)
    yield from _words(body[indent:end], pos + indent, program=False)
    if gap:
        yield from _description(body[end:], pos + end)


def _value_item(body, pos):
    m = VALUE_ITEM.match(body)
    yield pos, Whitespace, m.group(1)
    yield pos + m.start(2), Punctuation, "-"
    yield pos + m.start(3), Whitespace, " "
    yield pos + m.start(4), Name.Constant, m.group(4)
    yield from _description(m.group(5), pos + m.start(5))


def _description(text, pos):
    """Plain text, but the bracketed `[env: ...]`, `[default: ...]` and `[possible values: ...]` marked"""
    lead = len(text) - len(text.lstrip())
    if lead:
        yield pos, Whitespace, text[:lead]
    last = lead
    for m in ANNOTATION.finditer(text):
        if m.start() > last:
            yield pos + last, Text, text[last : m.start()]
        yield pos + m.start(), Name.Decorator, m.group()
        last = m.end()
    if last < len(text):
        yield pos + last, Text, text[last:]


def _words(text, pos, program):
    """A usage line or a name column: flags, placeholders, subcommands, the program first on a usage line"""
    for m in WORD.finditer(text):
        word = m.group()
        at = pos + m.start()
        if word.isspace():
            yield at, Whitespace, word
        elif word == ",":
            yield at, Punctuation, word
        elif word.startswith("-"):
            yield at, Name.Attribute, word
        elif word[0] in "<[":
            yield at, Name.Variable, word
        elif program:
            program = False
            yield at, Name.Function, word
        elif word[0].isalpha():
            yield at, Name.Tag, word
        else:
            yield at, Text, word
