//! Terminal recordings: the blocks a page shows a recording with, and the recording's header.
//!
//! A page shows a running command's live output as an asciicast v2 recording, with a transcript of the same run as
//! its fallback. The block starts at the line's first column, names both files from the project root (as an
//! include does) and ends with `///`; the caption after `|` is optional:
//!
//! ```text
//! /// cast | pw power watch: the rails, once a second
//!     recording: docs/casts/power-watch.cast
//!     transcript: docs/casts/power-watch.txt
//!     label: cast:power-watch
//! ///
//! ```
//!
//! The optional `label` numbers the recording and lets pages refer to it (see [`crate::numbers`]).
//!
//! The transcript is shown as a `console` fence, its output's colours ([`crate::ansi`]) in the page's code colours; the recording is served beside the pages, so it lies under the
//! docs folder. [`find`] reads a page's blocks, [`header`] a recording's first line, [`served`] the path the site
//! serves a recording at, and [`check_page`] what `vz check` fails on a page. Blocks inside a fence are the
//! fence's text. Types and parsers only; the caller reads the files.

use crate::frame::Files;
use crate::numbers::{self, Kind, Label};
use std::collections::BTreeSet;
use std::fmt;

/// The casts extension's id in `markdown_extensions`
pub const EXTENSION: &str = "vhrd_zensical.casts";

/// The line that opens a block, before the optional ` | caption`
pub const OPENER: &str = "/// cast";

/// The line that closes a block
pub const CLOSER: &str = "///";

/// Bytes of a recording's first line at most: its header
// spirit-level: allow(exact-units-quantity) vz_core depends on serde and toml only; a caller passes it to take()
pub const HEADER_BYTES_MAX: usize = 4096;

/// Columns or rows of a recording at most
// spirit-level: allow(exact-units-quantity) a count of terminal cells, compared with the header's plain JSON numbers
pub const SIZE_MAX: u32 = 1000;

/// One block of a page
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cast {
    /// Its opening line, counted from 1
    pub line: usize,
    /// Its closing line, counted from 1
    pub end: usize,
    /// The caption after `|`, trimmed; empty when there is none
    pub caption: String,
    /// The asciicast v2 file, from the project root
    pub recording: String,
    /// The transcript, from the project root
    pub transcript: String,
    /// Its label, when it has one: `cast:NAME`
    pub label: Option<Label>,
}

/// Why a page's block does not read
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CastError {
    /// No closing `///` before the page ends
    Unclosed {
        /// The opening line
        line: usize,
    },
    /// A line in the block that is not `    key: value`
    NotAnOption {
        /// The line
        line: usize,
    },
    /// A key other than `recording`, `transcript` and `label`
    UnknownKey {
        /// The line
        line: usize,
        /// The key as written
        key: String,
    },
    /// A key given twice
    Twice {
        /// The line of the second
        line: usize,
        /// The key
        key: &'static str,
    },
    /// A block without one of its keys
    Missing {
        /// The opening line
        line: usize,
        /// The key
        key: &'static str,
    },
    /// A path that is absolute, empty or climbs out of the project with `..`
    BadPath {
        /// The line
        line: usize,
        /// The path as written
        path: String,
    },
    /// A label that is no `cast:NAME`
    BadLabel {
        /// The line
        line: usize,
        /// The label as written
        label: String,
    },
}

impl CastError {
    /// The page line the error is on
    pub fn line(&self) -> usize {
        match self {
            Self::Unclosed { line }
            | Self::NotAnOption { line }
            | Self::UnknownKey { line, .. }
            | Self::Twice { line, .. }
            | Self::Missing { line, .. }
            | Self::BadPath { line, .. }
            | Self::BadLabel { line, .. } => *line,
        }
    }
}

impl fmt::Display for CastError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unclosed { line } => {
                write!(f, "line {line}: `{OPENER}` has no closing `{CLOSER}`")
            }
            Self::NotAnOption { line } => write!(
                f,
                "line {line}: a `{OPENER}` block holds only `    key: value` lines"
            ),
            Self::UnknownKey { line, key } => write!(
                f,
                "line {line}: unknown key `{key}`; a `{OPENER}` block takes `recording`, `transcript` and `label`"
            ),
            Self::Twice { line, key } => write!(f, "line {line}: `{key}` given twice"),
            Self::Missing { line, key } => {
                write!(f, "line {line}: the `{OPENER}` block names no `{key}`")
            }
            Self::BadPath { line, path } => write!(
                f,
                "line {line}: `{path}` is no path from the project root (empty, absolute or with `..`)"
            ),
            Self::BadLabel { line, label } => write!(
                f,
                "line {line}: `{label}` is no recording label: `{}:NAME`, NAME {}",
                Kind::Recording.prefix(),
                numbers::NAME_RULE
            ),
        }
    }
}

impl std::error::Error for CastError {}

/// The blocks of a page's text, in page order.
///
/// # Errors
///
/// The first block that does not read.
pub fn find(text: &str) -> Result<Vec<Cast>, CastError> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let trimmed = line.trim();
        if let Some((ch, len)) = fence {
            if trimmed.len() >= len && trimmed.chars().all(|c| c == ch) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = crate::figures::fence_opening(trimmed) {
            fence = Some(open);
            continue;
        }
        let Some(caption) = opening(line) else {
            continue;
        };
        out.push(block(index + 1, caption, &mut lines)?);
    }
    Ok(out)
}

/// The block whose opening line is `start`, its options and closer taken from `lines`
fn block<'a>(
    start: usize,
    caption: &str,
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
) -> Result<Cast, CastError> {
    let mut recording = None;
    let mut transcript = None;
    let mut label = None;
    for (index, line) in lines {
        let number = index + 1;
        if line.trim_end() == CLOSER {
            let missing = |key| CastError::Missing { line: start, key };
            return Ok(Cast {
                line: start,
                end: number,
                caption: caption.to_owned(),
                recording: recording.ok_or_else(|| missing("recording"))?,
                transcript: transcript.ok_or_else(|| missing("transcript"))?,
                label,
            });
        }
        if line.trim().is_empty() {
            continue;
        }
        let (key, value) = option(line).ok_or(CastError::NotAnOption { line: number })?;
        if key == "label" {
            if label.is_some() {
                return Err(CastError::Twice {
                    line: number,
                    key: "label",
                });
            }
            match Label::parse(value) {
                Ok(Some(parsed)) if parsed.kind() == Kind::Recording => label = Some(parsed),
                _ => {
                    return Err(CastError::BadLabel {
                        line: number,
                        label: value.to_owned(),
                    });
                }
            }
            continue;
        }
        let (slot, key) = match key {
            "recording" => (&mut recording, "recording"),
            "transcript" => (&mut transcript, "transcript"),
            key => {
                return Err(CastError::UnknownKey {
                    line: number,
                    key: key.to_owned(),
                });
            }
        };
        if slot.is_some() {
            return Err(CastError::Twice { line: number, key });
        }
        if !is_project_path(value) {
            return Err(CastError::BadPath {
                line: number,
                path: value.to_owned(),
            });
        }
        *slot = Some(value.to_owned());
    }
    Err(CastError::Unclosed { line: start })
}

/// The caption of an opening line, empty when it has none
fn opening(line: &str) -> Option<&str> {
    let rest = line.trim_end().strip_prefix(OPENER)?;
    if rest.is_empty() {
        return Some("");
    }
    rest.trim_start().strip_prefix('|').map(str::trim)
}

/// An indented `key: value` line
fn option(line: &str) -> Option<(&str, &str)> {
    if !line.starts_with([' ', '\t']) {
        return None;
    }
    let (key, value) = line.trim().split_once(':')?;
    let key = key.trim_end();
    (!key.is_empty() && !key.contains(char::is_whitespace)).then_some((key, value.trim()))
}

/// Whether `path` names a file from the project root: relative, without `..`, `/` separators
fn is_project_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.split('/').any(|part| part == "..")
}

/// The path a recording is served at, from the site's root: its path below the docs folder `docs`; `None` when it
/// lies outside it, so the site does not serve it
pub fn served<'a>(recording: &'a str, docs: &str) -> Option<&'a str> {
    let docs = docs.trim_start_matches("./").trim_end_matches('/');
    let recording = recording.trim_start_matches("./");
    if docs.is_empty() || docs == "." {
        return Some(recording);
    }
    recording
        .strip_prefix(docs)?
        .strip_prefix('/')
        .filter(|rest| !rest.is_empty())
}

/// What a recording's header says: its terminal's size
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Columns
    pub width: u32,
    /// Rows
    pub height: u32,
}

/// Why a recording's first line is no asciicast v2 header
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderError {
    /// The file is empty
    Empty,
    /// The first line is longer than [`HEADER_BYTES_MAX`]
    TooLong,
    /// The first line is no JSON object
    NotJson(String),
    /// `version` is not 2
    Version(String),
    /// `width` or `height` is missing, zero or over [`SIZE_MAX`]
    Size,
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty, no asciicast header"),
            Self::TooLong => write!(
                f,
                "its first line is over {HEADER_BYTES_MAX} bytes: no asciicast header"
            ),
            Self::NotJson(why) => write!(f, "its first line is no JSON object: {why}"),
            Self::Version(v) => write!(f, "asciicast version {v}; the kit plays version 2"),
            Self::Size => write!(
                f,
                "its header needs a `width` and a `height` from 1 to {SIZE_MAX}"
            ),
        }
    }
}

impl std::error::Error for HeaderError {}

/// The header of a recording whose first line (without its newline, as the caller read it) is `first`
///
/// # Errors
///
/// The line is no asciicast v2 header.
pub fn header(first: &str) -> Result<Header, HeaderError> {
    if first.trim().is_empty() {
        return Err(HeaderError::Empty);
    }
    if first.len() > HEADER_BYTES_MAX {
        return Err(HeaderError::TooLong);
    }
    let value: serde_json::Value =
        serde_json::from_str(first).map_err(|e| HeaderError::NotJson(e.to_string()))?;
    let object = value
        .as_object()
        .ok_or_else(|| HeaderError::NotJson("not an object".to_owned()))?;
    match object.get("version") {
        Some(v) if v.as_u64() == Some(2) => {}
        Some(v) => return Err(HeaderError::Version(v.to_string())),
        None => return Err(HeaderError::Version("none".to_owned())),
    }
    let size = |key| {
        object
            .get(key)
            .and_then(serde_json::Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| (1..=SIZE_MAX).contains(n))
            .ok_or(HeaderError::Size)
    };
    Ok(Header {
        width: size("width")?,
        height: size("height")?,
    })
}

/// Which file of a block a problem is about
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The asciicast file
    Recording,
    /// The transcript
    Transcript,
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Recording => "recording",
            Self::Transcript => "transcript",
        })
    }
}

/// What is wrong with a file a block names
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileFault {
    /// No such file
    Missing,
    /// It is there but does not read
    Unreadable(String),
    /// A transcript without text
    Empty,
    /// A recording outside the docs folder, which the site does not serve
    NotServed,
    /// A recording without an asciicast v2 header
    Header(HeaderError),
    /// A transcript with an escape or control character the page cannot show
    Escape(crate::ansi::EscapeError),
}

/// One thing wrong with a page's terminal recordings
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CastProblem {
    /// A block that does not read
    Block {
        /// The page, under the docs folder
        page: String,
        /// Why
        error: CastError,
    },
    /// A file a block names that is not fit to show
    File {
        /// The page, under the docs folder
        page: String,
        /// The block's opening line
        line: usize,
        /// Which file
        role: Role,
        /// Its path from the project root
        path: String,
        /// What is wrong
        fault: FileFault,
    },
}

impl fmt::Display for CastProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Block { page, error } => write!(f, "{page}: {error}"),
            Self::File {
                page,
                line,
                role,
                path,
                fault,
            } => {
                write!(f, "{page}: line {line}: the {role} `{path}`: ")?;
                match fault {
                    FileFault::Missing => write!(f, "no such file"),
                    FileFault::Unreadable(why) => write!(f, "unreadable: {why}"),
                    FileFault::Empty => write!(f, "empty"),
                    FileFault::NotServed => {
                        write!(f, "outside the docs folder, so the site does not serve it")
                    }
                    FileFault::Header(e) => write!(f, "{e}"),
                    FileFault::Escape(e) => write!(f, "{e}"),
                }
            }
        }
    }
}

impl std::error::Error for CastProblem {}

/// What keeps a transcript whose text is `text` from being shown, if anything
pub fn transcript_fault(text: &str) -> Option<FileFault> {
    if text.trim().is_empty() {
        return Some(FileFault::Empty);
    }
    crate::ansi::check_transcript(text)
        .err()
        .map(FileFault::Escape)
}

/// The problems of the blocks of page `page`, whose text is `text`, reading their files through `files`; the
/// files the blocks name go into `included`
pub fn check_page(
    page: &str,
    text: &str,
    files: &mut impl Files,
    included: &mut BTreeSet<String>,
) -> Vec<CastProblem> {
    let casts = match find(text) {
        Ok(casts) => casts,
        Err(error) => {
            return vec![CastProblem::Block {
                page: page.to_owned(),
                error,
            }];
        }
    };
    let mut problems = Vec::new();
    for cast in casts {
        let fault = |role, path: &str, fault| CastProblem::File {
            page: page.to_owned(),
            line: cast.line,
            role,
            path: path.to_owned(),
            fault,
        };
        let recording = if served(&cast.recording, files.docs()).is_none() {
            Some(FileFault::NotServed)
        } else {
            match files.first_line(&cast.recording) {
                Ok(Some(first)) => header(&first).err().map(FileFault::Header),
                Ok(None) => Some(FileFault::Missing),
                Err(why) => Some(FileFault::Unreadable(why)),
            }
        };
        if let Some(f) = recording {
            problems.push(fault(Role::Recording, &cast.recording, f));
        }
        let transcript = match files.file(&cast.transcript) {
            Ok(Some(text)) => transcript_fault(&text),
            Ok(None) => Some(FileFault::Missing),
            Err(why) => Some(FileFault::Unreadable(why)),
        };
        if let Some(f) = transcript {
            problems.push(fault(Role::Transcript, &cast.transcript, f));
        }
        included.insert(cast.recording);
        included.insert(cast.transcript);
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Power\n\n/// cast | pw power watch: the rails\n    recording: docs/casts/w.cast\n    transcript: docs/casts/w.txt\n    label: cast:watch\n///\n\n```text\n/// cast\n```\n\n/// cast\n    transcript: t.txt\n\n    recording: r.cast\n///\n";

    #[test]
    fn finds_each_block_outside_fences() {
        let casts = find(PAGE).unwrap();
        assert_eq!(
            casts,
            [
                Cast {
                    line: 3,
                    end: 7,
                    caption: "pw power watch: the rails".to_owned(),
                    recording: "docs/casts/w.cast".to_owned(),
                    transcript: "docs/casts/w.txt".to_owned(),
                    label: Some(Label::parse("cast:watch").unwrap().unwrap()),
                },
                Cast {
                    line: 13,
                    end: 17,
                    caption: String::new(),
                    recording: "r.cast".to_owned(),
                    transcript: "t.txt".to_owned(),
                    label: None,
                },
            ]
        );
    }

    #[test]
    fn an_indented_or_longer_opener_is_text() {
        assert_eq!(find("  /// cast\n///\n").unwrap(), []);
        assert_eq!(find("/// castle\n").unwrap(), []);
    }

    #[test]
    fn a_block_that_does_not_read_names_its_line() {
        let cases = [
            (
                "/// cast\n    recording: a\n",
                "line 1: `/// cast` has no closing `///`",
            ),
            (
                "/// cast\nrecording: a\n///\n",
                "line 2: a `/// cast` block holds only `    key: value` lines",
            ),
            (
                "/// cast\n    loop: no\n///\n",
                "line 2: unknown key `loop`; a `/// cast` block takes `recording`, `transcript` and `label`",
            ),
            (
                "/// cast\n    label: fig:watch\n///\n",
                "line 2: `fig:watch` is no recording label: `cast:NAME`, NAME lowercase letters, digits and `-`, at most 64 bytes",
            ),
            (
                "/// cast\n    label: cast:Watch\n///\n",
                "line 2: `cast:Watch` is no recording label: `cast:NAME`, NAME lowercase letters, digits and `-`, at most 64 bytes",
            ),
            (
                "/// cast\n    label: cast:a\n    label: cast:b\n///\n",
                "line 3: `label` given twice",
            ),
            (
                "/// cast\n    recording: a\n    recording: b\n///\n",
                "line 3: `recording` given twice",
            ),
            (
                "x\n/// cast\n    recording: a\n///\n",
                "line 2: the `/// cast` block names no `transcript`",
            ),
            (
                "/// cast\n    recording: ../a\n///\n",
                "line 2: `../a` is no path from the project root (empty, absolute or with `..`)",
            ),
            (
                "/// cast\n    recording: /a\n///\n",
                "line 2: `/a` is no path from the project root (empty, absolute or with `..`)",
            ),
            (
                "/// cast\n    recording:\n///\n",
                "line 2: `` is no path from the project root (empty, absolute or with `..`)",
            ),
        ];
        for (text, message) in cases {
            let e = find(text).unwrap_err();
            assert_eq!(e.to_string(), message, "{text:?}");
            assert_eq!(
                e.to_string(),
                format!(
                    "line {}{}",
                    e.line(),
                    &message[message.find(':').unwrap()..]
                )
            );
        }
    }

    #[test]
    fn a_recording_is_served_from_below_the_docs_folder() {
        assert_eq!(served("docs/casts/w.cast", "docs"), Some("casts/w.cast"));
        assert_eq!(served("pages/w.cast", "./pages/"), Some("w.cast"));
        assert_eq!(served("w.cast", "."), Some("w.cast"));
        assert_eq!(served("target/w.cast", "docs"), None);
        assert_eq!(served("docsx/w.cast", "docs"), None);
        assert_eq!(served("docs", "docs"), None);
    }

    #[test]
    fn reads_a_v2_header_and_refuses_others() {
        assert_eq!(
            header(r#"{"version": 2, "width": 110, "height": 32, "env": {}}"#),
            Ok(Header {
                width: 110,
                height: 32
            })
        );
        let cases = [
            ("", "empty, no asciicast header"),
            (
                "[0.1, \"o\", \"x\"]",
                "its first line is no JSON object: not an object",
            ),
            (
                r#"{"version": 3, "term": {"cols": 80, "rows": 24}}"#,
                "asciicast version 3; the kit plays version 2",
            ),
            (
                r#"{"width": 80, "height": 24}"#,
                "asciicast version none; the kit plays version 2",
            ),
            (
                r#"{"version": 2, "width": 0, "height": 24}"#,
                "its header needs a `width` and a `height` from 1 to 1000",
            ),
            (
                r#"{"version": 2, "width": 80}"#,
                "its header needs a `width` and a `height` from 1 to 1000",
            ),
        ];
        for (line, message) in cases {
            assert_eq!(header(line).unwrap_err().to_string(), message, "{line}");
        }
        assert!(matches!(header("{"), Err(HeaderError::NotJson(_))));
        assert_eq!(
            header(&" ".repeat(HEADER_BYTES_MAX + 1)),
            Err(HeaderError::Empty)
        );
        let long = format!(
            "{{\"version\": 2, \"x\": \"{}\"}}",
            "a".repeat(HEADER_BYTES_MAX)
        );
        assert_eq!(header(&long), Err(HeaderError::TooLong));
    }
}
