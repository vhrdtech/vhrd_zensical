//! The comments extension's model (COMMENT-1): each top-level block's source file and line, and the settings the
//! page's script reads.
//!
//! A block's source is the file that holds its Markdown: the page's own file, or the file a snippet line
//! (`--8<-- "path"`) includes, with that file's own line. Paths are relative to the project root
//! (`docs/user/usage.md`), so the script can open each in the forge's editor from the book root's address there.
//! The blocks are found by [`crate::md_blocks`]; when they do not number as many as the page rendered, no block
//! is marked and the script falls back to the page's file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vz_core::comments::{Comments, Target};

/// How deep snippet lines are followed into the files they include
pub const INCLUDE_DEPTH_MAX: usize = 4;

/// Bytes of a page or an included file read at most
// spirit-level: allow(exact-units-quantity) a byte count passed to the bounded reader, next to std's u64 sizes
pub const SOURCE_BYTES_MAX: u64 = 16 << 20;

/// Where a block's Markdown starts
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The file, relative to the project root, with `/` between its parts
    pub path: String,
    /// Its first line, 1-based
    pub line: usize,
}

impl Source {
    /// The block's mark, `path:line`, as the page carries it in `data-vz-src`
    pub fn mark(&self) -> String {
        format!("{}:{}", self.path, self.line)
    }
}

/// An included file found on the disk: its path from the root and its text
pub struct Included {
    /// Relative to the project root
    pub path: String,
    /// The lines the snippet line takes, already cut to its line range
    pub text: String,
    /// The line of the file that `text` starts at, 1-based
    pub first_line: usize,
}

/// Each top-level block's source: `text` is the file at `path`; `include(snippet)` finds what a snippet line
/// includes, `None` when it cannot (then the snippet line's own block is the source)
pub fn block_sources(
    path: &str,
    text: &str,
    include: &dyn Fn(&str) -> Option<Included>,
) -> Vec<Source> {
    sources_at(path, text, 1, include, 0)
}

fn sources_at(
    path: &str,
    text: &str,
    first_line: usize,
    include: &dyn Fn(&str) -> Option<Included>,
    depth: usize,
) -> Vec<Source> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut included: BTreeMap<String, Vec<Source>> = BTreeMap::new();
    if depth < INCLUDE_DEPTH_MAX {
        for snippet in lines.iter().filter_map(|l| crate::md_blocks::snippet(l)) {
            if included.contains_key(snippet) {
                continue;
            }
            if let Some(inc) = include(snippet) {
                let inner = sources_at(&inc.path, &inc.text, inc.first_line, include, depth + 1);
                included.insert(snippet.to_owned(), inner);
            }
        }
    }
    let spans =
        crate::md_blocks::blocks_with(text, |p| included.get(p).map(Vec::len).filter(|&n| n > 0));
    let mut out = Vec::with_capacity(spans.len());
    let mut i = 0;
    while i < spans.len() {
        let (start, end) = spans[i];
        let inner = (start == end)
            .then(|| lines.get(start - 1).copied())
            .flatten()
            .and_then(crate::md_blocks::snippet)
            .and_then(|s| included.get(s))
            .filter(|v| !v.is_empty());
        if let Some(inner) = inner {
            out.extend(inner.iter().cloned());
            i += inner.len();
        } else {
            out.push(Source {
                path: path.to_owned(),
                line: start + first_line - 1,
            });
            i += 1;
        }
    }
    out
}

/// The book's files on the disk, as the comments extension reads them
pub struct Disk {
    /// The project root, canonical
    pub root: PathBuf,
    /// The folders snippet lines include from, in the order the snippets extension tries them
    pub bases: Vec<PathBuf>,
}

impl Disk {
    /// The book at `root`, its snippets read from `bases` (relative to `root` or absolute)
    ///
    /// # Errors
    ///
    /// The root does not resolve.
    pub fn new(root: &Path, bases: &[PathBuf]) -> std::io::Result<Self> {
        let root = std::fs::canonicalize(root)?;
        let bases = bases.iter().map(|b| root.join(b)).collect();
        Ok(Self { root, bases })
    }

    /// The path of `file` from the root, with `/` between its parts; `None` outside the root
    fn relative(&self, file: &Path) -> Option<String> {
        let file = std::fs::canonicalize(file).ok()?;
        let rel = file.strip_prefix(&self.root).ok()?;
        let parts: Option<Vec<&str>> = rel.components().map(|c| c.as_os_str().to_str()).collect();
        Some(parts?.join("/"))
    }

    /// What `snippet` includes: `path`, or `path:start:end` for a range of its lines; a section or an address is
    /// not followed
    pub fn include(&self, snippet: &str) -> Option<Included> {
        if snippet.contains("://") {
            return None;
        }
        let (file, range) = match snippet.split_once(':') {
            Some((f, r)) => (f, Some(r)),
            None => (snippet, None),
        };
        let range = match range {
            None => None,
            Some(r) => {
                let (a, b) = r.split_once(':').unwrap_or((r, ""));
                let start = if a.is_empty() { 1 } else { a.parse().ok()? };
                let end = if b.is_empty() {
                    usize::MAX
                } else {
                    b.parse().ok()?
                };
                Some((start.max(1), end))
            }
        };
        let found = self
            .bases
            .iter()
            .map(|b| b.join(file))
            .find(|p| p.is_file())?;
        let path = self.relative(&found)?;
        let text = crate::read::text(&found, SOURCE_BYTES_MAX).ok()?;
        let Some((start, end)) = range else {
            return Some(Included {
                path,
                text,
                first_line: 1,
            });
        };
        let cut: Vec<&str> = text
            .split('\n')
            .skip(start - 1)
            .take(end.saturating_sub(start - 1))
            .collect();
        Some(Included {
            path,
            text: cut.join("\n"),
            first_line: start,
        })
    }

    /// The sources of the page at `page` (relative to the root), when its blocks number `count`
    pub fn page_sources(&self, page: &str, count: usize) -> Option<Vec<Source>> {
        let text = crate::read::text(&self.root.join(page), SOURCE_BYTES_MAX).ok()?;
        let out = block_sources(page, &text, &|s| self.include(s));
        (out.len() == count).then_some(out)
    }
}

/// The page's file from the project root: `docs_dir` and the page's path in it
pub fn page_path(docs_dir: &str, page: &str) -> String {
    let docs = docs_dir.trim_matches('/');
    if docs.is_empty() || docs == "." {
        page.to_owned()
    } else {
        format!("{docs}/{page}")
    }
}

/// The address of the project root in the forge's editor
///
/// `edit_uri` (relative to `repo_url`, or absolute) names the docs folder there, so each part of `docs_dir` is
/// taken off its end; `None` when it has too few parts.
pub fn edit_root(repo_url: &str, edit_uri: &str, docs_dir: &str) -> Option<String> {
    let base = if edit_uri.starts_with("https://") || edit_uri.starts_with("http://") {
        edit_uri.trim_end_matches('/').to_owned()
    } else {
        format!(
            "{}/{}",
            repo_url.trim_end_matches('/'),
            edit_uri.trim_matches('/')
        )
    };
    let (scheme, rest) = base.split_once("://")?;
    let mut parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    for _ in docs_dir.split('/').filter(|p| !p.is_empty() && *p != ".") {
        // the host and at least one part of the path stay
        if parts.len() <= 2 {
            return None;
        }
        parts.pop();
    }
    Some(format!("{scheme}://{}/", parts.join("/")))
}

/// The address of the project root in GitHub's file view, from its address in the editor; `None` for another
/// forge or another kind of address
pub fn view_root(edit_root: &str) -> Option<String> {
    let rest = edit_root.strip_prefix("https://github.com/")?;
    let mut parts: Vec<&str> = rest.split('/').collect();
    if parts.get(2) != Some(&"edit") {
        return None;
    }
    parts[2] = "blob";
    Some(format!("https://github.com/{}", parts.join("/")))
}

/// The page a comment is made on
#[derive(Clone, Copy, Debug)]
pub struct Page<'a> {
    /// `site_url`: the book's address; the review is kept under it, and comments link to it
    pub site: Option<&'a str>,
    /// `site_name`: names the review in the issue's title
    pub book: Option<&'a str>,
    /// The page's address from the book's, `user/usage/`
    pub url: &'a str,
    /// The page's file from the project root, for a selection no block mark covers
    pub file: &'a str,
}

/// What a page's script needs, as the JSON text the page carries in `data-vz-comments`; `None` when there is
/// nothing to offer: no target and no editor address
///
/// - `github` and `labels`, or `discourse` and `category`: where the review goes.
/// - `edit`: the project root in the forge's editor, for "Suggest a change"; `view`: in GitHub's file view.
/// - `site`, `book`, `url`, `file`: the [`Page`].
pub fn page_settings(
    comments: Option<&Comments>,
    edit: Option<&str>,
    page: Page<'_>,
) -> Option<String> {
    let mut out = serde_json::Map::new();
    match comments.map(|c| &c.target) {
        Some(Target::Github { repo, labels }) => {
            out.insert("github".into(), repo.clone().into());
            out.insert("labels".into(), labels.clone().into());
        }
        Some(Target::Discourse { url, category }) => {
            out.insert("discourse".into(), url.clone().into());
            if let Some(c) = category {
                out.insert("category".into(), c.clone().into());
            }
        }
        None if edit.is_none() => return None,
        None => {}
    }
    if let Some(e) = edit {
        out.insert("edit".into(), e.into());
        if let Some(v) = view_root(e) {
            out.insert("view".into(), v.into());
        }
    }
    if let Some(site) = page.site {
        out.insert("site".into(), site.into());
    }
    if let Some(book) = page.book {
        out.insert("book".into(), book.into());
    }
    out.insert("url".into(), page.url.into());
    out.insert("file".into(), page.file.into());
    Some(serde_json::Value::Object(out).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<Included> {
        None
    }

    #[test]
    fn each_block_names_its_first_line() {
        let page = "---\nlevel: basic\n---\n\n# Title\n\nOne\ntwo\n\n```rust\nfn f() {}\n```\n";
        let s = block_sources("docs/a.md", page, &none);
        let marks: Vec<String> = s.iter().map(Source::mark).collect();
        assert_eq!(marks, ["docs/a.md:5", "docs/a.md:7", "docs/a.md:10"]);
    }

    #[test]
    fn included_blocks_name_the_file_that_holds_them() {
        let page = "# Title\n\n--8<-- \"parts/b.md\"\n\nAfter\n";
        let include = |s: &str| {
            (s == "parts/b.md")
                .then(|| Included {
                    path: "docs/parts/b.md".into(),
                    text: "One\n\n## Two\n\n--8<-- \"parts/c.md\"\n".into(),
                    first_line: 1,
                })
                .or_else(|| {
                    (s == "parts/c.md").then(|| Included {
                        path: "docs/parts/c.md".into(),
                        text: "Deep\n".into(),
                        first_line: 1,
                    })
                })
        };
        let marks: Vec<String> = block_sources("docs/a.md", page, &include)
            .iter()
            .map(Source::mark)
            .collect();
        assert_eq!(
            marks,
            [
                "docs/a.md:1",
                "docs/parts/b.md:1",
                "docs/parts/b.md:3",
                "docs/parts/c.md:1",
                "docs/a.md:5"
            ]
        );
    }

    #[test]
    fn a_line_range_counts_from_its_first_line() {
        let page = "--8<-- \"x.md:3:4\"\n";
        let include = |_: &str| {
            Some(Included {
                path: "x.md".into(),
                text: "A\n\nB".into(),
                first_line: 3,
            })
        };
        let marks: Vec<String> = block_sources("p.md", page, &include)
            .iter()
            .map(Source::mark)
            .collect();
        assert_eq!(marks, ["x.md:3", "x.md:5"]);
    }

    #[test]
    fn an_include_that_does_not_read_is_its_snippet_line() {
        let page = "A\n\n--8<-- \"gone.md\"\n";
        let marks: Vec<String> = block_sources("p.md", page, &none)
            .iter()
            .map(Source::mark)
            .collect();
        assert_eq!(marks, ["p.md:1", "p.md:3"]);
    }

    #[test]
    fn includes_stop_at_the_depth_limit() {
        let page = "--8<-- \"self.md\"\n";
        let include = |_: &str| {
            Some(Included {
                path: "self.md".into(),
                text: page.into(),
                first_line: 1,
            })
        };
        let s = block_sources("self.md", page, &include);
        assert_eq!(
            s,
            [Source {
                path: "self.md".into(),
                line: 1
            }]
        );
    }

    #[test]
    fn the_disk_reads_pages_and_includes_from_the_root() {
        let dir = std::env::temp_dir().join(format!("vz_refs_comments_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs/parts")).unwrap();
        std::fs::write(dir.join("docs/a.md"), "# A\n\n--8<-- \"parts/b.md:2:3\"\n").unwrap();
        std::fs::write(dir.join("docs/parts/b.md"), "skip\nB1\n\nB2\n").unwrap();
        let disk = Disk::new(&dir, &[PathBuf::from("docs")]).unwrap();
        let s = disk.page_sources("docs/a.md", 2).unwrap();
        let marks: Vec<String> = s.iter().map(Source::mark).collect();
        assert_eq!(marks, ["docs/a.md:1", "docs/parts/b.md:2"]);
        assert!(disk.page_sources("docs/a.md", 3).is_none(), "count differs");
        assert!(disk.include("https://x/y.md").is_none());
        assert!(disk.include("parts/b.md:sec").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_edit_root_is_the_docs_folder_less_docs_dir() {
        let repo = "https://github.com/o/r";
        assert_eq!(
            edit_root(repo, "edit/main/docs", "docs").as_deref(),
            Some("https://github.com/o/r/edit/main/")
        );
        assert_eq!(
            edit_root(repo, "edit/main/book/docs/", "docs").as_deref(),
            Some("https://github.com/o/r/edit/main/book/")
        );
        assert_eq!(
            edit_root(repo, "https://gitlab.example/o/r/-/edit/dev/pages", "pages").as_deref(),
            Some("https://gitlab.example/o/r/-/edit/dev/")
        );
        assert_eq!(
            edit_root("https://github.com/", "docs", "a/b").as_deref(),
            None
        );
        assert_eq!(page_path("docs", "user/x.md"), "docs/user/x.md");
        assert_eq!(page_path(".", "x.md"), "x.md");
    }

    #[test]
    fn the_view_root_is_github_only() {
        assert_eq!(
            view_root("https://github.com/o/r/edit/main/").as_deref(),
            Some("https://github.com/o/r/blob/main/")
        );
        assert_eq!(view_root("https://gitlab.example/o/r/-/edit/main/"), None);
        assert_eq!(view_root("https://github.com/o/r/blob/main/"), None);
    }

    #[test]
    fn page_settings_carry_the_target_and_the_editor() {
        let c =
            Comments::from_json(serde_json::json!({"github": "o/r", "labels": ["docs"]})).unwrap();
        let page = Page {
            site: Some("https://x.org/b/"),
            book: Some("B"),
            url: "a/",
            file: "docs/a.md",
        };
        let s = page_settings(Some(&c), Some("https://github.com/o/r/edit/main/"), page).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "github": "o/r",
                "labels": ["docs"],
                "edit": "https://github.com/o/r/edit/main/",
                "view": "https://github.com/o/r/blob/main/",
                "site": "https://x.org/b/",
                "book": "B",
                "url": "a/",
                "file": "docs/a.md"
            })
        );
        let d =
            Comments::from_json(serde_json::json!({"discourse": {"url": "https://f.x"}})).unwrap();
        let bare = Page {
            site: None,
            book: None,
            url: "",
            file: "a.md",
        };
        let s = page_settings(Some(&d), None, bare).unwrap();
        assert_eq!(s, r#"{"discourse":"https://f.x","file":"a.md","url":""}"#);
        assert_eq!(page_settings(None, None, bare), None);
    }
}
