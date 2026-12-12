//! A page's terminal recording blocks ([`vz_core::casts`]) written as figures.
//!
//! Each block becomes a `figure.vz-cast` whose `data-vz-cast` is the recording's URL relative to the page, holding
//! the transcript as a `console` fence in `div.vz-cast-transcript` and the caption as a `figcaption`. The figure
//! is HTML with `markdown="1"` (the `md_in_html` extension), so the fence takes the page's own highlighting. A
//! labelled block's figure has its label as `id` and always a `figcaption`, where the numbers extension puts its
//! number.
//! `vz-casts.js` swaps the player in for the transcript in the browser.

use std::path::Path;
use vz_core::casts::{self, Cast, CastProblem, FileFault, Role};

/// The page's lines with each recording block written as its figure.
///
/// `root` is the project root the blocks name their files from, `docs` the docs folder from it, `page` the page's
/// path under it (for errors and its URL) and `url` the page's URL from the site's root, when the caller knows it;
/// without it the URL is the page's under directory URLs (`guide/power.md` at `guide/power/`).
///
/// # Errors
///
/// A block does not read, or a file it names is missing, unreadable or unfit: the problem `vz check` names.
pub fn expand(
    lines: Vec<String>,
    root: &Path,
    docs: &str,
    page: &str,
    url: Option<&str>,
) -> Result<Vec<String>, CastProblem> {
    let text = lines.join("\n");
    let found = casts::find(&text).map_err(|error| CastProblem::Block {
        page: page.to_owned(),
        error,
    })?;
    if found.is_empty() {
        return Ok(lines);
    }
    let base = crate::url::page_dir(page, url);
    let mut out = Vec::with_capacity(lines.len());
    let mut next = 0;
    for cast in &found {
        let figure = figure(cast, root, docs, page, &base)?;
        out.extend(lines[next..cast.line - 1].iter().cloned());
        out.extend(figure);
        next = cast.end;
    }
    out.extend(lines[next..].iter().cloned());
    Ok(out)
}

/// The lines of one block's figure
fn figure(
    cast: &Cast,
    root: &Path,
    docs: &str,
    page: &str,
    base: &str,
) -> Result<Vec<String>, CastProblem> {
    let problem = |role, path: &str, fault| CastProblem::File {
        page: page.to_owned(),
        line: cast.line,
        role,
        path: path.to_owned(),
        fault,
    };
    let recording = |fault| problem(Role::Recording, &cast.recording, fault);
    let served =
        casts::served(&cast.recording, docs).ok_or_else(|| recording(FileFault::NotServed))?;
    let first =
        crate::read::first_line(&root.join(&cast.recording), casts::HEADER_BYTES_MAX as u64)
            .map_err(|e| recording(fault_of(&e)))?;
    let header = casts::header(&first).map_err(|e| recording(FileFault::Header(e)))?;
    let transcript = |fault| problem(Role::Transcript, &cast.transcript, fault);
    let text = crate::read::text(&root.join(&cast.transcript), vz_core::FILE_BYTES_MAX as u64)
        .map_err(|e| transcript(fault_of(&e)))?;
    if let Some(fault) = casts::transcript_fault(&text) {
        return Err(transcript(fault));
    }
    let text = text.trim_end();
    let src = crate::url::relative(base, served);
    let id = cast
        .label
        .as_ref()
        .map_or_else(String::new, |label| format!(" id=\"{label}\""));
    let fence = "`".repeat(longest_backtick_run(text).max(2) + 1);
    let mut out = vec![
        format!(
            "<figure class=\"vz-figure vz-cast\"{id} data-vz-cast=\"{}\" data-vz-cast-size=\"{}x{}\" markdown=\"1\">",
            attribute(&src),
            header.width,
            header.height
        ),
        "<div class=\"vz-cast-transcript\" markdown=\"1\">".to_owned(),
        String::new(),
        format!("{fence}console"),
    ];
    out.extend(text.lines().map(str::to_owned));
    out.extend([fence, String::new(), "</div>".to_owned()]);
    if !cast.caption.is_empty() || cast.label.is_some() {
        out.push(format!(
            "<figcaption markdown=\"span\">{}</figcaption>",
            cast.caption
        ));
    }
    out.push("</figure>".to_owned());
    Ok(out)
}

/// A file's read error as the fault `vz check` names
fn fault_of(e: &std::io::Error) -> FileFault {
    if e.kind() == std::io::ErrorKind::NotFound {
        FileFault::Missing
    } else {
        FileFault::Unreadable(e.to_string())
    }
}

/// The longest run of backticks in `text`
fn longest_backtick_run(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

/// `value` escaped for a double-quoted HTML attribute
fn attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vz_refs_casts_{}_{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("docs/casts")).unwrap();
        std::fs::write(
            dir.join("docs/casts/w.cast"),
            "{\"version\": 2, \"width\": 110, \"height\": 32}\n[0.5, \"o\", \"x\"]\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("docs/casts/w.txt"),
            "$ pw power watch\n3V3  3.31 V  ```\n\n",
        )
        .unwrap();
        dir
    }

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    const PAGE: &str = "# Power\n\n/// cast | `pw power watch`: the rails & more\n    recording: docs/casts/w.cast\n    transcript: docs/casts/w.txt\n///\n\nAfter.";

    #[test]
    fn a_block_becomes_its_figure_with_the_transcript_as_a_console_fence() {
        let dir = book("figure");
        let out = expand(lines(PAGE), &dir, "docs", "guide/power.md", None).unwrap();
        assert_eq!(
            out,
            [
                "# Power",
                "",
                "<figure class=\"vz-figure vz-cast\" data-vz-cast=\"../../casts/w.cast\" data-vz-cast-size=\"110x32\" markdown=\"1\">",
                "<div class=\"vz-cast-transcript\" markdown=\"1\">",
                "",
                "````console",
                "$ pw power watch",
                "3V3  3.31 V  ```",
                "````",
                "",
                "</div>",
                "<figcaption markdown=\"span\">`pw power watch`: the rails & more</figcaption>",
                "</figure>",
                "",
                "After.",
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_labelled_block_has_its_label_as_id_and_always_a_caption() {
        let dir = book("label");
        let page = "/// cast\n    recording: docs/casts/w.cast\n    transcript: docs/casts/w.txt\n    label: cast:watch\n///";
        let out = expand(lines(page), &dir, "docs", "index.md", None).unwrap();
        assert!(
            out[0]
                .starts_with("<figure class=\"vz-figure vz-cast\" id=\"cast:watch\" data-vz-cast=")
        );
        assert_eq!(
            out[out.len() - 2],
            "<figcaption markdown=\"span\"></figcaption>"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_recordings_url_is_relative_to_the_page() {
        let dir = book("url");
        let src = |page: &str, url: Option<&str>| {
            let out = expand(lines(PAGE), &dir, "./docs/", page, url).unwrap();
            let at = out[2].find("data-vz-cast=\"").unwrap() + 14;
            out[2][at..at + out[2][at..].find('"').unwrap()].to_owned()
        };
        assert_eq!(src("index.md", None), "casts/w.cast");
        assert_eq!(src("guide/index.md", None), "../casts/w.cast");
        assert_eq!(src("power.md", None), "../casts/w.cast");
        assert_eq!(
            src("guide/power.md", Some("guide/power.html")),
            "../casts/w.cast"
        );
        assert_eq!(
            src("guide/power.md", Some("/guide/power/")),
            "../../casts/w.cast"
        );
        assert_eq!(src("index.md", Some("")), "casts/w.cast");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_without_blocks_is_unchanged_and_a_caption_is_optional() {
        let dir = book("plain");
        let plain = lines("# Plain\n\n```text\n/// cast\n```\n");
        assert_eq!(
            expand(plain.clone(), &dir, "docs", "a.md", None).unwrap(),
            plain
        );
        let bare =
            "/// cast\n    recording: docs/casts/w.cast\n    transcript: docs/casts/w.txt\n///";
        let out = expand(lines(bare), &dir, "docs", "a.md", None).unwrap();
        assert_eq!(out.last().map(String::as_str), Some("</figure>"));
        assert!(!out.iter().any(|l| l.contains("figcaption")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_or_unfit_file_fails_as_vz_check_says() {
        let dir = book("missing");
        let page = |recording: &str, transcript: &str| {
            format!("x\n/// cast\n    recording: {recording}\n    transcript: {transcript}\n///\n")
        };
        std::fs::write(dir.join("docs/casts/blank.txt"), " \n").unwrap();
        std::fs::write(dir.join("docs/casts/text.cast"), "hello\n").unwrap();
        std::fs::write(
            dir.join("docs/casts/progress.txt"),
            "$ pw flash\n\x1b[1A\x1b[32mdone\x1b[0m\n",
        )
        .unwrap();
        let cases = [
            (
                page("docs/casts/gone.cast", "docs/casts/w.txt"),
                "a.md: line 2: the recording `docs/casts/gone.cast`: no such file",
            ),
            (
                page("docs/casts/w.cast", "docs/casts/gone.txt"),
                "a.md: line 2: the transcript `docs/casts/gone.txt`: no such file",
            ),
            (
                page("docs/casts/w.cast", "docs/casts/blank.txt"),
                "a.md: line 2: the transcript `docs/casts/blank.txt`: empty",
            ),
            (
                page("w.cast", "docs/casts/w.txt"),
                "a.md: line 2: the recording `w.cast`: outside the docs folder, so the site does not serve it",
            ),
            (
                page("docs/casts/text.cast", "docs/casts/w.txt"),
                "a.md: line 2: the recording `docs/casts/text.cast`: its first line is no JSON object: expected value at line 1 column 1",
            ),
            (
                page("docs/casts/w.cast", "docs/casts/progress.txt"),
                "a.md: line 2: the transcript `docs/casts/progress.txt`: line 2, column 1: `ESC[1A`: no colour or style: a page shows only SGR sequences (`ESC[...m`)",
            ),
            (
                "/// cast\n".to_owned(),
                "a.md: line 1: `/// cast` has no closing `///`",
            ),
        ];
        for (text, message) in cases {
            let e = expand(lines(&text), &dir, "docs", "a.md", None).unwrap_err();
            assert_eq!(e.to_string(), message);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
