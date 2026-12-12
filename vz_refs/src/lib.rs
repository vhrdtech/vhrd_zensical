//! The code index a book's code links read, and everything a book's references show.
//!
//! - [`workspace`]: the cargo workspace the book documents: its library targets, their source files, git's tracked
//!   files and commit.
//! - [`code_index`]: every public item of the book's libraries and every text file git tracks, as the code link
//!   extension reads them ([`vz_core::code_index::Index`]).
//! - [`links`]: code links resolved through the index, and their cards.
//! - [`sources`]: the sources file, the repositories a book copies pages from, and their workspaces indexed.
//! - [`glossary`]: glossary terms' links and cards, and the glossary page's entries.
//! - [`abbreviations`]: the abbreviations file as `abbr` definitions on every page.
//! - [`casts`]: a page's terminal recording blocks written as figures, the transcript as a `console` fence.
//! - [`ansi`]: terminal escapes in a page's HTML written as styled spans, a transcript's colours.
//! - [`numbers`]: the book's numbered figures, tables and recordings: numbers in their captions, references
//!   resolved.
//! - [`review`]: a page's proofreading badge and its sections' review marks, from the review file.
//! - [`comments`]: each block's source file and line, and the settings a page's comment and suggestion buttons read.
//! - [`cards`]: what every card shares: its id, frame and parts, and the [`cards::Render`] the caller brings.
//! - [`page`]: where on its page a failing reference is written.
//! - [`url`]: a page's address, and the kit's links written relative to it.
//! - [`assets`]: the cards' stylesheet and script, the code colours and the review marks' files, which a book registers as `extra_css` and
//!   `extra_javascript`.
//! - [`read`]: a book's files read whole, bounded.
//!
//! The Python package's Markdown extensions call these through `vhrd_zensical._vz`; they keep only what
//! Python-Markdown and Pygments need of them.

pub mod abbreviations;
pub mod ansi;
pub mod assets;
pub mod cards;
pub mod casts;
pub mod code_index;
pub mod comments;
pub mod glossary;
pub mod links;
pub mod md_blocks;
pub mod numbers;
pub mod page;
pub mod read;
pub mod review;
pub mod sources;
pub mod url;
pub mod workspace;
