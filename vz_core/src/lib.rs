//! The book kit's formats, shared by the `vz` command, the Python extensions and the book lints of `spl`.
//!
//! - [`glossary`]: `docs/glossary.toml`, the terms prose links to.
//! - [`abbreviations`]: `docs/abbreviations.toml`, the long forms shown on hover.
//! - [`ext`]: the Markdown extensions' ids in `zensical.toml`, their settings and default paths, read through
//!   [`ext::ExtConfig`] so each caller brings its own configuration tree.
//! - [`frame`]: `book_checks.toml`, the book's reading ramp and waived fences, and the check of a nav against it.
//! - [`figures`]: the SVGs a page shows, and what keeps one from following the page's scheme.
//! - [`font_metrics`]: the advance tables of the book fonts, which measure the text of a figure.
//! - [`svg_geometry`]: the boxes of a figure's elements, read from its SVG.
//! - [`casts`]: the terminal recordings a page shows, with their transcripts, and a recording's header.
//! - [`ansi`]: the terminal escapes in a tool's output: the colours and styles a page shows, and what it cannot.
//! - [`numbers`]: the figures, tables and recordings a book numbers by label, and the references to them.
//! - [`comments`]: `extra.vz_comments`, where a reader's comment on a selection goes, and the comments extension's id.
//! - [`code_index`]: the code index's JSON types and their layout version [`code_index::FORMAT`].
//! - [`sources`]: the sources file, the other repositories a book copies pages from, which `vz refs` indexes.
//! - [`review`]: the review file, how much of each page has been proofread, which the review extension shows.
//! - [`board`]: board diagrams: the board snapshot, the diagram file, the `/// board` page block, and what a view
//!   draws.
//! - [`stamp`]: the footer build stamp's markers and default paths.
//!
//! Types and parsers only: the caller reads the files, bounded by [`FILE_BYTES_MAX`]. No I/O, threads or async
//! runtime.

pub mod abbreviations;
pub mod ansi;
mod blocks;
pub mod board;
pub mod casts;
pub mod code_index;
pub mod comments;
pub mod ext;
pub mod figures;
pub mod font_metrics;
pub mod frame;
pub mod glossary;
pub mod numbers;
pub mod review;
pub mod sources;
pub mod stamp;
pub mod svg_geometry;

/// Bytes of a book format's file or a page at most; a caller reads at most one byte more, and a longer text
/// is refused by the parser
// spirit-level: allow(exact-units-quantity) vz_core depends on serde and toml only; a caller passes it to take()
pub const FILE_BYTES_MAX: usize = 1 << 20;
