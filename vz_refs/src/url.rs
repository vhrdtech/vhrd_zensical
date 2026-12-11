//! A page's address and the links the kit writes on it, relative to it.
//!
//! The kit links pages relatively, never from the host's root: a book served under a path (`site_url`
//! `https://example.org/book/`) keeps its links whatever that path is.

/// The folder a page is served from, from the site's root: `guide/` for the URL `guide/power.html`, `guide/power/`
/// for `/guide/power/`.
///
/// `url` is the page's URL from the site's root, when the caller knows it; without it the page's folder under
/// directory URLs (`guide/power.md` at `guide/power/`), from `page`, the page's path under the docs folder.
pub fn page_dir(page: &str, url: Option<&str>) -> String {
    url.map_or_else(|| directory_url(page), |u| url_dir(u).to_owned())
}

/// The folder of a page's source under the docs folder: `guide/` for `guide/power.md`, empty for `index.md`.
///
/// Zensical resolves a relative link in a page's Markdown from this folder, as it does an image's, and rewrites it
/// for the page's URL: a link the kit writes into Markdown is relative to it, not to [`page_dir`].
pub fn source_dir(page: &str) -> &str {
    page.rfind('/').map_or("", |at| &page[..=at])
}

/// `target`, an address from the site's root (`casts/w.cast`, `glossary/#term-crc`; a leading `/` is the same
/// root), as a link from a page served in the folder `dir` ([`page_dir`]).
pub fn relative(dir: &str, target: &str) -> String {
    let target = target.trim_start_matches('/');
    let (path, tail) = target
        .find(['#', '?'])
        .map_or((target, ""), |at| target.split_at(at));
    let from: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    let (folders, last) = path.rsplit_once('/').unwrap_or(("", path));
    let folders: Vec<&str> = folders.split('/').filter(|s| !s.is_empty()).collect();
    let common = from
        .iter()
        .zip(&folders)
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = "../".repeat(from.len() - common);
    for folder in &folders[common..] {
        out.push_str(folder);
        out.push('/');
    }
    out.push_str(last);
    if out.is_empty() {
        out.push_str("./");
    }
    out.push_str(tail);
    out
}

/// `link`, relative to the folder `dir`, as an address from the site's root.
///
/// `intro/limits/` for `../intro/limits/` from `glossary/`. Each `..` above the root stays in front, for the link
/// check to name.
pub fn join(dir: &str, link: &str) -> String {
    let (path, tail) = link
        .find(['#', '?'])
        .map_or((link, ""), |at| link.split_at(at));
    let mut out: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    let mut above = 0;
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if out.pop().is_none() {
                    above += 1;
                }
            }
            s => out.push(s),
        }
    }
    let mut joined = "../".repeat(above) + &out.join("/");
    if !out.is_empty() && matches!(path.rsplit('/').next(), Some("" | "." | "..")) {
        joined.push('/');
    }
    joined + tail
}

/// The folder part of a page URL: `guide/power/` of `guide/power/`, `guide/` of `guide/power.html`
fn url_dir(url: &str) -> &str {
    let url = url.trim_start_matches('/');
    url.rfind('/').map_or("", |at| &url[..=at])
}

/// A page's folder URL under directory URLs: `guide/power/` for `guide/power.md`, `guide/` for `guide/index.md`
fn directory_url(page: &str) -> String {
    let stem = page.strip_suffix(".md").unwrap_or(page);
    match stem.rsplit_once('/') {
        Some((dir, "index" | "README")) => format!("{dir}/"),
        None if stem == "index" || stem == "README" || stem.is_empty() => String::new(),
        _ => format!("{stem}/"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_joins_its_folder_into_an_address_from_the_root() {
        assert_eq!(join("glossary/", "../intro/limits/"), "intro/limits/");
        assert_eq!(
            join("glossary/", "../intro/limits/#why"),
            "intro/limits/#why"
        );
        assert_eq!(join("guide/", "power.html"), "guide/power.html");
        assert_eq!(join("guide/", "./"), "guide/");
        assert_eq!(join("guide/", "#top"), "guide/#top");
        assert_eq!(join("", "../x/"), "../x/");
    }

    #[test]
    fn a_source_folder_is_the_folder_of_the_pages_markdown() {
        assert_eq!(source_dir("index.md"), "");
        assert_eq!(source_dir("basic/measuring_current.md"), "basic/");
        assert_eq!(source_dir("guide/power/index.md"), "guide/power/");
    }

    #[test]
    fn a_pages_folder_comes_from_its_url_else_its_path() {
        assert_eq!(page_dir("index.md", None), "");
        assert_eq!(page_dir("guide/index.md", None), "guide/");
        assert_eq!(page_dir("guide/power.md", None), "guide/power/");
        assert_eq!(
            page_dir("guide/power.md", Some("guide/power.html")),
            "guide/"
        );
        assert_eq!(
            page_dir("guide/power.md", Some("/guide/power/")),
            "guide/power/"
        );
        assert_eq!(page_dir("index.md", Some("")), "");
    }

    #[test]
    fn a_link_climbs_only_out_of_the_folders_it_does_not_share() {
        assert_eq!(relative("", "glossary/#term-crc"), "glossary/#term-crc");
        assert_eq!(
            relative("basic/measuring_current/", "/glossary/#term-plug"),
            "../../glossary/#term-plug"
        );
        assert_eq!(relative("glossary/", "glossary/#term-crc"), "./#term-crc");
        assert_eq!(relative("guide/power/", "guide/usb/"), "../usb/");
        assert_eq!(relative("guide/", "guide/power.html"), "power.html");
        assert_eq!(relative("guide/", "casts/w.cast"), "../casts/w.cast");
        assert_eq!(relative("", ""), "./");
        assert_eq!(relative("a/", "a/b/c.png?v=1#x"), "b/c.png?v=1#x");
    }
}
