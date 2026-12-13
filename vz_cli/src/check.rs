//! `vz check`: the book's frame against its `book_checks.toml` ([`vz_core::frame`]): the nav in level order, a
//! level on every page, no page twice, no bare `rust` fence beyond the waived counts, no stale generated output,
//! figures that follow the page's scheme (inlined, classes only, labelled) unless waived, the layout rules of every
//! inlined figure ([`vz_figures`], measured in the book's font) unless waived, board diagram blocks that draw
//! ([`crate::boards`]) and keep the same layout rules, terminal recordings whose recording and transcript are
//! there, numbered figures, tables and recordings with labels unique in the book and references to labels that
//! exist, and the numbers and boards extensions on when a page uses them; `extra.vz_social` and
//! `extra.vz_comments` settings that cannot work; a feature in use whose stylesheet or script `extra_css` or
//! `extra_javascript` does not list. With `--links`, the built site's links too ([`crate::links`]).
//! Pages are read from the docs folder, so a book that copies pages from other repositories assembles them first;
//! a page its sources file lists is a copy, and one of a source the book does not pin (`pinned = false`) may hold
//! fewer bare fences than waived.

use crate::book::{self, Book};
use crate::registry::Registered;
use crate::written::{Did, Written, report};
use clap::{ArgMatches, Command, FromArgMatches};
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use vc_ui::{Exit, Paint};
use vz_core::casts;
use vz_core::frame::{self, Checks, ChecksError, Files, Nav, NavError, Page, Problem};
use vz_core::numbers;
use vz_core::sources::{Sources, SourcesError};
use vz_refs::read::FileError;

/// Files under the docs folder's generated folder at most
const GENERATED_FILES_MAX: usize = 16_384;

#[derive(clap::Args)]
struct Args {
    /// The project whose zensical.toml, frame file and pages are read
    #[arg(long, default_value = ".", value_hint = clap::ValueHint::DirPath)]
    root: PathBuf,
    /// Also check the built site (`site_dir`): every internal link, image and #anchor must resolve, a
    /// root-absolute one under the path of `site_url`. Run it after the build.
    #[arg(long)]
    links: bool,
    /// With --links, also fetch every outside link; those that answered are remembered for a week in
    /// target/vz/links.json
    #[arg(long, requires = "links")]
    external: bool,
}

pub(crate) fn command() -> Command {
    <Args as clap::Args>::augment_args(
        Command::new("check")
            .about("Check the book's frame: nav level order, levels, bare rust fences, generated files, figures and their layout, board diagrams, recordings, numbered items; --links: the built site's links")
            .display_order(45),
    )
    .after_help(
        "Examples:\n  vz check\n  vz check --root ../book\n  vz build && vz check --links\n  vz check --links --external",
    )
}

/// Why `vz check` cannot run, or that it found problems
#[derive(Debug)]
enum CheckError {
    /// `zensical.toml` does not read
    Book(book::ReadError),
    /// The frame file does not read
    Checks(FileError<ChecksError>),
    /// The book names no nav
    NoNav,
    /// The nav cannot be read in click order
    Nav(NavError),
    /// The kit's extension settings do not read
    Settings(vz_core::ext::SettingsError),
    /// The sources file does not read
    Sources(FileError<SourcesError>),
    /// The generated folder cannot be listed
    Generated {
        /// The folder
        dir: PathBuf,
        /// Why
        source: std::io::Error,
    },
    /// More than [`GENERATED_FILES_MAX`] generated files
    TooManyGenerated,
    /// The frame has problems, printed above
    Problems {
        /// How many
        count: usize,
    },
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Book(e) => write!(f, "{e}"),
            Self::Checks(e) => write!(f, "{e}"),
            Self::NoNav => write!(f, "{} names no nav: nothing to check", book::FILE),
            Self::Nav(e) => write!(f, "{}: {e}", book::FILE),
            Self::Settings(e) => write!(f, "{}: {e}", book::FILE),
            Self::Sources(e) => write!(f, "{e}"),
            Self::Generated { dir, .. } => write!(f, "listing {}", dir.display()),
            Self::TooManyGenerated => write!(
                f,
                "more than {GENERATED_FILES_MAX} files under the generated folder"
            ),
            Self::Problems { count } => write!(f, "{count} problems in the book"),
        }
    }
}

impl Error for CheckError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Book(e) => Some(e),
            Self::Checks(e) => Some(e),
            Self::Nav(e) => Some(e),
            Self::Settings(e) => Some(e),
            Self::Sources(e) => Some(e),
            Self::Generated { source, .. } => Some(source),
            Self::NoNav | Self::TooManyGenerated | Self::Problems { .. } => None,
        }
    }
}

pub(crate) fn run(matches: &ArgMatches) -> Result<Exit, Box<dyn Error>> {
    let args = Args::from_arg_matches(matches)?;
    let (checked, problems, mut extra) = check(&args.root)?;
    let layout_checked = checked.1;
    let checked = checked.0;
    let book = Book::read(&args.root).map_err(CheckError::Book)?;
    extra.extend(crate::social::problems(&book));
    extra.extend(crate::comments::problems(&book));
    extra.extend(crate::listed::problems(&book));
    let mut warnings = Vec::new();
    let mut links_checked = None;
    if args.links {
        let found = crate::links::check(&book, args.external, since_epoch(), &show_progress)?;
        extra.extend(found.problems);
        warnings = found.warnings;
        links_checked = Some(found.checked);
    }
    print_warnings(Paint::stdout(), &warnings);
    if !problems.is_empty() || !extra.is_empty() {
        print_problems(Paint::stdout(), &problems, &extra);
        return Err(Box::new(CheckError::Problems {
            count: problems.len() + extra.len(),
        }));
    }
    report(Paint::stdout(), &checked);
    report(Paint::stdout(), &layout_checked);
    if let Some(links) = &links_checked {
        report(Paint::stdout(), links);
    }
    Ok(Exit::SUCCESS)
}

/// What `vz check` checked, for the report: the frame file and the figures' layout
type CheckedFiles = (Written, Written);

/// Checks the frame of the book at `root`: what was checked, for the report, every problem found, and the layout
/// problems of its figures with the board blocks that cannot be drawn and the pages that use the boards or the
/// numbers extension while it is off
fn check(root: &Path) -> Result<(CheckedFiles, Vec<Problem>, Vec<String>), CheckError> {
    let book = Book::read(root).map_err(CheckError::Book)?;
    let path = root.join(frame::FILE);
    let checks =
        vz_refs::read::format(&path, frame::FILE, Checks::parse).map_err(CheckError::Checks)?;
    if book.nav.is_empty() {
        return Err(CheckError::NoNav);
    }
    let nav = Nav::from_toml(&book.nav).map_err(CheckError::Nav)?;
    let settings = book.settings().map_err(CheckError::Settings)?;
    let sources = sources(root, settings.code_refs)?;
    let mut generated = generated(&book)?;
    let mut files = BookFiles {
        docs: docs_folder(&book).to_owned(),
        book: &book,
        sources: sources.as_ref(),
    };
    let boards = crate::boards::find(&book, &nav, settings.boards.as_ref(), &mut files);
    // a generated snapshot a block draws is in use, though no page includes it
    generated.retain(|file| !boards.files.contains(file));
    let found = frame::check(&checks, &nav, &mut files, &generated);
    let mut figures = found.inlined;
    figures.extend(boards.drawn);
    let layout = vz_figures::check_book(&figures, &book.fonts(), &checks.figure_layout_waivers);
    let mut extra = boards.problems;
    extra.extend(layout.problems.iter().map(ToString::to_string));
    if !book.has_extension(numbers::EXTENSION) {
        extra.extend(unnumbered(&nav, &mut files));
    }
    let layout_checked = Written {
        did: Did::Checked,
        path: path.clone(),
        what: layout_summary(&layout, book.fonts().family()),
    };
    let checked = Written {
        did: Did::Checked,
        path,
        what: format!(
            "{} pages in {} parts and {} shelves",
            nav.pages.len(),
            checks.part.len(),
            checks.outside.len()
        ),
    };
    Ok(((checked, layout_checked), found.problems, extra))
}

/// The report line of the layout check: figures, the font, what was waived and what no rule saw
fn layout_summary(layout: &vz_figures::Report, family: &str) -> String {
    let mut parts = vec![format!(
        "the layout of {} figures, measured in {family}",
        layout.figures
    )];
    if layout.waived > 0 {
        parts.push(format!("{} findings waived", layout.waived));
    }
    if layout.unmeasured > 0 {
        parts.push(format!("{} elements not measured", layout.unmeasured));
    }
    parts.join(", ")
}

/// The pages that label an item or refer to one, one line each; for a book without the numbers extension, whose
/// captions then go without numbers and whose references stay as written
fn unnumbered(nav: &Nav, files: &mut BookFiles<'_>) -> Vec<String> {
    nav.pages
        .iter()
        .filter(|p| {
            files
                .page(&p.page)
                .ok()
                .flatten()
                .is_some_and(|page| numbers::uses_numbers(&page.text))
        })
        .map(|p| {
            format!(
                "{}: numbers a figure, table or recording, or refers to one, but \"{}\" is not in markdown_extensions",
                p.page,
                numbers::EXTENSION
            )
        })
        .collect()
}

/// The sources file the code link extension names, when it does
fn sources(
    root: &Path,
    code_refs: Option<vz_core::ext::CodeRefsSettings>,
) -> Result<Option<Sources>, CheckError> {
    let Some(file) = code_refs.and_then(|c| c.sources) else {
        return Ok(None);
    };
    vz_refs::sources::read(&root.join(&file), &file)
        .map(Some)
        .map_err(CheckError::Sources)
}

/// The book's pages and figures, read from the disk
struct BookFiles<'a> {
    /// The docs folder from the project root
    docs: String,
    book: &'a Book,
    sources: Option<&'a Sources>,
}

impl Files for BookFiles<'_> {
    fn docs(&self) -> &str {
        &self.docs
    }

    fn page(&mut self, page: &str) -> Result<Option<Page>, String> {
        Ok(
            vz_refs::read::optional(&self.book.docs(page))?.map(|text| Page {
                text,
                unpinned: self
                    .sources
                    .and_then(|s| s.source_of(page))
                    .is_some_and(|source| !source.pinned),
            }),
        )
    }

    fn file(&mut self, path: &str) -> Result<Option<String>, String> {
        vz_refs::read::optional(&self.book.root.join(path))
    }

    fn first_line(&mut self, path: &str) -> Result<Option<String>, String> {
        first_line(&self.book.root.join(path))
    }
}

/// A file's first line without its newline, bounded by [`casts::HEADER_BYTES_MAX`]: `Ok(None)` when it is not there
fn first_line(path: &Path) -> Result<Option<String>, String> {
    match vz_refs::read::first_line(path, casts::HEADER_BYTES_MAX as u64) {
        Ok(line) => Ok(Some(line)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// The docs folder as pages name files from the project root: `docs`, without `./` or a trailing `/`
fn docs_folder(book: &Book) -> &str {
    book.docs_dir.trim_start_matches("./").trim_end_matches('/')
}

/// The files under the docs folder's generated folder, as a page includes them: from the project root, `/`
/// separators, sorted; none when there is no such folder
fn generated(book: &Book) -> Result<Vec<String>, CheckError> {
    let top = format!("{}/{}", docs_folder(book), frame::GENERATED_DIR);
    let mut files = Vec::new();
    let mut dirs = vec![top];
    while let Some(dir) = dirs.pop() {
        let path = book.root.join(&dir);
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => return Err(CheckError::Generated { dir: path, source }),
        };
        for entry in entries {
            let err = |source| CheckError::Generated {
                dir: path.clone(),
                source,
            };
            let entry = entry.map_err(err)?;
            let rel = format!("{dir}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().map_err(err)?.is_dir() {
                dirs.push(rel);
            } else {
                files.push(rel);
            }
            if files.len() + dirs.len() > GENERATED_FILES_MAX {
                return Err(CheckError::TooManyGenerated);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// The time now since the Unix epoch; a clock set before it reads as the epoch, so nothing cached is fresh
fn since_epoch() -> std::time::Duration {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
}

/// The count of outside links fetched, on one line of stderr rewritten in place; nothing when stderr is no terminal
#[expect(
    clippy::print_stderr,
    reason = "progress is the command's own output, printed in this one place"
)]
fn show_progress(done: usize, total: usize) {
    use std::io::IsTerminal;
    if std::io::stderr().is_terminal() {
        let end = if done == total { "\n" } else { "" };
        // spirit-level: allow(print-in-library) vz_cli carries the vz binary's whole logic (AGENTS.md section 5)
        eprint!("\rfetched {done} of {total} outside links{end}");
    }
}

/// Prints each warning on its own line
#[expect(
    clippy::print_stdout,
    reason = "the warnings are the command's own report, printed in this one place"
)]
fn print_warnings(paint: Paint, warnings: &[String]) {
    let word = paint.warn("warning");
    for w in warnings {
        // spirit-level: allow(print-in-library) vz_cli carries the vz binary's whole logic (AGENTS.md section 5)
        println!("{word} {w}");
    }
}

/// Prints each problem on its own line; the one place `vz check` prints them
#[expect(
    clippy::print_stdout,
    reason = "the problems are the command's own report, printed in this one place"
)]
fn print_problems(paint: Paint, problems: &[Problem], extra: &[String]) {
    let word = paint.err("problem");
    for p in extra {
        // spirit-level: allow(print-in-library) as below
        println!("{word} {p}");
    }
    for p in problems {
        // spirit-level: allow(print-in-library) vz_cli carries the vz binary's whole logic (AGENTS.md section 5);
        // this is a command's own report, printed in this one place
        println!("{word} {p}");
    }
}

inventory::submit! { Registered { command, run } }

#[cfg(test)]
mod tests {
    use super::*;

    fn book(name: &str, nav: &str, docs_dir: Option<&str>) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vz_cli_check_test_{}_{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let docs = docs_dir.unwrap_or("docs");
        std::fs::create_dir_all(dir.join(docs)).unwrap();
        let docs_line = docs_dir.map_or(String::new(), |d| format!("docs_dir = \"{d}\"\n"));
        std::fs::write(
            dir.join("zensical.toml"),
            format!("[project]\n{docs_line}nav = {nav}\n"),
        )
        .unwrap();
        std::fs::write(
            dir.join(frame::FILE),
            "outside = []\n[[part]]\ntitle = \"Basic\"\nlevel = \"basic\"\n",
        )
        .unwrap();
        dir
    }

    fn page(dir: &Path, docs: &str, name: &str, body: &str) {
        let path = dir.join(docs).join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("---\nlevel: basic\n---\n\n{body}")).unwrap();
    }

    #[test]
    fn generated_files_are_named_from_the_root_under_the_docs_folder() {
        let dir = book("generated", r#"[{ "Basic" = ["a.md"] }]"#, Some("./pages/"));
        page(
            &dir,
            "pages",
            "a.md",
            "--8<-- \"pages/generated/x/used.txt\"\n",
        );
        std::fs::create_dir_all(dir.join("pages/generated/x")).unwrap();
        std::fs::write(dir.join("pages/generated/x/used.txt"), "1\n").unwrap();
        std::fs::write(dir.join("pages/generated/orphan.txt"), "2\n").unwrap();
        let (_, problems, _) = check(&dir).unwrap();
        assert_eq!(
            problems.iter().map(Problem::to_string).collect::<Vec<_>>(),
            ["pages/generated/orphan.txt: no page in the nav includes it"]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_copy_of_an_unpinned_source_may_hold_fewer_fences_than_waived() {
        let dir = book("copied", r#"[{ "Basic" = ["lib/a.md"] }]"#, None);
        let zensical = std::fs::read_to_string(dir.join("zensical.toml")).unwrap();
        std::fs::write(
            dir.join("zensical.toml"),
            format!("{zensical}[project.markdown_extensions]\n\"vhrd_zensical.code_refs\" = {{ sources = \"sources.toml\" }}\n"),
        )
        .unwrap();
        std::fs::write(
            dir.join("sources.toml"),
            "format = 1\n[[source]]\nname = \"lib\"\nroot = \"../lib\"\nrepository = \"https://github.com/o/lib\"\ncommit = \"0123456789abcdef0123456789abcdef01234567\"\npages = [\"lib/a.md\"]\n",
        )
        .unwrap();
        std::fs::write(
            dir.join(frame::FILE),
            "outside = []\n[[part]]\ntitle = \"Basic\"\nlevel = \"basic\"\n[bare_fences]\n\"lib/a.md\" = 3\n",
        )
        .unwrap();
        page(&dir, "docs", "lib/a.md", "```rust\nfn a() {}\n```\n");
        let (checked, problems, _) = check(&dir).unwrap();
        assert_eq!(problems, []);
        assert_eq!(checked.0.what, "1 pages in 1 parts and 0 shelves");
        let sources = std::fs::read_to_string(dir.join("sources.toml")).unwrap();
        std::fs::write(
            dir.join("sources.toml"),
            format!("{sources}pinned = true\n"),
        )
        .unwrap();
        let (_, problems, _) = check(&dir).unwrap();
        assert_eq!(
            problems.iter().map(Problem::to_string).collect::<Vec<_>>(),
            ["lib/a.md: 1 bare `rust` fences, 3 waived: lower its count in book_checks.toml to 1"]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn figures_are_read_from_the_root_and_an_image_fails() {
        let dir = book(
            "figures",
            r#"[{ "Basic" = ["a.md", "sub/b.md"] }]"#,
            Some("./pages/"),
        );
        page(&dir, "pages", "a.md", "--8<-- \"pages/figures/ok.svg\"\n");
        page(
            &dir,
            "pages",
            "sub/b.md",
            "![Old](../assets/old.svg) ![Logo](/assets/logo.svg)\n",
        );
        std::fs::create_dir_all(dir.join("pages/figures")).unwrap();
        std::fs::create_dir_all(dir.join("pages/assets")).unwrap();
        let ok = "<svg class=\"vz-svg\" aria-label=\"A box\"><rect class=\"tint-blue\"/></svg>";
        std::fs::write(dir.join("pages/figures/ok.svg"), ok).unwrap();
        let old = "<svg><rect class=\"tint-blue\"/></svg>";
        std::fs::write(dir.join("pages/assets/old.svg"), old).unwrap();
        std::fs::write(
            dir.join("pages/assets/logo.svg"),
            "<svg><rect fill=\"red\"/></svg>",
        )
        .unwrap();
        std::fs::write(
            dir.join(frame::FILE),
            "outside = []\nlogos = [\"pages/assets/logo.svg\"]\n[[part]]\ntitle = \"Basic\"\nlevel = \"basic\"\n",
        )
        .unwrap();
        let (_, problems, _) = check(&dir).unwrap();
        assert_eq!(
            problems.iter().map(Problem::to_string).collect::<Vec<_>>(),
            [
                "pages/assets/old.svg (on sub/b.md): shown as an image; inline it with `--8<--` in a `<figure>`"
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_figure_with_overlapping_text_fails_until_waived_and_a_stale_waiver_fails() {
        let dir = book("layout", r#"[{ "Basic" = ["a.md"] }]"#, None);
        page(&dir, "docs", "a.md", "--8<-- \"docs/figures/f.svg\"\n");
        std::fs::create_dir_all(dir.join("docs/figures")).unwrap();
        let svg = concat!(
            "<svg class=\"vz-svg\" viewBox=\"0 0 300 100\" aria-label=\"Two labels\">\n",
            "<text x=\"20\" y=\"40\">first label</text>\n",
            "<text x=\"60\" y=\"46\">second label</text>\n</svg>"
        );
        std::fs::write(dir.join("docs/figures/f.svg"), svg).unwrap();
        let (checked, problems, extra) = check(&dir).unwrap();
        assert_eq!(problems, []);
        assert_eq!(extra.len(), 1, "{extra:?}");
        assert!(
            extra[0].starts_with("docs/figures/f.svg:2: text-overlap 'first label' / 'second label': over each other by"),
            "{extra:?}"
        );
        assert_eq!(checked.1.what, "the layout of 1 figures, measured in Inter");
        let waiver = |key: &str| {
            format!(
                "outside = []\n[[part]]\ntitle = \"Basic\"\nlevel = \"basic\"\n[figure_layout_waivers]\n\"{key}\" = \"set so on purpose\"\n"
            )
        };
        std::fs::write(
            dir.join(frame::FILE),
            waiver("docs/figures/f.svg: text-overlap 'first label' / 'second label'"),
        )
        .unwrap();
        let (checked, _, extra) = check(&dir).unwrap();
        assert_eq!(extra, Vec::<String>::new());
        assert_eq!(
            checked.1.what,
            "the layout of 1 figures, measured in Inter, 1 findings waived"
        );
        std::fs::write(
            dir.join(frame::FILE),
            waiver("docs/figures/gone.svg: crowded 'x' / rect at 0,0"),
        )
        .unwrap();
        let (_, _, extra) = check(&dir).unwrap();
        assert_eq!(extra.len(), 2, "{extra:?}");
        assert_eq!(
            extra[1],
            "book_checks.toml: [figure_layout_waivers] names `docs/figures/gone.svg: crowded 'x' / rect at 0,0`, which no figure has; drop its line"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_recording_is_read_from_the_root_by_its_first_line() {
        let dir = book("casts", r#"[{ "Basic" = ["a.md"] }]"#, None);
        page(
            &dir,
            "docs",
            "a.md",
            "/// cast | A run\n    recording: docs/generated/w.cast\n    transcript: docs/generated/w.txt\n///\n",
        );
        std::fs::create_dir_all(dir.join("docs/generated")).unwrap();
        let long_event = format!(
            "[0.5, \"o\", \"{}\"]\n",
            "x".repeat(casts::HEADER_BYTES_MAX * 2)
        );
        std::fs::write(
            dir.join("docs/generated/w.cast"),
            format!("{{\"version\": 2, \"width\": 80, \"height\": 24}}\n{long_event}"),
        )
        .unwrap();
        std::fs::write(dir.join("docs/generated/w.txt"), "$ x\n").unwrap();
        let (_, problems, _) = check(&dir).unwrap();
        assert_eq!(problems, []);
        std::fs::write(dir.join("docs/generated/w.cast"), long_event).unwrap();
        std::fs::remove_file(dir.join("docs/generated/w.txt")).unwrap();
        let (_, problems, _) = check(&dir).unwrap();
        assert_eq!(
            problems.iter().map(Problem::to_string).collect::<Vec<_>>(),
            [
                "a.md: line 5: the recording `docs/generated/w.cast`: its first line is over 4096 bytes: no asciicast header",
                "a.md: line 5: the transcript `docs/generated/w.txt`: no such file",
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_book_without_a_nav_or_frame_file_is_an_error() {
        let dir = book("nonav", "[]", None);
        assert!(matches!(check(&dir), Err(CheckError::NoNav)));
        std::fs::remove_file(dir.join(frame::FILE)).unwrap();
        let e = check(&dir).unwrap_err().to_string();
        assert!(e.starts_with("book_checks.toml: "), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
