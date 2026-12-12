//! Numbered figures, tables and recordings, and the references pages make to them.
//!
//! A `<figure>` whose `id` is a label gets a number in its caption. The label's kind names what it is:
//!
//! | Label        | Shown as     | What                                       |
//! |--------------|--------------|--------------------------------------------|
//! | `fig:NAME`   | Figure 2.14  | a drawing, a chart, a diagram, a board     |
//! | `tbl:NAME`   | Table 2.3    | a table                                    |
//! | `cast:NAME`  | Recording 4.1| a terminal recording (its block's `label`) |
//!
//! ```text
//! <figure class="vz-figure" id="fig:wire-sizes" markdown="0">
//! --8<-- "docs/generated/wire_sizes.svg"
//! <figcaption>Mean size over the smallest encoding, per format.</figcaption>
//! </figure>
//! ```
//!
//! NAME is lowercase letters, digits and `-`. A `/// cast` block takes its label as `label: cast:NAME` (see
//! [`crate::casts`]), a `/// board` block as `label: fig:NAME` (see [`crate::board::block`]). A labelled figure holds a `<figcaption>`, where its number goes.
//!
//! A chapter is a top-level section of the nav, counted from 1 in nav order. An item's number is its chapter's and
//! its place among the chapter's items of its kind, in click order: `Figure 2.14` is the fourteenth figure of the
//! second section. A label names one item in the whole book.
//!
//! A page refers to an item with `[[fig:NAME]]`: the reference shows as `Figure 2.14`, linked to the item.
//!
//! [`items`] reads a page's labelled items, [`figures`] only its `<figure>` tags, [`references`] its references,
//! [`Numbering`] numbers a book's items, and [`check`] finds what `vz check` fails. Figures and references inside
//! a fence are the fence's text, and so are references inside a code span. Types and parsers only; the caller
//! reads the files.

use crate::board;
use crate::casts;
use crate::figures::{attribute_in, fence_opening};
use crate::frame::{Nav, NavError};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The numbers extension's id in `markdown_extensions`
pub const EXTENSION: &str = "vhrd_zensical.numbers";

/// Bytes of a label's name at most, after its kind
pub const NAME_BYTES_MAX: usize = 64;

/// What a label's name may hold, for error messages
pub const NAME_RULE: &str = "lowercase letters, digits and `-`, at most 64 bytes";

/// What a numbered item is
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A drawing, a chart or a diagram: `fig:`
    Figure,
    /// A table: `tbl:`
    Table,
    /// A terminal recording: `cast:`
    Recording,
}

impl Kind {
    /// Every kind
    pub const ALL: [Self; 3] = [Self::Figure, Self::Table, Self::Recording];

    /// The label's prefix before `:`
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Figure => "fig",
            Self::Table => "tbl",
            Self::Recording => "cast",
        }
    }

    /// The word its number follows in a caption and a reference
    pub fn name(self) -> &'static str {
        match self {
            Self::Figure => "Figure",
            Self::Table => "Table",
            Self::Recording => "Recording",
        }
    }

    fn from_prefix(prefix: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.prefix() == prefix)
    }
}

/// A label: a kind and a name, `fig:wire-sizes`
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Label {
    kind: Kind,
    text: String,
}

/// A text that starts as a label (`fig:`) but whose name is not one
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLabel {
    /// The text as written
    pub label: String,
}

impl fmt::Display for BadLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = self.label.split_once(':').map_or("", |(kind, _)| kind);
        write!(
            f,
            "`{}` is no label: `{kind}:NAME`, NAME {NAME_RULE}",
            self.label
        )
    }
}

impl std::error::Error for BadLabel {}

impl Label {
    /// Reads a label; `Ok(None)` when `text` does not start with a kind's prefix and `:`, so it is no label at all
    ///
    /// # Errors
    ///
    /// It starts with a kind's prefix, but its name is empty, too long or holds other characters.
    pub fn parse(text: &str) -> Result<Option<Self>, BadLabel> {
        let Some((prefix, name)) = text.split_once(':') else {
            return Ok(None);
        };
        let Some(kind) = Kind::from_prefix(prefix) else {
            return Ok(None);
        };
        let fits = !name.is_empty()
            && name.len() <= NAME_BYTES_MAX
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !fits {
            return Err(BadLabel {
                label: text.to_owned(),
            });
        }
        Ok(Some(Self {
            kind,
            text: text.to_owned(),
        }))
    }

    /// What it labels
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The label as written
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// One labelled item of a page
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Its label
    pub label: Label,
    /// The line of its `<figure>` tag or its block's opening, counted from 1
    pub line: usize,
}

/// Why a labelled item of a page is not fit to number
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemFault {
    /// Its `id` starts as a label but is none
    BadLabel(BadLabel),
    /// A labelled `<figure>` without a `<figcaption>` to show its number
    NoCaption(Label),
}

/// A labelled item of a page that is not fit to number
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemError {
    /// The line of its `<figure>` tag, counted from 1
    pub line: usize,
    /// What is wrong
    pub fault: ItemFault,
}

impl fmt::Display for ItemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = self.line;
        match &self.fault {
            ItemFault::BadLabel(bad) => write!(f, "line {line}: {bad}"),
            ItemFault::NoCaption(label) => write!(
                f,
                "line {line}: figure `{label}` has no `<figcaption>` to show its number"
            ),
        }
    }
}

impl std::error::Error for ItemError {}

/// The lines of `text` outside fences, with their numbers from 1
fn outside_fences(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut fence: Option<(char, usize)> = None;
    text.lines().enumerate().filter_map(move |(index, line)| {
        let trimmed = line.trim();
        if let Some((ch, len)) = fence {
            if trimmed.len() >= len && trimmed.chars().all(|c| c == ch) {
                fence = None;
            }
            return None;
        }
        if let Some(open) = fence_opening(trimmed) {
            fence = Some(open);
            return None;
        }
        Some((index + 1, line))
    })
}

/// The opening `<figure ...>` tag a line starts with, without its `<` and `>`
fn figure_tag(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("<figure")?;
    if !rest.starts_with(|c: char| c.is_whitespace() || c == '>') {
        return None;
    }
    Some(&rest[..rest.find('>').unwrap_or(rest.len())])
}

/// Where the `<figcaption` of the figure opening on line `line` (from 1) is: its line from 1 and the byte offset of
/// its tag's end, after `>`; `None` when `</figure>` or the text's end comes first
pub fn caption_at(lines: &[&str], line: usize) -> Option<(usize, usize)> {
    let first = line.checked_sub(1)?;
    let mut skip = lines.get(first)?.find('>').map_or(usize::MAX, |at| at + 1);
    for (index, text) in lines.iter().enumerate().skip(first) {
        let from = skip.min(text.len());
        skip = 0;
        let rest = &text[from..];
        let caption = rest.find("<figcaption");
        let close = rest.find("</figure>");
        match (caption, close) {
            (Some(at), close) if close.is_none_or(|c| at < c) => {
                let end = rest[at..].find('>')? + at + 1;
                return Some((index + 1, from + end));
            }
            (_, Some(_)) => return None,
            _ => {}
        }
    }
    None
}

/// The labelled `<figure>` tags of a page's text, in page order, and those not fit to number.
///
/// A `<figure>` tag starts its line; its `id` is a label (`fig:`, `tbl:`, `cast:`) or it is no numbered item.
pub fn figures(text: &str) -> (Vec<Item>, Vec<ItemError>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut items = Vec::new();
    let mut errors = Vec::new();
    for (line, content) in outside_fences(text) {
        let Some(id) = figure_tag(content).and_then(|tag| attribute_in(tag, "id")) else {
            continue;
        };
        match Label::parse(id) {
            Ok(None) => {}
            Err(bad) => errors.push(ItemError {
                line,
                fault: ItemFault::BadLabel(bad),
            }),
            Ok(Some(label)) => {
                if caption_at(&lines, line).is_none() {
                    errors.push(ItemError {
                        line,
                        fault: ItemFault::NoCaption(label),
                    });
                } else {
                    items.push(Item { label, line });
                }
            }
        }
    }
    (items, errors)
}

/// The labelled items of a page's text as its author writes it, in page order: its `<figure>` tags, its
/// recording blocks and its board blocks, and the figures not fit to number.
///
/// A page whose recording blocks do not read gives no recordings: [`casts::check_page`] and the casts extension
/// name the block. A page whose board blocks do not read gives no boards, for the same reason.
pub fn items(text: &str) -> (Vec<Item>, Vec<ItemError>) {
    let (mut items, errors) = figures(text);
    if let Ok(found) = casts::find(text) {
        items.extend(found.into_iter().filter_map(|cast| {
            cast.label.map(|label| Item {
                label,
                line: cast.line,
            })
        }));
    }
    if let Ok(found) = board::block::find(text) {
        items.extend(found.into_iter().filter_map(|block| {
            block.label.map(|label| Item {
                label,
                line: block.line,
            })
        }));
    }
    items.sort_by_key(|item| item.line);
    (items, errors)
}

/// One reference of a page: `[[fig:NAME]]`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The label as written between the brackets
    pub label: String,
    /// Its line, counted from 1
    pub line: usize,
}

/// The references of a page's text, in page order; those in a fence or a code span are text
pub fn references(text: &str) -> Vec<Reference> {
    let mut out = Vec::new();
    for (line, content) in outside_fences(text) {
        for prose in outside_code_spans(content) {
            let mut rest = prose;
            while let Some(at) = rest.find("[[") {
                rest = &rest[at + 2..];
                let Some(end) = rest.find("]]") else { break };
                let inner = &rest[..end];
                let is_reference = inner.split_once(':').is_some_and(|(kind, name)| {
                    Kind::from_prefix(kind).is_some()
                        && !name.is_empty()
                        && !name.contains(['[', ']', '|', '`'])
                });
                if is_reference {
                    out.push(Reference {
                        label: inner.to_owned(),
                        line,
                    });
                    rest = &rest[end + 2..];
                }
            }
        }
    }
    out
}

/// The parts of a line outside its code spans: a run of backticks to the next run of the same length
fn outside_code_spans(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut at = 0;
    let bytes = line.as_bytes();
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let run = bytes[at..].iter().take_while(|b| **b == b'`').count();
        let opening = at;
        at += run;
        let mut probe = at;
        let mut closed = None;
        while probe < bytes.len() {
            if bytes[probe] == b'`' {
                let len = bytes[probe..].iter().take_while(|b| **b == b'`').count();
                if len == run {
                    closed = Some(probe + len);
                    break;
                }
                probe += len;
            } else {
                probe += 1;
            }
        }
        if let Some(end) = closed {
            parts.push(&line[start..opening]);
            start = end;
            at = end;
        }
    }
    parts.push(&line[start..]);
    parts
}

/// The pages of a nav once each, in click order, with their chapters: the place of their top-level section, from 1
pub fn chapters(nav: &Nav) -> Vec<(usize, &str)> {
    let mut seen = BTreeSet::new();
    nav.pages
        .iter()
        .filter(|p| seen.insert(p.page.as_str()))
        .filter_map(|p| {
            let chapter = nav.sections.iter().position(|s| *s == p.part)?;
            Some((chapter + 1, p.page.as_str()))
        })
        .collect()
}

/// The docs folder a book names when it names none
pub const DEFAULT_DOCS_DIR: &str = "docs";

/// The parts of a book's `zensical.toml` that number its items: its docs folder and its nav
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookPages {
    /// `project.docs_dir`, [`DEFAULT_DOCS_DIR`] when absent
    pub docs_dir: String,
    /// `project.nav`; empty when the book names none
    pub nav: Nav,
}

/// Why `zensical.toml` does not give a book's pages
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookPagesError {
    /// It is no TOML
    Toml(toml::de::Error),
    /// It has no `[project]` table
    NoProject,
    /// Its nav cannot be read in click order
    Nav(NavError),
}

impl fmt::Display for BookPagesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(e) => write!(f, "{e}"),
            Self::NoProject => f.write_str("no [project] table"),
            Self::Nav(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for BookPagesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(e) => Some(e),
            Self::NoProject => None,
            Self::Nav(e) => Some(e),
        }
    }
}

impl BookPages {
    /// Reads them from the text of `zensical.toml`
    ///
    /// # Errors
    ///
    /// It is no TOML, has no `[project]` table, or its nav cannot be read.
    pub fn parse(text: &str) -> Result<Self, BookPagesError> {
        let doc: toml::Table = text.parse().map_err(BookPagesError::Toml)?;
        let project = doc
            .get("project")
            .and_then(toml::Value::as_table)
            .ok_or(BookPagesError::NoProject)?;
        let docs_dir = project
            .get("docs_dir")
            .and_then(toml::Value::as_str)
            .unwrap_or(DEFAULT_DOCS_DIR)
            .to_owned();
        let nav = match project.get("nav").and_then(toml::Value::as_array) {
            Some(nav) => Nav::from_toml(nav).map_err(BookPagesError::Nav)?,
            None => Nav::default(),
        };
        Ok(Self { docs_dir, nav })
    }
}

/// A numbered item of the book
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbered {
    /// What it is
    pub kind: Kind,
    /// The page it is on, under the docs folder
    pub page: String,
    /// Its line on the page, counted from 1
    pub line: usize,
    /// Its chapter, from 1
    pub chapter: usize,
    /// Its place among its chapter's items of its kind, from 1
    pub index: usize,
}

impl Numbered {
    /// Its number: `2.14`
    pub fn number(&self) -> String {
        format!("{}.{}", self.chapter, self.index)
    }

    /// Its name and number, as captions and references show it: `Figure 2.14`
    pub fn text(&self) -> String {
        format!("{} {}", self.kind.name(), self.number())
    }
}

/// A label two items of the book carry
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Twice {
    /// The label
    pub label: String,
    /// The page of the later item
    pub page: String,
    /// Its line, from 1
    pub line: usize,
    /// The page of the first item
    pub first_page: String,
    /// Its line, from 1
    pub first_line: usize,
}

impl fmt::Display for Twice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: label `{}` is already on {}:{}; a label names one item in the book",
            self.page, self.line, self.label, self.first_page, self.first_line
        )
    }
}

impl std::error::Error for Twice {}

/// A book's numbered items, by label
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Numbering {
    labels: BTreeMap<String, Numbered>,
    pages: BTreeMap<String, Vec<String>>,
}

impl Numbering {
    /// Numbers the items of a book's pages, given once each in click order with their chapters ([`chapters`]);
    /// a label seen before keeps its first item, and each later one is a [`Twice`]
    pub fn build<'a>(
        pages: impl IntoIterator<Item = (usize, &'a str, &'a [Item])>,
    ) -> (Self, Vec<Twice>) {
        let mut out = Self::default();
        let mut twice = Vec::new();
        let mut counts: BTreeMap<(usize, Kind), usize> = BTreeMap::new();
        for (chapter, page, items) in pages {
            for item in items {
                let label = item.label.as_str();
                if let Some(first) = out.labels.get(label) {
                    twice.push(Twice {
                        label: label.to_owned(),
                        page: page.to_owned(),
                        line: item.line,
                        first_page: first.page.clone(),
                        first_line: first.line,
                    });
                    continue;
                }
                let count = counts.entry((chapter, item.label.kind())).or_default();
                *count += 1;
                out.labels.insert(
                    label.to_owned(),
                    Numbered {
                        kind: item.label.kind(),
                        page: page.to_owned(),
                        line: item.line,
                        chapter,
                        index: *count,
                    },
                );
                out.pages
                    .entry(page.to_owned())
                    .or_default()
                    .push(label.to_owned());
            }
        }
        (out, twice)
    }

    /// The item a label names
    pub fn get(&self, label: &str) -> Option<&Numbered> {
        self.labels.get(label)
    }

    /// The labels of a page's numbered items, in page order
    pub fn on_page(&self, page: &str) -> &[String] {
        self.pages.get(page).map_or(&[], Vec::as_slice)
    }
}

/// One thing wrong with a book's numbered items or references
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberProblem {
    /// A labelled item not fit to number
    Item {
        /// The page
        page: String,
        /// What is wrong
        error: ItemError,
    },
    /// A label two items carry
    Twice(Twice),
    /// A reference to a label no item carries
    Unknown {
        /// The page
        page: String,
        /// The reference's line, from 1
        line: usize,
        /// The label as written
        label: String,
    },
}

impl fmt::Display for NumberProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Item { page, error } => write!(f, "{page}: {error}"),
            Self::Twice(twice) => write!(f, "{twice}"),
            Self::Unknown { page, line, label } => {
                write!(f, "{page}:{line}: {}", Unknown { label })
            }
        }
    }
}

/// The message of a reference to a label no item carries
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unknown<'a> {
    /// The label as written
    pub label: &'a str,
}

impl fmt::Display for Unknown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "no figure, table or recording of the book is labelled `{}`",
            self.label
        )
    }
}

/// The problems of a book's numbered items and references; `pages` holds each page of the nav once, in click
/// order, with its chapter ([`chapters`]) and its text
pub fn check(pages: &[(usize, &str, &str)]) -> Vec<NumberProblem> {
    let mut problems = Vec::new();
    let mut found = Vec::with_capacity(pages.len());
    for &(chapter, page, text) in pages {
        let (items, errors) = items(text);
        problems.extend(errors.into_iter().map(|error| NumberProblem::Item {
            page: page.to_owned(),
            error,
        }));
        found.push((chapter, page, items));
    }
    let (numbering, twice) = Numbering::build(
        found
            .iter()
            .map(|(chapter, page, items)| (*chapter, *page, items.as_slice())),
    );
    problems.extend(twice.into_iter().map(NumberProblem::Twice));
    for &(_, page, text) in pages {
        for reference in references(text) {
            if numbering.get(&reference.label).is_none() {
                problems.push(NumberProblem::Unknown {
                    page: page.to_owned(),
                    line: reference.line,
                    label: reference.label,
                });
            }
        }
    }
    problems
}

/// Whether a page's text labels an item or refers to one, so it needs the numbers extension
pub fn uses_numbers(text: &str) -> bool {
    let (items, errors) = items(text);
    !items.is_empty() || !errors.is_empty() || !references(text).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(text: &str) -> Label {
        Label::parse(text).unwrap().unwrap()
    }

    const PAGE: &str = "# Sizes\n\n<figure class=\"vz-figure\" id=\"fig:sizes\" markdown=\"0\">\n--8<-- \"docs/s.svg\"\n<figcaption>Sizes.</figcaption>\n</figure>\n\n```html\n<figure id=\"fig:in-fence\">\n<figcaption>x</figcaption></figure>\n```\n\n/// cast | watch\n    recording: docs/w.cast\n    transcript: docs/w.txt\n    label: cast:watch\n///\n\n<figure id=\"tbl:bytes\" markdown=\"1\"><figcaption markdown=\"span\">Bytes</figcaption>\n\n| a |\n|---|\n</figure>\n<figure id=\"plain\"></figure>\n";

    #[test]
    fn a_label_is_a_known_kind_and_a_lowercase_name() {
        assert_eq!(label("fig:wire-sizes").kind(), Kind::Figure);
        assert_eq!(label("tbl:a1").kind(), Kind::Table);
        assert_eq!(label("cast:w").kind(), Kind::Recording);
        assert_eq!(Label::parse("wire-sizes"), Ok(None));
        assert_eq!(Label::parse("eq:x"), Ok(None));
        for bad in ["fig:", "fig:Wire", "fig:a_b", "fig:a b", "tbl:a:b"] {
            assert_eq!(
                Label::parse(bad),
                Err(BadLabel {
                    label: bad.to_owned()
                }),
                "{bad}"
            );
        }
        assert!(Label::parse(&format!("fig:{}", "a".repeat(NAME_BYTES_MAX))).is_ok());
        assert!(Label::parse(&format!("fig:{}", "a".repeat(NAME_BYTES_MAX + 1))).is_err());
        assert_eq!(
            BadLabel {
                label: "fig:A".to_owned()
            }
            .to_string(),
            "`fig:A` is no label: `fig:NAME`, NAME lowercase letters, digits and `-`, at most 64 bytes"
        );
    }

    #[test]
    fn a_board_block_label_is_a_figure_in_page_order() {
        let page = "/// board | b153\n    label: fig:power\n///\n\n<figure id=\"fig:after\"><figcaption>x</figcaption></figure>\n\n```text\n/// board | b153\n    label: fig:in-fence\n///\n```\n/// board | b153\n///\n";
        let (found, errors) = items(page);
        assert_eq!(errors, []);
        assert_eq!(
            found,
            [
                Item {
                    label: label("fig:power"),
                    line: 1
                },
                Item {
                    label: label("fig:after"),
                    line: 5
                },
            ]
        );
    }

    #[test]
    fn items_are_labelled_figures_and_recordings_outside_fences() {
        let (found, errors) = items(PAGE);
        assert_eq!(errors, []);
        assert_eq!(
            found,
            [
                Item {
                    label: label("fig:sizes"),
                    line: 3
                },
                Item {
                    label: label("cast:watch"),
                    line: 13
                },
                Item {
                    label: label("tbl:bytes"),
                    line: 19
                },
            ]
        );
        assert_eq!(figures(PAGE).0.len(), 2);
    }

    #[test]
    fn a_labelled_figure_needs_a_caption_and_a_good_label() {
        let text = "<figure id=\"fig:a\">\nx\n</figure>\n<figcaption>stray</figcaption>\n<figure id=\"fig:B\">\n<figcaption>b</figcaption>\n</figure>\n<figure id=\"fig:c\"></figure><figcaption>c</figcaption>\n";
        let (found, errors) = items(text);
        assert_eq!(found, []);
        let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages,
            [
                "line 1: figure `fig:a` has no `<figcaption>` to show its number",
                "line 5: `fig:B` is no label: `fig:NAME`, NAME lowercase letters, digits and `-`, at most 64 bytes",
                "line 8: figure `fig:c` has no `<figcaption>` to show its number",
            ]
        );
    }

    #[test]
    fn a_caption_is_found_after_the_figure_tag() {
        let lines = [
            "<figure id=\"fig:a\"><figcaption>a</figcaption></figure>",
            "<figure id=\"fig:b\">",
            "--8<-- \"x.svg\"",
            "<figcaption markdown=\"span\">b</figcaption>",
        ];
        assert_eq!(caption_at(&lines, 1), Some((1, 31)));
        assert_eq!(caption_at(&lines, 2), Some((4, 28)));
        assert_eq!(caption_at(&lines, 3), Some((4, 28)));
        assert_eq!(caption_at(&lines, 5), None);
        assert_eq!(caption_at(&lines, 0), None);
    }

    #[test]
    fn references_outside_fences_and_code_spans() {
        let text = "See [[fig:a]] and [[tbl:b]], not `[[fig:c]]` nor ``a ` [[fig:d]]``.\n[[term]] [[fig:]] [[fig:x|y]] [[cast:Bad]]\n```\n[[fig:e]]\n```\n";
        let found: Vec<(usize, String)> = references(text)
            .into_iter()
            .map(|r| (r.line, r.label))
            .collect();
        assert_eq!(
            found,
            [
                (1, "fig:a".to_owned()),
                (1, "tbl:b".to_owned()),
                (2, "cast:Bad".to_owned()),
            ]
        );
        assert_eq!(references("`[[fig:a]]")[0].label, "fig:a");
    }

    #[test]
    fn chapters_are_top_level_sections_in_nav_order() {
        let nav: toml::Value = toml::from_str(
            "nav = [{ \"Intro\" = [\"index.md\", \"a.md\"] }, { \"Basic\" = [\"b.md\", { \"Sub\" = [\"c.md\", \"a.md\"] }] }]",
        )
        .unwrap();
        let nav = Nav::from_toml(nav["nav"].as_array().unwrap()).unwrap();
        assert_eq!(
            chapters(&nav),
            [(1, "index.md"), (1, "a.md"), (2, "b.md"), (2, "c.md")]
        );
    }

    #[test]
    fn book_pages_come_from_the_project_table() {
        let pages =
            BookPages::parse("[project]\ndocs_dir = \"pages\"\nnav = [{ \"A\" = [\"a.md\"] }]\n")
                .unwrap();
        assert_eq!(pages.docs_dir, "pages");
        assert_eq!(pages.nav.pages.len(), 1);
        assert_eq!(
            BookPages::parse("[project]\n").unwrap(),
            BookPages {
                docs_dir: "docs".to_owned(),
                nav: Nav::default()
            }
        );
        assert_eq!(
            BookPages::parse("x = 1").unwrap_err().to_string(),
            "no [project] table"
        );
        assert!(matches!(
            BookPages::parse("[project]\nnav = [\"a.md\"]\n"),
            Err(BookPagesError::Nav(_))
        ));
    }

    #[test]
    fn numbers_count_per_chapter_and_kind_in_click_order() {
        let a = [
            Item {
                label: label("fig:a1"),
                line: 3,
            },
            Item {
                label: label("tbl:a2"),
                line: 5,
            },
        ];
        let b = [
            Item {
                label: label("fig:b1"),
                line: 1,
            },
            Item {
                label: label("fig:a1"),
                line: 9,
            },
        ];
        let c = [Item {
            label: label("fig:c1"),
            line: 2,
        }];
        let (numbering, twice) = Numbering::build([
            (1, "a.md", &a[..]),
            (1, "b.md", &b[..]),
            (2, "c.md", &c[..]),
        ]);
        let text = |l: &str| numbering.get(l).unwrap().text();
        assert_eq!(text("fig:a1"), "Figure 1.1");
        assert_eq!(text("tbl:a2"), "Table 1.1");
        assert_eq!(text("fig:b1"), "Figure 1.2");
        assert_eq!(text("fig:c1"), "Figure 2.1");
        assert_eq!(numbering.on_page("b.md"), ["fig:b1"]);
        assert_eq!(numbering.on_page("x.md"), [] as [String; 0]);
        assert_eq!(
            twice.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["b.md:9: label `fig:a1` is already on a.md:3; a label names one item in the book"]
        );
    }

    #[test]
    fn the_check_names_unfit_items_twice_labels_and_unknown_references() {
        let a = "<figure id=\"fig:a\">\n<figcaption>A</figcaption>\n</figure>\nSee [[fig:b]].\n";
        let b = "<figure id=\"fig:a\"><figcaption>again</figcaption></figure>\n<figure id=\"fig:n\"></figure>\n[[fig:a]] [[tbl:none]]\n";
        let problems: Vec<String> = check(&[(1, "a.md", a), (2, "b.md", b)])
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            problems,
            [
                "b.md: line 2: figure `fig:n` has no `<figcaption>` to show its number",
                "b.md:1: label `fig:a` is already on a.md:1; a label names one item in the book",
                "a.md:4: no figure, table or recording of the book is labelled `fig:b`",
                "b.md:3: no figure, table or recording of the book is labelled `tbl:none`",
            ]
        );
        assert!(uses_numbers(b));
        assert!(!uses_numbers("<figure id=\"x\"></figure> [[term]]"));
    }
}
