//! `vz check`'s part for comments and suggestions on a selection (COMMENT-1): an `extra.vz_comments` that cannot
//! work, and an editor address that would point at the wrong branch.

use crate::book::Book;
use vz_core::comments::{Comments, EXTENSION, KEY};

/// What keeps the book's comments or suggestions from working, one line each; none when the book turns neither on
pub(crate) fn problems(book: &Book) -> Vec<String> {
    let on = book.has_extension(EXTENSION);
    let mut out = Vec::new();
    if let Some(value) = &book.comments {
        let parsed = serde_json::to_value(value)
            .map_err(|e| format!("extra.{KEY}: {e}"))
            .and_then(|v| Comments::from_json(v).map_err(|e| e.to_string()));
        if let Err(e) = parsed {
            out.push(e);
        }
        if !on {
            out.push(format!(
                "extra.{KEY} needs the \"{EXTENSION}\" extension in markdown_extensions: it marks the blocks and carries the setting to the page"
            ));
        }
        if book.site_url.is_none() {
            out.push(format!(
                "extra.{KEY} needs site_url: the review is kept under the book's address and links to its pages"
            ));
        }
    }
    let on_github = book
        .repo_url
        .as_deref()
        .is_some_and(|r| r.starts_with("https://github.com/"));
    if on && on_github && book.edit_uri.is_none() {
        out.push(format!(
            "\"{EXTENSION}\" with a GitHub repo_url needs edit_uri: Zensical's default names the branch master; set it, e.g. edit_uri = \"edit/main/docs/\""
        ));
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
            std::env::temp_dir().join(format!("vz_cli_comments_test_{}_{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("zensical.toml"), toml).unwrap();
        let book = Book::read(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        problems(&book)
    }

    const ON: &str = "[project.markdown_extensions]\n\"vhrd_zensical.comments\" = {}\n";

    #[test]
    fn a_whole_setting_has_no_problem() {
        let p = problems_of(&format!(
            "[project]\nsite_url = \"https://x.org/\"\nrepo_url = \"https://github.com/o/r\"\nedit_uri = \"edit/main/docs/\"\n[project.extra]\nvz_comments = {{ github = \"o/r\", labels = [\"docs\"] }}\n{ON}"
        ));
        assert_eq!(p, Vec::<String>::new());
    }

    #[test]
    fn no_setting_no_extension_no_problem() {
        assert_eq!(
            problems_of("[project]\nrepo_url = \"https://github.com/o/r\"\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_malformed_setting_fails() {
        let p = problems_of(&format!(
            "[project]\nsite_url = \"https://x.org/\"\n[project.extra]\nvz_comments = {{ github = \"o\" }}\n{ON}"
        ));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("not OWNER/REPO"), "{p:?}");
    }

    #[test]
    fn the_setting_needs_the_extension_and_site_url() {
        let p = problems_of(
            "[project]\n[project.extra]\nvz_comments = { discourse = { url = \"https://f.x\" } }\n",
        );
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(
            p[0].contains("\"vhrd_zensical.comments\" extension"),
            "{p:?}"
        );
        assert!(p[1].contains("needs site_url"), "{p:?}");
    }

    #[test]
    fn a_github_book_needs_its_own_edit_uri() {
        let p = problems_of(&format!(
            "[project]\nrepo_url = \"https://github.com/o/r\"\n{ON}"
        ));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("needs edit_uri"), "{p:?}");
    }
}
