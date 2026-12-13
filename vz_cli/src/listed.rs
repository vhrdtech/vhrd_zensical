//! `vz check`'s part for the kit's files (PKG-5): a feature the book turns on whose stylesheet or script
//! `extra_css` or `extra_javascript` does not list. The pages then carry the feature's marks and settings, and
//! no page loads the script, with nothing to say so.

use crate::book::Book;
use vz_core::casts;
use vz_core::comments;
use vz_core::ext::{BOARDS_EXTENSION, REVIEW_EXTENSION};
use vz_refs::assets::{
    Asset, CASTS_CSS, CASTS_SCRIPT, COMMENTS_CSS, COMMENTS_SCRIPT, FIGURES_CSS, REVIEW_CSS,
    REVIEW_SCRIPT, SEARCH_CLEAR_CSS, SEARCH_CLEAR_SCRIPT,
};

/// The theme feature that marks a search result's words, which the search clear button removes
const SEARCH_HIGHLIGHT: &str = "search.highlight";

/// A feature with the files it needs
struct Feature {
    /// What the book sets or uses, for the message
    trigger: String,
    /// Whether the book does
    on: bool,
    css: Asset,
    /// `None`: the stylesheet is all it needs
    script: Option<Asset>,
}

/// What the book turns on without listing its files, one line each
pub(crate) fn problems(book: &Book) -> Vec<String> {
    let features = [
        Feature {
            trigger: format!("extra.{}", comments::KEY),
            on: book.comments.is_some() || book.has_extension(comments::EXTENSION),
            css: COMMENTS_CSS,
            script: Some(COMMENTS_SCRIPT),
        },
        Feature {
            trigger: format!("\"{}\"", casts::EXTENSION),
            on: book.has_extension(casts::EXTENSION),
            css: CASTS_CSS,
            script: Some(CASTS_SCRIPT),
        },
        Feature {
            trigger: format!("\"{BOARDS_EXTENSION}\""),
            on: book.has_extension(BOARDS_EXTENSION),
            css: FIGURES_CSS,
            script: None,
        },
        Feature {
            trigger: format!("\"{REVIEW_EXTENSION}\""),
            on: book.has_extension(REVIEW_EXTENSION),
            css: REVIEW_CSS,
            script: Some(REVIEW_SCRIPT),
        },
        Feature {
            trigger: format!("theme feature {SEARCH_HIGHLIGHT}"),
            on: book.features.iter().any(|f| f == SEARCH_HIGHLIGHT),
            css: SEARCH_CLEAR_CSS,
            script: Some(SEARCH_CLEAR_SCRIPT),
        },
    ];
    let mut out = Vec::new();
    for f in features.iter().filter(|f| f.on) {
        for (asset, key, listed) in [
            (Some(f.css), "extra_css", &book.extra_css),
            (f.script, "extra_javascript", &book.extra_javascript),
        ] {
            let Some(asset) = asset else {
                continue;
            };
            if !listed
                .iter()
                .any(|l| l.trim_start_matches("./") == asset.path)
            {
                out.push(format!(
                    "{} is on, but {key} does not list \"{}\" ({}); add it, `vz prep` writes the file",
                    f.trigger, asset.path, asset.what
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems_of(toml: &str) -> Vec<String> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("vz_cli_listed_test_{}_{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("zensical.toml"), toml).unwrap();
        let book = Book::read(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        problems(&book)
    }

    /// A book with `on` set and the files listed, or not
    fn book(on: &str, css: &str, js: &str) -> String {
        format!("[project]\nextra_css = [{css}]\nextra_javascript = [{js}]\n{on}")
    }

    const COMMENTS_ON: &str = "[project.extra]\nvz_comments = { github = \"o/r\" }\n";
    const CASTS_ON: &str = "[project.markdown_extensions]\n\"vhrd_zensical.casts\" = {}\n";
    const REVIEW_ON: &str = "[project.markdown_extensions]\n\"vhrd_zensical.review\" = {}\n";
    const SEARCH_ON: &str = "[project.theme]\nfeatures = [\"search.highlight\"]\n";

    /// Each feature: its setting, its two files; with both listed no problem, with one gone one problem naming it
    const CASES: [(&str, &str, &str); 4] = [
        (
            COMMENTS_ON,
            "stylesheets/vz-comments.css",
            "javascripts/vz-comments.js",
        ),
        (
            CASTS_ON,
            "stylesheets/vz-casts.css",
            "javascripts/vz-casts.js",
        ),
        (
            REVIEW_ON,
            "stylesheets/vz-review.css",
            "javascripts/vz-review.js",
        ),
        (
            SEARCH_ON,
            "stylesheets/vz-search-clear.css",
            "javascripts/vz-search-clear.js",
        ),
    ];

    #[test]
    fn every_feature_with_its_files_listed_has_no_problem() {
        for (on, css, js) in CASES {
            let p = problems_of(&book(on, &format!("\"{css}\""), &format!("\"{js}\"")));
            assert_eq!(p, Vec::<String>::new(), "{css}");
        }
    }

    #[test]
    fn a_feature_without_its_stylesheet_fails() {
        for (on, css, js) in CASES {
            let p = problems_of(&book(on, "", &format!("\"{js}\"")));
            assert_eq!(p.len(), 1, "{css}: {p:?}");
            assert!(p[0].contains("extra_css") && p[0].contains(css), "{p:?}");
        }
    }

    #[test]
    fn a_feature_without_its_script_fails() {
        for (on, css, js) in CASES {
            let p = problems_of(&book(on, &format!("\"{css}\""), ""));
            assert_eq!(p.len(), 1, "{js}: {p:?}");
            assert!(
                p[0].contains("extra_javascript") && p[0].contains(js),
                "{p:?}"
            );
        }
    }

    #[test]
    fn boards_need_the_figures_stylesheet_and_no_script() {
        let on = "[project.markdown_extensions]\n\"vhrd_zensical.boards\" = {}\n";
        let listed = book(on, "\"stylesheets/vz-figures.css\"", "");
        assert_eq!(problems_of(&listed), Vec::<String>::new());
        let p = problems_of(&book(on, "", ""));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("stylesheets/vz-figures.css"), "{p:?}");
    }

    #[test]
    fn comments_without_either_file_names_both() {
        let p = problems_of(&book(COMMENTS_ON, "", ""));
        assert_eq!(p.len(), 2, "{p:?}");
    }

    #[test]
    fn a_book_without_features_needs_no_files() {
        assert_eq!(problems_of(&book("", "", "")), Vec::<String>::new());
    }

    #[test]
    fn a_leading_dot_slash_still_lists_the_file() {
        let p = problems_of(&book(
            COMMENTS_ON,
            "\"./stylesheets/vz-comments.css\"",
            "\"./javascripts/vz-comments.js\"",
        ));
        assert_eq!(p, Vec::<String>::new());
    }
}
