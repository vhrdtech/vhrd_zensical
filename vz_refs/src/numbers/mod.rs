//! A book's numbered figures, tables and recordings ([`vz_core::numbers`]): their numbers written into their
//! captions, and references resolved to a number and a link.
//!
//! [`BookNumbers::read`] reads the book's nav from `zensical.toml` and every page it lists, and numbers their
//! labelled items. A page renders on its own, so each page reads the whole book's numbers; [`BookNumbers::fresh`]
//! says whether a page or the configuration changed since, for a server that rebuilds pages as they change.
//!
//! [`BookNumbers::expand`] puts each numbered item's number at the start of its `<figcaption>` on the rendered
//! page, whose recording blocks are already figures and whose includes are already inlined. A label must be
//! written on a page of the nav itself, not come from an included file.

use crate::read::FileError;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use vz_core::numbers::{
    self, BookPages, BookPagesError, ItemError, Numbering, Twice, Unknown, caption_at,
};

/// The class of the number at the start of a caption
pub const NUMBER_CLASS: &str = "vz-number";

/// The class of a reference's link
pub const REFERENCE_CLASS: &str = "vz-number-ref";

/// Why a book's numbers cannot be read
#[derive(Debug)]
pub enum LoadError {
    /// `zensical.toml` does not read or give the book's pages
    Config(FileError<BookPagesError>),
    /// A page of the nav is there but does not read
    Page {
        /// The page, under the docs folder
        page: String,
        /// Why
        error: std::io::Error,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(e) => write!(f, "{e}"),
            Self::Page { page, error } => write!(f, "{page}: {error}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(e) => Some(e),
            Self::Page { error, .. } => Some(error),
        }
    }
}

/// Why a page's numbers or a reference fail the build
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberError {
    /// A labelled item of the page that is not fit to number
    Item(ItemError),
    /// A label of the page another item carries first
    Twice(Twice),
    /// A labelled item on a page the nav does not list, so it has no chapter
    NotInNav {
        /// The label
        label: String,
    },
    /// A labelled item that is not written on the page itself: it comes from an included file
    NotWritten {
        /// The label
        label: String,
    },
    /// A reference to a label no item carries
    Unknown {
        /// The label as written
        label: String,
    },
}

impl fmt::Display for NumberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Item(e) => write!(f, "{e}"),
            Self::Twice(t) => write!(f, "{t}"),
            Self::NotInNav { label } => write!(
                f,
                "`{label}` is on a page the nav does not list, so it has no chapter to number it in"
            ),
            Self::NotWritten { label } => write!(
                f,
                "`{label}` comes from an included file; write the labelled `<figure>` on the page itself"
            ),
            Self::Unknown { label } => write!(f, "{}", Unknown { label }),
        }
    }
}

impl std::error::Error for NumberError {}

/// What a reference shows and where it links
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberRef {
    /// The item's name and number: `Figure 2.14`
    pub text: String,
    /// The item, linked from the referring page's Markdown: `#fig:x` on its own page, else the item's page's source
    /// relative to the referring page's source folder, which Zensical rewrites for the page
    pub href: String,
}

/// A book's numbered items, and what they were read from
#[derive(Debug)]
pub struct BookNumbers {
    numbering: Numbering,
    /// The nav's pages
    pages: BTreeSet<String>,
    /// The first item not fit to number of each page that has one
    item_errors: BTreeMap<String, ItemError>,
    /// The labels carried twice, by the page of the later item
    twice: BTreeMap<String, Twice>,
    /// The files read and their modification times when read
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
}

/// A file's modification time, `None` when it is not there
fn stamp(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl BookNumbers {
    /// Reads the book whose `zensical.toml` is `config` under the project root `root`, and each page of its nav
    ///
    /// # Errors
    ///
    /// `zensical.toml` does not read or give the book's pages, or a page of the nav is there but does not read. A
    /// page that is not there has no items: Zensical names it.
    pub fn read(root: &Path, config: &str) -> Result<Self, LoadError> {
        let config_path = root.join(config);
        let mut stamps = vec![(config_path.clone(), stamp(&config_path))];
        let book = crate::read::format(&config_path, config, BookPages::parse)
            .map_err(LoadError::Config)?;
        let docs = root.join(&book.docs_dir);
        let mut found = Vec::new();
        let mut item_errors = BTreeMap::new();
        for (chapter, page) in numbers::chapters(&book.nav) {
            let path = docs.join(page);
            stamps.push((path.clone(), stamp(&path)));
            let text = match crate::read::text(&path, vz_core::FILE_BYTES_MAX as u64) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => {
                    return Err(LoadError::Page {
                        page: page.to_owned(),
                        error,
                    });
                }
            };
            let (items, errors) = numbers::items(&text);
            if let Some(first) = errors.into_iter().next() {
                item_errors.insert(page.to_owned(), first);
            }
            found.push((chapter, page.to_owned(), items));
        }
        let (numbering, twice) = Numbering::build(
            found
                .iter()
                .map(|(chapter, page, items)| (*chapter, page.as_str(), items.as_slice())),
        );
        let mut by_page = BTreeMap::new();
        for t in twice {
            by_page.entry(t.page.clone()).or_insert(t);
        }
        Ok(Self {
            numbering,
            pages: found.into_iter().map(|(_, page, _)| page).collect(),
            item_errors,
            twice: by_page,
            stamps,
        })
    }

    /// Whether `zensical.toml` and every page read are as they were read
    pub fn fresh(&self) -> bool {
        self.stamps.iter().all(|(path, when)| stamp(path) == *when)
    }

    /// The rendered lines of `page`, its path under the docs folder, with each numbered item's number at the start
    /// of its caption
    ///
    /// # Errors
    ///
    /// A labelled item of the page is not fit to number, carries a label an item before it carries, is on a page
    /// the nav does not list, or comes from an included file.
    pub fn expand(&self, lines: Vec<String>, page: &str) -> Result<Vec<String>, NumberError> {
        if let Some(e) = self.item_errors.get(page) {
            return Err(NumberError::Item(e.clone()));
        }
        if let Some(t) = self.twice.get(page) {
            return Err(NumberError::Twice(t.clone()));
        }
        let text = lines.join("\n");
        let (items, errors) = numbers::figures(&text);
        if let Some(e) = errors.into_iter().next() {
            return Err(NumberError::Item(e));
        }
        let mut inserts = Vec::with_capacity(items.len());
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        for item in &items {
            let label = item.label.as_str();
            let numbered = self
                .numbering
                .get(label)
                .filter(|n| n.page == page)
                .ok_or_else(|| {
                    if self.pages.contains(page) {
                        NumberError::NotWritten {
                            label: label.to_owned(),
                        }
                    } else {
                        NumberError::NotInNav {
                            label: label.to_owned(),
                        }
                    }
                })?;
            let (line, at) = caption_at(&refs, item.line).ok_or_else(|| {
                NumberError::Item(ItemError {
                    line: item.line,
                    fault: numbers::ItemFault::NoCaption(item.label.clone()),
                })
            })?;
            inserts.push((line, at, numbered.text()));
        }
        let mut lines = lines;
        for (line, at, number) in inserts.into_iter().rev() {
            let text = &mut lines[line - 1];
            let empty = text[at..].trim_start().starts_with("</figcaption>");
            let sep = if empty { "" } else { ":" };
            text.insert_str(
                at,
                &format!("<span class=\"{NUMBER_CLASS}\">{number}{sep}</span> "),
            );
        }
        Ok(lines)
    }

    /// What the reference to `label` on `page` (its path under the docs folder; `None`: unknown) shows and where
    /// it links
    ///
    /// # Errors
    ///
    /// No item of the book carries the label.
    pub fn find(&self, label: &str, page: Option<&str>) -> Result<NumberRef, NumberError> {
        let numbered = self
            .numbering
            .get(label)
            .ok_or_else(|| NumberError::Unknown {
                label: label.to_owned(),
            })?;
        let href = if page == Some(numbered.page.as_str()) {
            format!("#{label}")
        } else {
            crate::url::relative(
                crate::url::source_dir(page.unwrap_or_default()),
                &format!("{}#{label}", numbered.page),
            )
        };
        Ok(NumberRef {
            text: numbered.text(),
            href,
        })
    }
}

#[cfg(test)]
mod tests;
