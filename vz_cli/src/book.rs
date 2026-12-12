//! Reading a book's `zensical.toml`: the handful of settings the kit's commands need, beyond the Markdown
//! extensions' own settings ([`vz_core::ext`]).

use std::fmt;
use std::path::{Path, PathBuf};
use toml::Value;

/// The book's configuration file, at the project root
pub(crate) const FILE: &str = "zensical.toml";

/// The docs folder when the book names none
const DEFAULT_DOCS_DIR: &str = "docs";

/// The built site's folder when the book names none
const DEFAULT_SITE_DIR: &str = "site";

/// Why `zensical.toml` cannot be read
#[derive(Debug)]
pub(crate) enum ReadError {
    /// It could not be read
    Read(std::io::Error),
    /// It is not valid TOML
    Parse(toml::de::Error),
    /// It has no `[project]` table
    NoProject,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(_) => write!(f, "reading {FILE}"),
            Self::Parse(_) => write!(f, "parsing {FILE}"),
            Self::NoProject => write!(f, "{FILE} has no [project] table"),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(e) => Some(e),
            Self::Parse(e) => Some(e),
            Self::NoProject => None,
        }
    }
}

/// `extra.vz_social`: the site image link previews show
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Social {
    /// `image`: the JPEG for `og:image`, relative to the docs folder
    pub(crate) image: Option<String>,
    /// `twitter_image`: the PNG for `twitter:image`, relative to the docs folder; the JPEG when absent
    pub(crate) twitter_image: Option<String>,
    /// `alt`: the image's description
    pub(crate) alt: Option<String>,
}

/// A Zensical book, as far as `vz`'s commands need it
#[derive(Debug)]
pub(crate) struct Book {
    /// The project root, where `zensical.toml` is read from and every relative path starts
    pub(crate) root: PathBuf,
    /// `docs_dir`, relative to the root
    pub(crate) docs_dir: String,
    /// `site_dir`, relative to the root: left out of the code index's text files
    pub(crate) site_dir: String,
    /// `theme.custom_dir`, relative to the root; a book has no place for the stamp partial without one
    pub(crate) custom_dir: Option<String>,
    /// `repo_url`: the repository code links and the stamp read commits against
    pub(crate) repo_url: Option<String>,
    /// `extra.vz_home_link`: the book name links to the home page (`vz prep` writes the theme overrides)
    pub(crate) home_link: bool,
    /// `site_url`: the address the built site is served at
    pub(crate) site_url: Option<String>,
    /// `extra.vz_social`: the book wants link previews (`vz prep` writes the theme override)
    pub(crate) social: Option<Social>,
    /// `edit_uri`: the docs folder in the forge's editor, as the book writes it
    pub(crate) edit_uri: Option<String>,
    /// `extra.vz_comments`: where readers' comments go, as written ([`vz_core::comments`] reads it)
    pub(crate) comments: Option<Value>,
    /// `extra_css`: the stylesheets the book registers, as written
    pub(crate) extra_css: Vec<String>,
    /// `extra_javascript`: the scripts the book registers, as written
    pub(crate) extra_javascript: Vec<String>,
    /// `theme.font.text`: the font of the page's text; `None` is Zensical's own
    pub(crate) text_font: Option<String>,
    /// `theme.features`: the theme features the book turns on
    pub(crate) features: Vec<String>,
    /// `nav`: the pages in click order, as written; empty when the book names none
    pub(crate) nav: Vec<Value>,
    /// `markdown_extensions`, read through [`vz_core::ext`]
    markdown_extensions: toml::Table,
}

impl Book {
    /// Reads `zensical.toml` at `root`
    ///
    /// # Errors
    ///
    /// It cannot be read, does not parse, or has no `[project]` table.
    pub(crate) fn read(root: &Path) -> Result<Self, ReadError> {
        let text = std::fs::read_to_string(root.join(FILE)).map_err(ReadError::Read)?;
        let doc: toml::Table = text.parse().map_err(ReadError::Parse)?;
        let project = doc
            .get("project")
            .and_then(Value::as_table)
            .ok_or(ReadError::NoProject)?;
        let string = |key: &str| project.get(key).and_then(Value::as_str).map(str::to_owned);
        let custom_dir = project
            .get("theme")
            .and_then(Value::as_table)
            .and_then(|t| t.get("custom_dir"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let markdown_extensions = project
            .get("markdown_extensions")
            .and_then(Value::as_table)
            .cloned()
            .unwrap_or_default();
        let home_link = project
            .get("extra")
            .and_then(Value::as_table)
            .and_then(|t| t.get("vz_home_link"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let comments = project
            .get("extra")
            .and_then(Value::as_table)
            .and_then(|t| t.get(vz_core::comments::KEY))
            .cloned();
        let strings = |table: &toml::Table, key: &str| -> Vec<String> {
            table
                .get(key)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        let features = project
            .get("theme")
            .and_then(Value::as_table)
            .map(|t| strings(t, "features"))
            .unwrap_or_default();
        let text_font = project
            .get("theme")
            .and_then(Value::as_table)
            .and_then(|t| t.get("font"))
            .and_then(Value::as_table)
            .and_then(|t| t.get("text"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let social = project
            .get("extra")
            .and_then(Value::as_table)
            .and_then(|t| t.get("vz_social"))
            .and_then(Value::as_table)
            .map(|t| {
                let field = |k: &str| t.get(k).and_then(Value::as_str).map(str::to_owned);
                Social {
                    image: field("image"),
                    twitter_image: field("twitter_image"),
                    alt: field("alt"),
                }
            });
        Ok(Self {
            root: root.to_owned(),
            docs_dir: string("docs_dir").unwrap_or_else(|| DEFAULT_DOCS_DIR.to_owned()),
            site_dir: string("site_dir").unwrap_or_else(|| DEFAULT_SITE_DIR.to_owned()),
            custom_dir,
            repo_url: string("repo_url"),
            home_link,
            site_url: string("site_url"),
            social,
            edit_uri: string("edit_uri"),
            comments,
            extra_css: strings(project, "extra_css"),
            extra_javascript: strings(project, "extra_javascript"),
            text_font,
            features,
            nav: project
                .get("nav")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            markdown_extensions,
        })
    }

    /// The kit's extensions the book turns on, with their settings
    ///
    /// # Errors
    ///
    /// A setting has the wrong type.
    pub(crate) fn settings(&self) -> Result<vz_core::ext::Settings, vz_core::ext::SettingsError> {
        vz_core::ext::Settings::from_toml(&self.markdown_extensions)
    }

    /// Whether the book turns on the Markdown extension `id`
    pub(crate) fn has_extension(&self, id: &str) -> bool {
        self.markdown_extensions.contains_key(id)
    }

    /// The fonts the book's figures are measured in, picked by `theme.font.text`
    pub(crate) fn fonts(&self) -> vz_core::font_metrics::BookFont {
        vz_core::font_metrics::BookFont::new(self.text_font.as_deref())
    }

    /// A path relative to the docs folder, as a path relative to the root
    pub(crate) fn docs(&self, rel: &str) -> PathBuf {
        self.root.join(&self.docs_dir).join(rel)
    }

    /// A path relative to the theme's `custom_dir`, as a path relative to the root; `None` when the book names
    /// no `custom_dir`
    pub(crate) fn custom(&self, rel: &str) -> Option<PathBuf> {
        self.custom_dir
            .as_ref()
            .map(|c| self.root.join(c).join(rel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(text: &str) -> Book {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("vz_cli_book_test_{}_{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), text).unwrap();
        let b = Book::read(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        b
    }

    #[test]
    fn defaults_when_the_book_names_none() {
        let b = book("[project]\nsite_name = \"x\"\n");
        assert_eq!(b.docs_dir, "docs");
        assert_eq!(b.site_dir, "site");
        assert_eq!(b.custom_dir, None);
        assert_eq!(b.repo_url, None);
        assert!(!b.home_link);
        assert_eq!(b.docs("a.css"), b.root.join("docs/a.css"));
    }

    #[test]
    fn every_setting_as_written() {
        let b = book(
            "[project]\nsite_name = \"x\"\ndocs_dir = \"pages\"\nsite_dir = \"out\"\nrepo_url = \"https://github.com/o/r\"\n[project.theme]\ncustom_dir = \"overrides\"\n",
        );
        assert_eq!(b.docs_dir, "pages");
        assert_eq!(b.site_dir, "out");
        assert_eq!(b.custom_dir.as_deref(), Some("overrides"));
        assert_eq!(b.repo_url.as_deref(), Some("https://github.com/o/r"));
        assert_eq!(
            b.custom("partials/vz-stamp.html").unwrap(),
            b.root.join("overrides/partials/vz-stamp.html")
        );
    }

    #[test]
    fn home_link_is_read_from_extra() {
        let b = book("[project]\n[project.extra]\nvz_home_link = true\n");
        assert!(b.home_link);
    }

    #[test]
    fn social_is_read_from_extra() {
        let b = book(
            "[project]\nsite_url = \"https://x.org/b/\"\n[project.extra]\nvz_social = { image = \"a.jpg\", alt = \"A\" }\n",
        );
        assert_eq!(b.site_url.as_deref(), Some("https://x.org/b/"));
        let s = b.social.unwrap();
        assert_eq!(s.image.as_deref(), Some("a.jpg"));
        assert_eq!(s.twitter_image, None);
        assert_eq!(s.alt.as_deref(), Some("A"));
    }

    #[test]
    fn registered_files_and_features_are_read() {
        let b = book(
            "[project]\nextra_css = [\"a.css\"]\nextra_javascript = [\"b.js\", \"c.js\"]\n[project.theme]\nfeatures = [\"search.highlight\"]\n",
        );
        assert_eq!(b.extra_css, ["a.css"]);
        assert_eq!(b.extra_javascript, ["b.js", "c.js"]);
        assert_eq!(b.features, ["search.highlight"]);
    }

    #[test]
    fn no_custom_dir_gives_no_path() {
        let b = book("[project]\nsite_name = \"x\"\n");
        assert_eq!(b.custom("partials/vz-stamp.html"), None);
    }

    #[test]
    fn extensions_reach_the_settings() {
        let b = book(
            "[project]\n[project.markdown_extensions]\n\"vhrd_zensical.glossary\" = { page = \"/terms/\" }\n",
        );
        let s = b.settings().unwrap();
        assert_eq!(s.glossary.unwrap().page, "/terms/");
    }

    #[test]
    fn no_project_table_is_an_error() {
        let dir =
            std::env::temp_dir().join(format!("vz_cli_book_test_noproj_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), "site_name = \"x\"\n").unwrap();
        let e = Book::read(&dir).unwrap_err();
        assert!(matches!(e, ReadError::NoProject), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
