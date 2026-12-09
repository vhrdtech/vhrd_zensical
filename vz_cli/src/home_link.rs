//! The book name as a link to the home page, in the header and in the open menu (THEME-1).
//!
//! Zensical has no setting for it: the header's book name is plain text, and in the open menu it is text inside the
//! drawer's label, so a click closes the menu. A book that sets `extra.vz_home_link = true` gets two theme
//! overrides from `vz prep`: `partials/header.html` and `partials/nav.html`, the templates of the Zensical release
//! the kit is tested against with the book name wrapped in a link, the same address the logo uses.
//!
//! The copies in `templates/` are the pinned release's own templates; a test in `vz_py/tests` compares them with
//! the installed `zensical_ui`, so a Zensical bump that changes either fails until the copy and the patch follow.

use crate::book::Book;
use crate::written::{Written, write_checked};
use std::error::Error;
use std::fmt;

/// The class of the book name's link
const CLASS: &str = "vz-home-link";

/// The address the logo links to, as the theme writes it
const HOME: &str = "{{ config.extra.homepage | d(nav.homepage.url, true) | url }}";

/// One override: where it goes under the theme's `custom_dir`, the pinned template, and the text the link replaces
struct Override {
    path: &'static str,
    original: &'static str,
    /// The first place the book name is plain text; the link wraps `{{ config.site_name }}` there
    anchor: &'static str,
}

const OVERRIDES: [Override; 2] = [
    Override {
        path: "partials/header.html",
        original: include_str!("../templates/header.html"),
        anchor: "<span class=\"md-ellipsis\">\n            {{ config.site_name }}\n          </span>",
    },
    Override {
        path: "partials/nav.html",
        original: include_str!("../templates/nav.html"),
        anchor: "    {{ config.site_name }}\n  </label>",
    },
];

const NAME: &str = "{{ config.site_name }}";

/// The book sets `extra.vz_home_link` but names no theme `custom_dir`: the overrides have nowhere to go
#[derive(Debug)]
struct NoCustomDir;

impl fmt::Display for NoCustomDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "extra.vz_home_link is on but the book sets no theme.custom_dir: the overrides have nowhere to go"
        )
    }
}

impl Error for NoCustomDir {}

/// `o`'s template with the book name linked
fn patched(o: &Override) -> String {
    let linked = o.anchor.replacen(
        NAME,
        &format!("<a href=\"{HOME}\" class=\"{CLASS}\">{NAME}</a>"),
        1,
    );
    o.original.replacen(o.anchor, &linked, 1)
}

/// Writes (or, with `check`, compares) the two overrides when the book turns the link on; nothing otherwise
///
/// # Errors
///
/// The setting is on but the book names no theme `custom_dir`, or a file cannot be written.
pub(crate) fn write(book: &Book, check: bool) -> Result<Vec<Written>, Box<dyn Error>> {
    if !book.home_link {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for o in &OVERRIDES {
        let path = book.custom(o.path).ok_or(NoCustomDir)?;
        out.push(write_checked(
            &path,
            &patched(o),
            "the book name's home link".to_owned(),
            check,
        )?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_override_links_the_name_once_and_changes_nothing_else() {
        for o in &OVERRIDES {
            let text = patched(o);
            assert_eq!(text.matches(CLASS).count(), 1, "{}", o.path);
            assert_eq!(
                text.replace(
                    &format!("<a href=\"{HOME}\" class=\"{CLASS}\">{NAME}</a>"),
                    NAME
                ),
                o.original,
                "{}",
                o.path
            );
        }
    }

    #[test]
    fn the_header_links_the_book_name_not_the_page_title() {
        let text = patched(&OVERRIDES[0]);
        let at = text.find(CLASS).unwrap();
        assert!(at < text.find("data-md-component=\"header-topic\"").unwrap());
    }
}
