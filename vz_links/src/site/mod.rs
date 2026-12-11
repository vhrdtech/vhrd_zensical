//! A built site's internal links resolved: every page's links, images and `#anchors` against the site's files.
//!
//! A relative address resolves from its page's folder. A root-absolute one (`/glossary/`) resolves from the path
//! the site is served under, the path of `site_url` (`/book/` of `https://example.org/book/`); one outside that
//! path is broken, since the host serves something else there. An absolute address under `site_url` is internal
//! too. A folder address resolves to its `index.html`; an anchor must be an `id` (or an `a`'s `name`) of the target
//! page, except the empty one and `top`. Other schemes (`mailto:`, `data:`) are not checked; outside `http` and
//! `https` addresses are collected for [`crate::external`].

use crate::html;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Files in a built site at most
pub const SITE_FILES_MAX: usize = 200_000;

/// Bytes of one page read at most
// spirit-level: allow(exact-units-quantity) a byte count passed to take(), next to std's u64 sizes
pub const PAGE_BYTES_MAX: u64 = 64 << 20;

/// Where on a page a link is written
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The page's file under the site's folder, `/` separators
    pub page: String,
    /// The line of the tag, from 1
    pub line: usize,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.page, self.line)
    }
}

/// Why an internal link does not resolve
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// No file of the site is at the address
    NoTarget {
        /// The address's path from the site's root
        path: String,
    },
    /// The target page has no such anchor
    NoAnchor {
        /// The target page's file
        page: String,
        /// The anchor, decoded
        anchor: String,
    },
    /// A root-absolute address outside the path the site is served under
    OutsideSite {
        /// The site's path, `/book/`
        base: String,
    },
    /// A relative address that climbs above the site's root
    AboveRoot,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTarget { path } => write!(f, "no file at `{path}` in the site"),
            Self::NoAnchor { page, anchor } => write!(f, "`{page}` has no anchor `{anchor}`"),
            Self::OutsideSite { base } => write!(
                f,
                "root-absolute, outside the path `{base}` the site is served under"
            ),
            Self::AboveRoot => write!(f, "climbs above the site's root"),
        }
    }
}

/// An internal link that does not resolve
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// Where it is written
    pub place: Place,
    /// The address as written
    pub link: String,
    /// Why it does not resolve
    pub problem: Problem,
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.place, self.link, self.problem)
    }
}

/// What the check of a built site found
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// HTML pages read
    pub pages: usize,
    /// Internal links checked, each distinct one once per page
    pub links: usize,
    /// The internal links that do not resolve, in order of page and line
    pub broken: Vec<Broken>,
    /// Outside `http` and `https` addresses without their anchor, each with every place that links to it
    pub outside: BTreeMap<String, Vec<Place>>,
}

/// Why a built site cannot be checked
#[derive(Debug)]
pub enum SiteError {
    /// There is no folder at the site's path
    NoSite {
        /// The site's folder
        dir: PathBuf,
    },
    /// A folder cannot be listed or a page cannot be read
    Read {
        /// The folder or file
        path: PathBuf,
        /// Why
        source: std::io::Error,
    },
    /// More than [`SITE_FILES_MAX`] files
    TooManyFiles,
    /// A page is larger than [`PAGE_BYTES_MAX`]
    TooLarge {
        /// The page's file
        path: PathBuf,
    },
}

impl fmt::Display for SiteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSite { dir } => write!(
                f,
                "no built site at {}: build the book first",
                dir.display()
            ),
            Self::Read { path, .. } => write!(f, "reading {}", path.display()),
            Self::TooManyFiles => write!(f, "more than {SITE_FILES_MAX} files in the site"),
            Self::TooLarge { path } => {
                write!(f, "{}: larger than {PAGE_BYTES_MAX} bytes", path.display())
            }
        }
    }
}

impl std::error::Error for SiteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::NoSite { .. } | Self::TooManyFiles | Self::TooLarge { .. } => None,
        }
    }
}

/// Where the site is served: the origin and path of `site_url`
struct Served {
    /// `https://example.org`, when the book names a `site_url`
    origin: Option<String>,
    /// `/book/`: starts and ends with `/`
    base: String,
}

impl Served {
    fn new(site_url: Option<&str>) -> Self {
        let Some(url) = site_url.map(str::trim).filter(|u| !u.is_empty()) else {
            return Self {
                origin: None,
                base: "/".to_owned(),
            };
        };
        let after_scheme = url.find("://").map_or(0, |at| at + 3);
        let (origin, path) = match url[after_scheme..].find('/') {
            Some(at) => url.split_at(after_scheme + at),
            None => (url, "/"),
        };
        let mut base = path.to_owned();
        if !base.ends_with('/') {
            base.push('/');
        }
        Self {
            origin: Some(origin.to_ascii_lowercase()),
            base,
        }
    }
}

impl Served {
    /// The path on the site's host of the absolute address `url` (no anchor or query), when it is on that host
    fn on_host<'a>(&self, url: &'a str) -> Option<&'a str> {
        let origin = self.origin.as_deref()?;
        let tail = url.get(origin.len()..)?;
        if !url[..origin.len()].eq_ignore_ascii_case(origin) {
            return None;
        }
        match tail {
            "" => Some("/"),
            t if t.starts_with('/') => Some(t),
            _ => None,
        }
    }

    /// The path from the site's root of `path`, a path from the host's root, when it is under the site's path
    fn in_site<'a>(&self, path: &'a str) -> Option<&'a str> {
        path.strip_prefix(self.base.as_str()).or_else(|| {
            (path.len() + 1 == self.base.len() && self.base.starts_with(path)).then_some("")
        })
    }
}

/// What an address is, seen from the site
enum Kind {
    /// A path from the site's root, and the anchor
    Internal { path: String, anchor: String },
    /// An outside `http` or `https` address, without its anchor
    Outside(String),
    /// Not checked: another scheme, or an anchor-free reference to the page itself
    Skipped,
    /// Broken before any file is looked at
    Broken(Problem),
}

/// Checks the links of the built site in `dir`, served at `site_url` when the book names one
///
/// # Errors
///
/// There is no folder at `dir`, a folder or page cannot be read, or the site is too large.
pub fn check(dir: &Path, site_url: Option<&str>) -> Result<Report, SiteError> {
    if !dir.is_dir() {
        return Err(SiteError::NoSite {
            dir: dir.to_path_buf(),
        });
    }
    let served = Served::new(site_url);
    let files = walk(dir)?;
    let mut pages = BTreeMap::new();
    for file in files.iter().filter(|f| is_page(f)) {
        pages.insert(file.clone(), html::scan(&read_page(&dir.join(file))?));
    }
    let anchors: BTreeMap<&str, BTreeSet<&str>> = pages
        .iter()
        .map(|(page, scan)| {
            (
                page.as_str(),
                scan.anchors.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    let mut report = Report {
        pages: pages.len(),
        ..Report::default()
    };
    for (page, scan) in &pages {
        let mut seen = BTreeSet::new();
        for link in &scan.links {
            if !seen.insert(link.url.as_str()) {
                continue;
            }
            let place = Place {
                page: page.clone(),
                line: link.line,
            };
            let problem = match classify(&link.url, page, &served) {
                Kind::Skipped => continue,
                Kind::Outside(url) => {
                    report.outside.entry(url).or_default().push(place);
                    continue;
                }
                Kind::Broken(problem) => Some(problem),
                Kind::Internal { path, anchor } => resolve(&path, &anchor, &files, &anchors),
            };
            report.links += 1;
            if let Some(problem) = problem {
                report.broken.push(Broken {
                    place,
                    link: link.url.clone(),
                    problem,
                });
            }
        }
    }
    Ok(report)
}

/// Every file under `dir`, from it with `/` separators, sorted
fn walk(dir: &Path) -> Result<BTreeSet<String>, SiteError> {
    let mut files = BTreeSet::new();
    let mut dirs = vec![String::new()];
    while let Some(rel) = dirs.pop() {
        let path = dir.join(&rel);
        let err = |source| SiteError::Read {
            path: path.clone(),
            source,
        };
        for entry in std::fs::read_dir(&path).map_err(err)? {
            let entry = entry.map_err(err)?;
            let name = format!("{rel}{}", entry.file_name().to_string_lossy());
            if entry.file_type().map_err(err)?.is_dir() {
                dirs.push(format!("{name}/"));
            } else {
                files.insert(name);
            }
            if files.len() + dirs.len() > SITE_FILES_MAX {
                return Err(SiteError::TooManyFiles);
            }
        }
    }
    Ok(files)
}

fn is_page(file: &str) -> bool {
    Path::new(file)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
}

/// A page's text, bounded by [`PAGE_BYTES_MAX`]; bytes that are no UTF-8 are replaced
fn read_page(path: &Path) -> Result<String, SiteError> {
    let err = |source| SiteError::Read {
        path: path.to_path_buf(),
        source,
    };
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(err)?
        .take(PAGE_BYTES_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() as u64 > PAGE_BYTES_MAX {
        return Err(SiteError::TooLarge {
            path: path.to_path_buf(),
        });
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// What `url`, written on `page`, is
fn classify(url: &str, page: &str, served: &Served) -> Kind {
    let (rest, anchor) = url.split_once('#').unwrap_or((url, ""));
    let path = rest.split_once('?').map_or(rest, |(p, _)| p);
    if let Some(end) = scheme_end(url) {
        if !matches!(url[..end].to_ascii_lowercase().as_str(), "http" | "https") {
            return Kind::Skipped;
        }
        if let Some(in_site) = served.on_host(path).and_then(|p| served.in_site(p)) {
            return internal(in_site, anchor);
        }
        return Kind::Outside(rest.to_owned());
    }
    if let Some(after) = rest.strip_prefix("//") {
        return Kind::Outside(format!("https://{after}"));
    }
    if path.starts_with('/') {
        return served.in_site(path).map_or_else(
            || {
                Kind::Broken(Problem::OutsideSite {
                    base: served.base.clone(),
                })
            },
            |in_site| internal(in_site, anchor),
        );
    }
    if path.is_empty() {
        return if anchor.is_empty() {
            Kind::Skipped
        } else {
            Kind::Internal {
                path: page.to_owned(),
                anchor: decode(anchor),
            }
        };
    }
    let folder = page.rfind('/').map_or("", |at| &page[..=at]);
    internal(&format!("{folder}{path}"), anchor)
}

/// The end of `url`'s scheme, before its `:`, when it has one
fn scheme_end(url: &str) -> Option<usize> {
    let end = url.find(':')?;
    let scheme = &url[..end];
    let mut chars = scheme.chars();
    (chars.next()?.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
    .then_some(end)
}

/// The internal address `path`, from the site's root, with `anchor`; escapes decoded, `.` and `..` resolved
fn internal(path: &str, anchor: &str) -> Kind {
    let path = decode(path);
    let segments: Vec<&str> = path.split('/').collect();
    let mut parts: Vec<&str> = Vec::new();
    for segment in &segments {
        match *segment {
            "." | "" => {}
            ".." => {
                if parts.pop().is_none() {
                    return Kind::Broken(Problem::AboveRoot);
                }
            }
            s => parts.push(s),
        }
    }
    let mut out = parts.join("/");
    if matches!(segments.last(), Some(&("" | "." | ".."))) && !out.is_empty() {
        out.push('/');
    }
    Kind::Internal {
        path: out,
        anchor: decode(anchor),
    }
}

/// Why the internal `path` with `anchor` does not resolve, if it does not
fn resolve(
    path: &str,
    anchor: &str,
    files: &BTreeSet<String>,
    anchors: &BTreeMap<&str, BTreeSet<&str>>,
) -> Option<Problem> {
    let target = if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else if files.contains(path) {
        path.to_owned()
    } else {
        format!("{path}/index.html")
    };
    if !files.contains(&target) {
        return Some(Problem::NoTarget {
            path: path.to_owned(),
        });
    }
    if anchor.is_empty() || anchor == "top" || anchor.starts_with(":~:") || !is_page(&target) {
        return None;
    }
    let found = anchors
        .get(target.as_str())
        .is_some_and(|ids| ids.contains(anchor));
    (!found).then(|| Problem::NoAnchor {
        page: target,
        anchor: anchor.to_owned(),
    })
}

/// `text` with its `%XX` escapes decoded; one that is no escape, or bytes that are no UTF-8, stay as they are
fn decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| char::from(c).to_digit(16);
        match (
            b[i],
            b.get(i + 1).copied().and_then(hex),
            b.get(i + 2).copied().and_then(hex),
        ) {
            (b'%', Some(hi), Some(lo)) => {
                out.push((hi * 16 + lo) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests;
