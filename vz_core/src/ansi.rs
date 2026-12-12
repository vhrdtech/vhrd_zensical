//! Terminal escapes in a tool's output: the colours and styles a page shows, and what it cannot.
//!
//! A tool that writes colour does so with SGR sequences, `ESC [ params m`. A page shows the 16 terminal colours,
//! foreground and background, in its own code colours for the light and the dark scheme, and bold, faint, italic,
//! underline and strike. A 256-colour index past 15 or a 24-bit colour has no place in those colours, and a
//! sequence that moves the cursor or erases text has no meaning on a page: both are refused, and so is a control
//! character that rewrites a line (a lone carriage return, a backspace).
//!
//! [`pieces`] splits text into text and escapes, [`sgr`] reads an escape's SGR parameters, [`Style::apply`] applies
//! them, and [`check_transcript`] is what `vz check` and the build fail a transcript on. A transcript's command
//! lines (`$ ` and the lines a trailing backslash continues) are typed text: only its output carries escapes.

use std::fmt;

/// The escape character that starts every sequence
pub const ESC: char = '\x1b';

/// The prompt that starts a transcript's command line, as the `vz-console` lexer reads it
pub const PROMPT: &str = "$ ";

/// Bytes of one escape sequence at most; a longer one is refused as unfinished
// spirit-level: allow(exact-units-quantity) a bound on a slice of the text, compared with plain lengths
pub const SEQUENCE_BYTES_MAX: usize = 64;

/// The colours a page shows: one of the 16 terminal colours, 0 to 7 normal and 8 to 15 bright
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour(u8);

impl Colour {
    /// Colours there are
    pub const COUNT: u8 = 16;

    /// The colour `index`; `None` past 15
    pub fn new(index: u8) -> Option<Self> {
        (index < Self::COUNT).then_some(Self(index))
    }

    /// Its index, 0 to 15
    pub fn index(self) -> u8 {
        self.0
    }
}

/// The style text is written in: what the SGR sequences before it set
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    /// The text's colour; `None` for the page's own
    pub fg: Option<Colour>,
    /// The background; `None` for the page's own
    pub bg: Option<Colour>,
    /// Bold
    pub bold: bool,
    /// Faint
    pub faint: bool,
    /// Italic
    pub italic: bool,
    /// Underlined
    pub underline: bool,
    /// Struck through
    pub strike: bool,
}

impl Style {
    /// Whether text in this style looks as plain text does
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// The style after the SGR parameters `params` (as [`sgr`] gives them), in order.
    ///
    /// # Errors
    ///
    /// A parameter the page cannot show; the style is then as the parameters before it left it.
    pub fn apply(&mut self, params: &str) -> Result<(), Why> {
        let mut codes = params.split(';').map(|p| {
            if p.is_empty() {
                Ok(0)
            } else {
                p.parse::<u16>().map_err(|e| Why::Number(*e.kind()))
            }
        });
        while let Some(code) = codes.next() {
            let code = code?;
            if self.attribute(code) || self.basic_colour(code) {
                continue;
            }
            let side = match code {
                38 => &mut self.fg,
                48 => &mut self.bg,
                code => return Err(Why::Attribute(code)),
            };
            *side = Some(extended(&mut codes)?);
        }
        Ok(())
    }
}

impl Style {
    /// Applies the reset or text attribute `code`; false when `code` is none
    fn attribute(&mut self, code: u16) -> bool {
        match code {
            0 => *self = Self::default(),
            1 => self.bold = true,
            2 => self.faint = true,
            3 => self.italic = true,
            4 => self.underline = true,
            9 => self.strike = true,
            22 => (self.bold, self.faint) = (false, false),
            23 => self.italic = false,
            24 => self.underline = false,
            29 => self.strike = false,
            _ => return false,
        }
        true
    }

    /// Applies the colour `code` of the 8 basic or 8 bright colours, or a default; false when `code` is none
    fn basic_colour(&mut self, code: u16) -> bool {
        match code {
            30..=37 => self.fg = Some(colour(code - 30)),
            39 => self.fg = None,
            40..=47 => self.bg = Some(colour(code - 40)),
            49 => self.bg = None,
            90..=97 => self.fg = Some(colour(code - 90 + 8)),
            100..=107 => self.bg = Some(colour(code - 100 + 8)),
            _ => return false,
        }
        true
    }
}

/// The colour `index`, which the caller took from a code's range of 8 colours
fn colour(index: u16) -> Colour {
    u8::try_from(index)
        .ok()
        .and_then(Colour::new)
        .expect("a code's range of 8 colours gives an index from 0 to 15")
}

/// The colour of `38` or `48`'s parameters: `5;N` with N under 16
fn extended(codes: &mut impl Iterator<Item = Result<u16, Why>>) -> Result<Colour, Why> {
    match codes.next().transpose()? {
        Some(5) => {
            let n = codes.next().transpose()?.ok_or(Why::NotColour)?;
            u8::try_from(n)
                .ok()
                .and_then(Colour::new)
                .ok_or(Why::Colour256(n))
        }
        Some(2) => Err(Why::TrueColour),
        _ => Err(Why::NotColour),
    }
}

/// A piece of text: plain text or one escape sequence
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Text without the escape character
    Text(&'a str),
    /// One escape sequence, from its `ESC` to its last byte; an unfinished one up to where it stops
    Escape(&'a str),
}

/// The pieces of `text`, in order
pub fn pieces(text: &str) -> Pieces<'_> {
    Pieces { rest: text }
}

/// The iterator [`pieces`] gives
#[derive(Debug, Clone)]
pub struct Pieces<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        if self.rest.is_empty() {
            return None;
        }
        let at = self.rest.find(ESC).unwrap_or(self.rest.len());
        let (piece, rest) = if at > 0 {
            let (text, rest) = self.rest.split_at(at);
            (Piece::Text(text), rest)
        } else {
            let len = sequence_len(self.rest);
            let (escape, rest) = self.rest.split_at(len);
            (Piece::Escape(escape), rest)
        };
        self.rest = rest;
        Some(piece)
    }
}

/// Bytes of the escape sequence `text` starts with: a CSI (`ESC [`) to its final byte, an OSC (`ESC ]`) to its
/// terminator, else `ESC` and the character after it. An unfinished one ends before the first byte that does not
/// belong to it, at [`SEQUENCE_BYTES_MAX`] at most.
fn sequence_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    debug_assert_eq!(bytes.first(), Some(&0x1b), "a sequence starts with ESC");
    let limit = bytes.len().min(SEQUENCE_BYTES_MAX);
    match bytes.get(1) {
        Some(b'[') => {
            for (i, &b) in bytes.iter().enumerate().take(limit).skip(2) {
                match b {
                    0x20..=0x3f => {}
                    0x40..=0x7e => return i + 1,
                    _ => return i,
                }
            }
            limit
        }
        Some(b']') => {
            for i in 2..limit {
                match bytes[i] {
                    0x07 => return i + 1,
                    0x1b if bytes.get(i + 1) == Some(&b'\\') => return i + 2,
                    0x1b => return i,
                    _ => {}
                }
            }
            limit
        }
        Some(_) => 1 + text[1..].chars().next().map_or(0, char::len_utf8),
        None => 1,
    }
}

/// The SGR parameters of the escape sequence `escape` (as [`Piece::Escape`] gives it), between `ESC [` and `m`
///
/// # Errors
///
/// It is no SGR sequence, or it is unfinished.
pub fn sgr(escape: &str) -> Result<&str, Why> {
    let Some(body) = escape.strip_prefix("\x1b[") else {
        let osc_open = escape.starts_with("\x1b]") && !finished_osc(escape);
        return Err(if osc_open || escape.len() < 2 {
            Why::Unfinished
        } else {
            Why::NotColour
        });
    };
    match body.as_bytes().last() {
        Some(b'm') => {
            let params = &body[..body.len() - 1];
            if params.bytes().all(|b| b.is_ascii_digit() || b == b';') {
                Ok(params)
            } else {
                Err(Why::NotColour)
            }
        }
        Some(0x40..=0x7e) => Err(Why::NotColour),
        _ => Err(Why::Unfinished),
    }
}

/// Whether an OSC sequence ends with its terminator
fn finished_osc(escape: &str) -> bool {
    escape.ends_with('\x07') || escape.ends_with("\x1b\\")
}

/// Why the page cannot show an escape or a character
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A sequence that is no colour or style: it moves the cursor, erases text or sets the title
    NotColour,
    /// A sequence the text ends inside, or that runs into text it cannot hold
    Unfinished,
    /// An SGR parameter that is no number from 0 to 65535
    Number(std::num::IntErrorKind),
    /// An SGR code other than a colour, bold, faint, italic, underline or strike (blink, inverse, hidden, fonts)
    Attribute(u16),
    /// A 256-colour index past 15
    Colour256(u16),
    /// A 24-bit colour
    TrueColour,
    /// A control character that rewrites the line or sounds the bell
    Control(char),
    /// An escape in a transcript's command line
    InCommand,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotColour => write!(
                f,
                "no colour or style: a page shows only SGR sequences (`ESC[...m`)"
            ),
            Self::Unfinished => write!(f, "an unfinished escape sequence"),
            Self::Number(kind) => write!(f, "an SGR parameter past 65535 ({kind:?})"),
            Self::Attribute(code) => write!(
                f,
                "SGR {code}: a page shows colours, bold, faint, italic, underline and strike only"
            ),
            Self::Colour256(n) => write!(
                f,
                "colour {n} of 256: a page shows the 16 terminal colours (0 to 15) in its own code colours"
            ),
            Self::TrueColour => write!(
                f,
                "a 24-bit colour: a page shows the 16 terminal colours in its own code colours"
            ),
            Self::Control(c) => write!(
                f,
                "the control character U+{:04X}: a page cannot rewrite a line",
                u32::from(*c)
            ),
            Self::InCommand => write!(
                f,
                "an escape in a command line: a transcript's commands are typed text, only output is coloured"
            ),
        }
    }
}

/// An escape or character the page cannot show, as written
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The sequence or character, as written
    pub sequence: String,
    /// Why the page cannot show it
    pub why: Why,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}`: {}", printable(&self.sequence), self.why)
    }
}

impl std::error::Error for Refusal {}

/// `text` with the escape character as `ESC` and other control characters as `\u{..}`
fn printable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            ESC => out.push_str("ESC"),
            c if c.is_control() => out.extend(c.escape_unicode()),
            c => out.push(c),
        }
    }
    out
}

/// The refusal of escape `escape`, or the style after it
///
/// # Errors
///
/// The escape is no SGR sequence the page shows.
pub fn apply(style: &mut Style, escape: &str) -> Result<(), Refusal> {
    sgr(escape)
        .and_then(|params| style.apply(params))
        .map_err(|why| Refusal {
            sequence: escape.to_owned(),
            why,
        })
}

/// Where in a transcript a refused escape or character is
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscapeError {
    /// Its line, counted from 1
    pub line: usize,
    /// Its column in characters, counted from 1
    pub column: usize,
    /// What and why
    pub refusal: Refusal,
}

impl fmt::Display for EscapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.refusal
        )
    }
}

impl std::error::Error for EscapeError {}

/// Whether a transcript's escapes and characters can all be shown on a page.
///
/// # Errors
///
/// The first escape or control character the page cannot show, or an escape in a command line.
pub fn check_transcript(text: &str) -> Result<(), EscapeError> {
    let mut style = Style::default();
    let mut continued = false;
    for (index, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let command = continued || line.starts_with(PROMPT);
        continued = command && line.ends_with('\\');
        let at = |offset: usize, sequence: &str, why| EscapeError {
            line: index + 1,
            column: line[..offset].chars().count() + 1,
            refusal: Refusal {
                sequence: sequence.to_owned(),
                why,
            },
        };
        let mut offset = 0;
        for piece in pieces(line) {
            match piece {
                Piece::Text(text) => {
                    if let Some((i, c)) = text
                        .char_indices()
                        .find(|&(_, c)| c.is_control() && c != '\t')
                    {
                        return Err(at(offset + i, &c.to_string(), Why::Control(c)));
                    }
                }
                Piece::Escape(escape) if command => {
                    return Err(at(offset, escape, Why::InCommand));
                }
                Piece::Escape(escape) => {
                    apply(&mut style, escape).map_err(|r| at(offset, escape, r.why))?;
                }
            }
            offset += match piece {
                Piece::Text(s) | Piece::Escape(s) => s.len(),
            };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(params: &str) -> Result<Style, Why> {
        let mut s = Style::default();
        s.apply(params).map(|()| s)
    }

    #[test]
    fn splits_text_and_escapes() {
        let text = "a\x1b[1;31mred\x1b[0m \x1b]0;title\x07\x1b[2Jz\x1b7\x1b[";
        assert_eq!(
            pieces(text).collect::<Vec<_>>(),
            [
                Piece::Text("a"),
                Piece::Escape("\x1b[1;31m"),
                Piece::Text("red"),
                Piece::Escape("\x1b[0m"),
                Piece::Text(" "),
                Piece::Escape("\x1b]0;title\x07"),
                Piece::Escape("\x1b[2J"),
                Piece::Text("z"),
                Piece::Escape("\x1b7"),
                Piece::Escape("\x1b["),
            ]
        );
        assert_eq!(
            pieces("\x1b[31\nx").collect::<Vec<_>>(),
            [Piece::Escape("\x1b[31"), Piece::Text("\nx")]
        );
        let long = format!("\x1b[{}m", "1;".repeat(SEQUENCE_BYTES_MAX));
        assert_eq!(
            pieces(&long).next(),
            Some(Piece::Escape(&long[..SEQUENCE_BYTES_MAX]))
        );
    }

    #[test]
    fn reads_sgr_parameters_and_refuses_other_sequences() {
        assert_eq!(sgr("\x1b[1;31m"), Ok("1;31"));
        assert_eq!(sgr("\x1b[m"), Ok(""));
        assert_eq!(sgr("\x1b[2J"), Err(Why::NotColour));
        assert_eq!(sgr("\x1b[K"), Err(Why::NotColour));
        assert_eq!(sgr("\x1b[?25l"), Err(Why::NotColour));
        assert_eq!(sgr("\x1b[38:5:1m"), Err(Why::NotColour));
        assert_eq!(sgr("\x1b]0;t\x07"), Err(Why::NotColour));
        assert_eq!(sgr("\x1b]0;t"), Err(Why::Unfinished));
        assert_eq!(sgr("\x1b7"), Err(Why::NotColour));
        assert_eq!(sgr("\x1b[31"), Err(Why::Unfinished));
        assert_eq!(sgr("\x1b"), Err(Why::Unfinished));
    }

    #[test]
    fn applies_colours_and_styles() {
        let red = Colour::new(1);
        assert_eq!(
            style("1;31"),
            Ok(Style {
                fg: red,
                bold: true,
                ..Style::default()
            })
        );
        assert_eq!(
            style("97;104").map(|s| (s.fg, s.bg)),
            Ok((Colour::new(15), Colour::new(12)))
        );
        assert_eq!(
            style("38;5;9;48;5;0").map(|s| (s.fg, s.bg)),
            Ok((Colour::new(9), Colour::new(0)))
        );
        assert_eq!(
            style("1;2;3;4;9;22;23;24;29;31;39;41;49"),
            Ok(Style::default())
        );
        assert_eq!(style("1;31;0"), Ok(Style::default()));
        assert!(style("").unwrap().is_plain());
        assert!(!style("4").unwrap().is_plain());
    }

    #[test]
    fn refuses_what_has_no_place_in_the_page_colours() {
        assert_eq!(style("38;5;16"), Err(Why::Colour256(16)));
        assert_eq!(style("48;5;255"), Err(Why::Colour256(255)));
        assert_eq!(style("38;2;255;0;0"), Err(Why::TrueColour));
        assert_eq!(style("38;5"), Err(Why::NotColour));
        assert_eq!(style("38"), Err(Why::NotColour));
        assert_eq!(style("7"), Err(Why::Attribute(7)));
        assert_eq!(style("5"), Err(Why::Attribute(5)));
        assert_eq!(
            style("99999"),
            Err(Why::Number(std::num::IntErrorKind::PosOverflow))
        );
    }

    #[test]
    fn a_transcript_with_coloured_output_reads() {
        let text =
            "$ pw power watch \\\n  --once\n\x1b[1mrail\x1b[0m  \x1b[32m3.31 V\x1b[m\r\n\tok\n";
        assert_eq!(check_transcript(text), Ok(()));
        assert_eq!(check_transcript("plain\n"), Ok(()));
    }

    #[test]
    fn a_transcript_names_the_escape_it_cannot_show() {
        let cases = [
            (
                "$ pw\nok \x1b[2J\n",
                "line 2, column 4: `ESC[2J`: no colour or style: a page shows only SGR sequences (`ESC[...m`)",
            ),
            (
                "\x1b[38;5;196mred\n",
                "line 1, column 1: `ESC[38;5;196m`: colour 196 of 256: a page shows the 16 terminal colours (0 to 15) in its own code colours",
            ),
            (
                "é \x1b[38;2;1;2;3mx\n",
                "line 1, column 3: `ESC[38;2;1;2;3m`: a 24-bit colour: a page shows the 16 terminal colours in its own code colours",
            ),
            (
                "a\x1b[7mb\n",
                "line 1, column 2: `ESC[7m`: SGR 7: a page shows colours, bold, faint, italic, underline and strike only",
            ),
            (
                "10%\r20%\n",
                "line 1, column 4: `\\u{d}`: the control character U+000D: a page cannot rewrite a line",
            ),
            (
                "x\x08y\n",
                "line 1, column 2: `\\u{8}`: the control character U+0008: a page cannot rewrite a line",
            ),
            (
                "out\n$ pw \x1b[1mpower\x1b[0m\n",
                "line 2, column 6: `ESC[1m`: an escape in a command line: a transcript's commands are typed text, only output is coloured",
            ),
            (
                "$ pw \\\n  \x1b[1m--x\n",
                "line 2, column 3: `ESC[1m`: an escape in a command line: a transcript's commands are typed text, only output is coloured",
            ),
            (
                "ok \x1b[31",
                "line 1, column 4: `ESC[31`: an unfinished escape sequence",
            ),
        ];
        for (text, message) in cases {
            let e = check_transcript(text).unwrap_err();
            assert_eq!(e.to_string(), message, "{text:?}");
        }
    }
}
