//! `vz check`'s part for board diagrams (BOARD-4): the `/// board` blocks of the nav's pages drawn as the build
//! draws them ([`vz_diagram::page`]), for the layout rules; a block that cannot be drawn is a problem. A block in a
//! file a page includes is not seen, as a recording's is not.

use crate::book::Book;
use std::collections::{BTreeMap, BTreeSet};
use vz_core::ext::{BOARDS_EXTENSION, BoardsSettings};
use vz_core::frame::{Drawn, Files, Inlined, Nav};
use vz_diagram::page::{self, Boards};

/// The board blocks of a book's pages, drawn
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// Each drawing, in page order, for the layout rules
    pub(crate) drawn: Vec<Inlined>,
    /// The diagram files and snapshots the blocks named, from the project root
    pub(crate) files: BTreeSet<String>,
    /// The blocks that cannot be drawn, and the pages with a block while the extension is off, one line each
    pub(crate) problems: Vec<String>,
}

/// Draws the board blocks of every page of `nav`; `settings` are the extension's, `None` when the book leaves it off.
/// A page that does not read is the frame's problem.
pub(crate) fn find(
    book: &Book,
    nav: &Nav,
    settings: Option<&BoardsSettings>,
    files: &mut impl Files,
) -> Found {
    let mut found = Found::default();
    let fonts = book.fonts();
    let mut read = |path: &str| vz_refs::read::optional(&book.root.join(path));
    let folder = settings.map_or(vz_core::ext::DEFAULT_BOARDS, |s| s.folder.as_str());
    let mut boards = Boards::new(folder, &fonts, &mut read);
    let mut seen = BTreeSet::new();
    for entry in &nav.pages {
        if !seen.insert(entry.page.as_str()) {
            continue;
        }
        let Ok(Some(page)) = files.page(&entry.page) else {
            continue;
        };
        if settings.is_none() {
            if vz_core::board::block::find(&page.text).map_or(true, |blocks| !blocks.is_empty()) {
                found.problems.push(format!(
                    "{}: shows a board diagram, but \"{BOARDS_EXTENSION}\" is not in markdown_extensions",
                    entry.page
                ));
            }
            continue;
        }
        match boards.draw(&entry.page, &page.text) {
            Ok(blocks) => {
                let mut names = BTreeMap::new();
                for (block, figure) in blocks {
                    let name = counted(&mut names, page::name(&block));
                    match figure {
                        Ok(figure) => found.drawn.push(Inlined {
                            figure: entry.page.clone(),
                            page: entry.page.clone(),
                            drawn: Some(Drawn {
                                line: block.line,
                                name,
                                faults: page::own_faults(&figure),
                            }),
                            text: figure.svg,
                        }),
                        Err(problem) => found.problems.push(problem.to_string()),
                    }
                }
            }
            Err(problem) => found.problems.push(problem.to_string()),
        }
    }
    found.files = boards.files().iter().cloned().collect();
    found
}

/// `name`, with its count on the page from the second block that draws the same: `board b153 (2)`
fn counted(names: &mut BTreeMap<String, usize>, name: String) -> String {
    let count = names.entry(name.clone()).or_insert(0);
    *count += 1;
    if *count == 1 {
        name
    } else {
        format!("{name} ({count})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_shown_twice_on_a_page_gets_its_count() {
        let mut names = BTreeMap::new();
        let mut name = |n: &str| counted(&mut names, n.to_owned());
        assert_eq!(name("board b"), "board b");
        assert_eq!(name("board b, view v"), "board b, view v");
        assert_eq!(name("board b"), "board b (2)");
        assert_eq!(name("board b"), "board b (3)");
    }
}
