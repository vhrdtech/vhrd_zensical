import re
from pathlib import Path

from pygments.lexers import get_lexer_by_name
from pygments.token import Generic, Name, Punctuation, Text

from vhrd_zensical.help import HelpLexer

FIXTURES = Path(__file__).parent / "fixtures" / "help"


def marked(src):
    return [(t, v) for t, v in HelpLexer().get_tokens(src) if v.strip()]


def real(name):
    return (FIXTURES / name).read_text()


def test_usage_line():
    assert marked("Usage: ww settings dump [OPTIONS] --word-size <WORD_SIZE> <FILE>\n") == [
        (Generic.Heading, "Usage:"),
        (Name.Function, "ww"),
        (Name.Tag, "settings"),
        (Name.Tag, "dump"),
        (Name.Variable, "[OPTIONS]"),
        (Name.Attribute, "--word-size"),
        (Name.Variable, "<WORD_SIZE>"),
        (Name.Variable, "<FILE>"),
    ]


def test_headings_and_commands():
    words = marked("Commands:\n  list          List connected devices\n  help          Print this message\n")
    assert words == [
        (Generic.Heading, "Commands:"),
        (Name.Tag, "list"),
        (Text, "List connected devices"),
        (Name.Tag, "help"),
        (Text, "Print this message"),
    ]


def test_flags_placeholders_and_notes():
    words = marked("Options:\n  -s, --serial <SERIAL>  Serial number [env: WW_SERIAL]\n")
    assert words == [
        (Generic.Heading, "Options:"),
        (Name.Attribute, "-s"),
        (Punctuation, ","),
        (Name.Attribute, "--serial"),
        (Name.Variable, "<SERIAL>"),
        (Text, "Serial number "),
        (Name.Decorator, "[env: WW_SERIAL]"),
    ]


def test_long_layout_possible_values_and_default():
    words = marked(real("ww_settings_dump.txt"))
    assert (Generic.Subheading, "          Possible values:") in words
    assert (Name.Constant, "text") in words and (Name.Constant, "json") in words
    assert (Name.Decorator, "[default: text]") in words
    assert (Name.Attribute, "--page-size") in words
    assert (Name.Variable, "<FILE>") in words


def test_wrapped_description_stays_text():
    words = marked("Options:\n      --api <NAME[@REQ]>  Implemented API, e.g.\n                          blinky_api@^0.1 [env: WW_API]\n")
    assert (Name.Variable, "<NAME[@REQ]>") in words
    assert (Text, "blinky_api@^0.1 ") in words
    assert (Name.Decorator, "[env: WW_API]") in words


def test_the_real_ww_help_loses_no_text():
    for name in ("ww.txt", "ww_settings_dump.txt"):
        src = real(name)
        assert "".join(v for _, v in HelpLexer().get_tokens(src)) == src
    words = marked(real("ww.txt"))
    assert (Generic.Heading, "Device selection (flags > env variables > ww.toml):") in words
    assert (Name.Tag, "usb-loopback") in words
    assert (Name.Attribute, "--vid-pid") in words


def test_pygments_finds_it_by_its_alias():
    assert isinstance(get_lexer_by_name("vz-help"), HelpLexer)


def help_blocks(name):
    """The `text` fences of a generated reference page"""
    return re.findall(r"```text\n(.*?)```", real(name), re.S)


def test_portwright_reference_blocks_lose_no_text_and_mark_their_parts():
    for name in ("power.inc", "debug.inc"):
        blocks = help_blocks(name)
        assert len(blocks) > 3
        for src in blocks:
            tokens = list(HelpLexer().get_tokens(src))
            assert "".join(v for _, v in tokens) == src
            assert (Generic.Heading, "Usage:") in tokens
            assert not [v for t, v in tokens if t is Text and v.lstrip().startswith(("-", "<"))]


def test_portwright_power_options():
    words = marked(help_blocks("power.inc")[0])
    assert (Name.Function, "portwright") in words
    assert (Name.Tag, "cycle") in words
    assert (Name.Attribute, "--color") in words
    assert (Name.Decorator, "[env: PORTWRIGHT_DEVICE=]") in words
    assert (Name.Decorator, "[default: auto]") in words
    assert (Name.Constant, "jsonl") in words
    assert (Generic.Heading, "Options:") in words
