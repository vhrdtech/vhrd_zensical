//! The board block: a page shows a view of a board diagram as a figure.
//!
//! The block starts at the line's first column and names the diagram, `NAME.diagram.toml`, after `|`. Its options
//! are indented `key: value` lines, each optional and given once; it ends with `///`:
//!
//! ```text
//! /// board | b153
//!     view: power
//!     show: power, connectors
//!     hide: J101
//!     dim: usb, header
//!     highlight: Q201
//!     caption: VBUS runs from the plug to the receptacle through the switch.
//!     label: fig:vbus-path
//! ///
//! ```
//!
//! `view` names one of the diagram's views; without it the figure shows the diagram's default. `show`, `hide`,
//! `dim` and `highlight` take names separated by commas, as a view's lists do, and apply on top of the view
//! ([`super::diagram::Diagram::select`]). `caption` is one line under the figure; `label` is its figure label,
//! `fig:NAME`, which numbers it and lets the text refer to it ([`crate::numbers`]). [`find`] reads a page's blocks; blocks inside a fence are the fence's text.

use super::diagram::Lists;
use super::is_name;
use crate::blocks::{self, Lines};
use crate::numbers::{self, Kind, Label};
use std::fmt;

/// The line that opens a block, before ` | NAME`
pub const OPENER: &str = "/// board";

/// The keys a block takes
pub const KEYS: [&str; 7] = [
    "view",
    "show",
    "hide",
    "dim",
    "highlight",
    "caption",
    "label",
];

/// One block of a page
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardBlock {
    /// Its opening line, counted from 1
    pub line: usize,
    /// Its closing line, counted from 1
    pub end: usize,
    /// The diagram's name: the file `NAME.diagram.toml`
    pub diagram: String,
    /// The view; none: the diagram's default
    pub view: Option<String>,
    /// What it shows, hides, dims and highlights on top of the view
    pub lists: Lists,
    /// The caption; empty when there is none
    pub caption: String,
    /// The figure's label, `fig:NAME`
    pub label: Option<Label>,
}

/// Why a page's block does not read
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockError {
    /// No closing `///` before the page ends
    Unclosed {
        /// The opening line
        line: usize,
    },
    /// An opening line without `| NAME`, or a name that is no [`is_name`]
    Diagram {
        /// The opening line
        line: usize,
        /// The name as written
        name: String,
    },
    /// A line in the block that is not `    key: value`
    NotAnOption {
        /// The line
        line: usize,
    },
    /// A key other than [`KEYS`]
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
    /// A key without a value
    Empty {
        /// The line
        line: usize,
        /// The key
        key: &'static str,
    },
    /// A view or listed name that is no [`is_name`]
    Name {
        /// The line
        line: usize,
        /// The name as written
        name: String,
    },
    /// A label that is no `fig:NAME`
    BadLabel {
        /// The line
        line: usize,
        /// The label as written
        label: String,
    },
}

impl BlockError {
    /// The page line the error is on
    pub fn line(&self) -> usize {
        match self {
            Self::Unclosed { line }
            | Self::Diagram { line, .. }
            | Self::NotAnOption { line }
            | Self::UnknownKey { line, .. }
            | Self::Twice { line, .. }
            | Self::Empty { line, .. }
            | Self::Name { line, .. }
            | Self::BadLabel { line, .. } => *line,
        }
    }
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unclosed { line } => {
                write!(
                    f,
                    "line {line}: `{OPENER}` has no closing `{}`",
                    blocks::CLOSER
                )
            }
            Self::Diagram { line, name } => write!(
                f,
                "line {line}: `{OPENER} | NAME` names a diagram file NAME.diagram.toml; \"{name}\" is no name"
            ),
            Self::NotAnOption { line } => write!(
                f,
                "line {line}: a `{OPENER}` block holds only indented `key: value` lines"
            ),
            Self::UnknownKey { line, key } => write!(
                f,
                "line {line}: unknown key `{key}`; a `{OPENER}` block takes {}",
                KEYS.join(", ")
            ),
            Self::Twice { line, key } => write!(f, "line {line}: `{key}` given twice"),
            Self::Empty { line, key } => write!(f, "line {line}: `{key}` has no value"),
            Self::Name { line, name } => write!(
                f,
                "line {line}: \"{name}\" is no name: ASCII letters, digits and `_.-`, {} at most",
                super::NAME_CHARS_MAX
            ),
            Self::BadLabel { line, label } => write!(
                f,
                "line {line}: `{label}` is no figure label: `{}:NAME`, NAME {}",
                Kind::Figure.prefix(),
                numbers::NAME_RULE
            ),
        }
    }
}

impl std::error::Error for BlockError {}

/// The board blocks of a page's text, in page order.
///
/// # Errors
///
/// The first block that does not read.
pub fn find(text: &str) -> Result<Vec<BoardBlock>, BlockError> {
    blocks::find(text, OPENER, block)
}

/// The block whose opening line is `start`, its options and closer taken from `lines`
fn block(start: usize, diagram: &str, lines: &mut Lines<'_>) -> Result<BoardBlock, BlockError> {
    if !is_name(diagram) {
        return Err(BlockError::Diagram {
            line: start,
            name: diagram.to_owned(),
        });
    }
    let mut out = BoardBlock {
        line: start,
        end: start,
        diagram: diagram.to_owned(),
        view: None,
        lists: Lists::default(),
        caption: String::new(),
        label: None,
    };
    let mut seen = [false; KEYS.len()];
    for (index, line) in lines {
        let number = index + 1;
        if blocks::is_closer(line) {
            out.end = number;
            return Ok(out);
        }
        if line.trim().is_empty() {
            continue;
        }
        let (key, value) = blocks::option(line).ok_or(BlockError::NotAnOption { line: number })?;
        let k = key_index(number, key)?;
        if std::mem::replace(&mut seen[k], true) {
            return Err(BlockError::Twice {
                line: number,
                key: KEYS[k],
            });
        }
        out.set(number, KEYS[k], value)?;
    }
    Err(BlockError::Unclosed { line: start })
}

/// The index in [`KEYS`] of the key on line `line`
fn key_index(line: usize, key: &str) -> Result<usize, BlockError> {
    KEYS.iter()
        .position(|k| *k == key)
        .ok_or_else(|| BlockError::UnknownKey {
            line,
            key: key.to_owned(),
        })
}

impl BoardBlock {
    /// Sets the option `key`, one of [`KEYS`], to `value` from line `line`
    fn set(&mut self, line: usize, key: &'static str, value: &str) -> Result<(), BlockError> {
        if value.is_empty() {
            return Err(BlockError::Empty { line, key });
        }
        match key {
            "view" => self.view = Some(name(line, value)?),
            "label" => self.label = Some(figure_label(line, value)?),
            "caption" => value.clone_into(&mut self.caption),
            "show" => self.lists.show = Some(names(line, value)?),
            "hide" => self.lists.hide = names(line, value)?,
            "dim" => self.lists.dim = names(line, value)?,
            _ => self.lists.highlight = names(line, value)?,
        }
        Ok(())
    }
}

/// The figure label on line `line`
fn figure_label(line: usize, value: &str) -> Result<Label, BlockError> {
    match Label::parse(value) {
        Ok(Some(label)) if label.kind() == Kind::Figure => Ok(label),
        _ => Err(BlockError::BadLabel {
            line,
            label: value.to_owned(),
        }),
    }
}

fn name(line: usize, value: &str) -> Result<String, BlockError> {
    if is_name(value) {
        Ok(value.to_owned())
    } else {
        Err(BlockError::Name {
            line,
            name: value.to_owned(),
        })
    }
}

fn names(line: usize, value: &str) -> Result<Vec<String>, BlockError> {
    value.split(',').map(|n| name(line, n.trim())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fig(text: &str) -> Label {
        Label::parse(text).unwrap().unwrap()
    }

    #[test]
    fn reads_every_option() {
        let page = "# Power\n\n/// board | b153\n    view: power\n    show: power, connectors\n    hide: J101\n\n    dim: usb,header\n    highlight: Q201\n    caption: VBUS runs: plug to receptacle.\n    label: fig:vbus-path\n///\n\n```text\n/// board | x\n```\n/// board | b153\n///\n";
        let blocks = find(page).unwrap();
        assert_eq!(
            blocks[0],
            BoardBlock {
                line: 3,
                end: 12,
                diagram: "b153".to_owned(),
                view: Some("power".to_owned()),
                lists: Lists {
                    show: Some(vec!["power".to_owned(), "connectors".to_owned()]),
                    hide: vec!["J101".to_owned()],
                    dim: vec!["usb".to_owned(), "header".to_owned()],
                    highlight: vec!["Q201".to_owned()],
                },
                caption: "VBUS runs: plug to receptacle.".to_owned(),
                label: Some(fig("fig:vbus-path")),
            }
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!((blocks[1].line, blocks[1].end), (17, 18));
        assert_eq!(blocks[1].lists, Lists::default());
    }

    #[test]
    fn a_block_that_does_not_read_names_its_line() {
        let cases = [
            (
                "/// board | b\n    view: v\n",
                "line 1: `/// board` has no closing `///`",
            ),
            (
                "/// board\n///\n",
                "line 1: `/// board | NAME` names a diagram file NAME.diagram.toml; \"\" is no name",
            ),
            (
                "/// board | b 1\n///\n",
                "line 1: `/// board | NAME` names a diagram file NAME.diagram.toml; \"b 1\" is no name",
            ),
            (
                "/// board | b\nview: v\n///\n",
                "line 2: a `/// board` block holds only indented `key: value` lines",
            ),
            (
                "/// board | b\n    zoom: 2\n///\n",
                "line 2: unknown key `zoom`; a `/// board` block takes view, show, hide, dim, highlight, caption, label",
            ),
            (
                "/// board | b\n    dim: a\n    dim: b\n///\n",
                "line 3: `dim` given twice",
            ),
            (
                "/// board | b\n    caption:\n///\n",
                "line 2: `caption` has no value",
            ),
            (
                "/// board | b\n    dim: a,,b\n///\n",
                "line 2: \"\" is no name: ASCII letters, digits and `_.-`, 64 at most",
            ),
            (
                "x\n/// board | b\n    label: vbus-path\n///\n",
                "line 3: `vbus-path` is no figure label: `fig:NAME`, NAME lowercase letters, digits and `-`, at most 64 bytes",
            ),
            (
                "/// board | b\n    label: cast:watch\n///\n",
                "line 2: `cast:watch` is no figure label: `fig:NAME`, NAME lowercase letters, digits and `-`, at most 64 bytes",
            ),
        ];
        for (text, message) in cases {
            let e = find(text).unwrap_err();
            assert_eq!(e.to_string(), message, "{text:?}");
            assert!(message.starts_with(&format!("line {}:", e.line())));
        }
    }
}
