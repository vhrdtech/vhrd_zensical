//! The `vz` binary as a person runs it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// `vz` with the outer cargo's `CARGO_*` variables removed, so it sees the environment a person's shell gives
fn vz() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_vz"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("CARGO_") {
            cmd.env_remove(key);
        }
    }
    cmd
}

#[test]
fn version_names_the_cargo_version() {
    let out = vz().arg("--version").output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.starts_with(&format!("vz {} (", env!("CARGO_PKG_VERSION"))),
        "{stdout}"
    );
}

#[test]
fn no_command_prints_help_and_fails() {
    let out = vz().arg("--color").arg("never").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr).unwrap().contains("Usage: vz"));
}

#[test]
fn completion_registers_for_each_shell() {
    for shell in ["bash", "zsh", "fish"] {
        let out = vz().env("COMPLETE", shell).output().unwrap();
        assert!(out.status.success(), "{shell}");
        assert!(!out.stdout.is_empty(), "{shell}: no registration");
    }
}

/// A scratch book: `book_checks.toml` with a basic and an advanced part and a Reference shelf, a nav of
/// `nav` (a TOML array) and the pages `pages` (name, level, body)
fn frame_book(name: &str, nav: &str, waived: &str, pages: &[(&str, &str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vz_cli_it_check_{}_{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("docs")).expect("the scratch docs folder is writable");
    std::fs::write(
        dir.join("zensical.toml"),
        format!("[project]\nsite_name = \"t\"\nnav = {nav}\n"),
    )
    .expect("the scratch book is writable");
    std::fs::write(
        dir.join("book_checks.toml"),
        format!(
            "outside = [\"Reference\"]\n\n[[part]]\ntitle = \"Basic\"\nlevel = \"basic\"\n\n[[part]]\ntitle = \"Advanced\"\nlevel = \"advanced\"\n{waived}"
        ),
    )
    .expect("the scratch book is writable");
    for (page, level, body) in pages {
        std::fs::write(
            dir.join("docs").join(page),
            format!("---\nlevel: {level}\n---\n\n# Page\n\n{body}"),
        )
        .expect("the scratch page is writable");
    }
    dir
}

/// Runs `vz check` on `dir`: its exit code and stdout
fn vz_check(dir: &Path) -> (Option<i32>, String, String) {
    let out = vz()
        .args(["--color", "never", "check", "--root"])
        .arg(dir)
        .output()
        .expect("vz runs");
    (
        out.status.code(),
        String::from_utf8(out.stdout).expect("stdout is UTF-8"),
        String::from_utf8(out.stderr).expect("stderr is UTF-8"),
    )
}

const PAGES: [(&str, &str, &str); 3] = [
    ("a.md", "basic", ""),
    ("b.md", "advanced", ""),
    (
        "c.md",
        "basic",
        "```rust\n--8<-- \"src/lib.rs:part\"\n```\n",
    ),
];

#[test]
fn check_passes_a_frame_in_order() {
    let dir = frame_book(
        "ok",
        r#"[{ "Basic" = ["a.md", "c.md"] }, { "Advanced" = ["b.md"] }, { "Reference" = [] }]"#,
        "",
        &PAGES,
    );
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(
        stdout.starts_with("checked ") && stdout.contains("(3 pages in 2 parts and 1 shelves)"),
        "{stdout}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_a_planted_step_down() {
    let dir = frame_book(
        "step_down",
        r#"[{ "Basic" = ["a.md"] }, { "Advanced" = ["b.md", "c.md"] }]"#,
        "",
        &PAGES,
    );
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert_eq!(
        stdout,
        "problem c.md: a basic page in part `Advanced`, whose pages are advanced\n\
         problem c.md: the nav steps down from advanced (b.md) to basic\n"
    );
    assert_eq!(stderr, "vz: 2 problems in the book\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_a_planted_bare_fence() {
    let fenced = ("c.md", "basic", "Text.\n\n```rust\nfn main() {}\n```\n");
    let dir = frame_book(
        "bare_fence",
        r#"[{ "Basic" = ["a.md", "c.md"] }, { "Advanced" = ["b.md"] }]"#,
        "",
        &[PAGES[0], PAGES[1], fenced],
    );
    let (code, stdout, _) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}");
    assert_eq!(
        stdout,
        "problem c.md: 1 `rust` fences not an include of a compiled source (`--8<-- \"path:section\"`), 0 waived in book_checks.toml; lines 9\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
    // the same fence, waived
    let dir = frame_book(
        "bare_fence_waived",
        r#"[{ "Basic" = ["a.md", "c.md"] }, { "Advanced" = ["b.md"] }]"#,
        "\n[bare_fences]\n\"c.md\" = 1\n",
        &[PAGES[0], PAGES[1], fenced],
    );
    assert_eq!(vz_check(&dir).0, Some(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_a_page_listed_twice() {
    let dir = frame_book(
        "twice",
        r#"[{ "Basic" = ["a.md", "c.md"] }, { "Advanced" = ["b.md"] }, { "Reference" = ["a.md"] }]"#,
        "",
        &PAGES,
    );
    let (code, stdout, _) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}");
    assert_eq!(stdout, "problem a.md: listed twice in the nav\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_an_unknown_label_and_numbers_without_the_extension() {
    let referring = ("a.md", "basic", "See [[fig:gone]].\n");
    let dir = frame_book(
        "numbers",
        r#"[{ "Basic" = ["a.md", "c.md"] }, { "Advanced" = ["b.md"] }]"#,
        "",
        &[referring, PAGES[1], PAGES[2]],
    );
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert_eq!(
        stdout,
        "problem a.md: numbers a figure, table or recording, or refers to one, but \"vhrd_zensical.numbers\" is not in markdown_extensions\n\
         problem a.md:7: no figure, table or recording of the book is labelled `fig:gone`\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_without_a_frame_file_is_an_error() {
    let dir = frame_book("no_file", r#"[{ "Basic" = ["a.md"] }]"#, "", &PAGES);
    std::fs::remove_file(dir.join("book_checks.toml")).unwrap();
    let (code, _, stderr) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.starts_with("vz: book_checks.toml: "), "{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A book in order (`PAGES`) served under `/book/`, with the built site `site` (path, HTML) in `site/`
fn built_book(name: &str, site: &[(&str, &str)]) -> PathBuf {
    let dir = frame_book(
        name,
        r#"[{ "Basic" = ["a.md", "c.md"] }, { "Advanced" = ["b.md"] }]"#,
        "",
        &PAGES,
    );
    let config = std::fs::read_to_string(dir.join("zensical.toml")).expect("the book was written");
    std::fs::write(
        dir.join("zensical.toml"),
        config.replacen(
            "[project]\n",
            "[project]\nsite_url = \"https://example.org/book/\"\n",
            1,
        ),
    )
    .expect("the scratch book is writable");
    for (path, html) in site {
        let path = dir.join("site").join(path);
        std::fs::create_dir_all(path.parent().expect("a page has a folder"))
            .expect("the scratch site is writable");
        std::fs::write(path, html).expect("the scratch site is writable");
    }
    dir
}

fn vz_check_links(dir: &Path) -> (Option<i32>, String, String) {
    let out = vz()
        .args(["--color", "never", "check", "--links", "--root"])
        .arg(dir)
        .output()
        .expect("vz runs");
    (
        out.status.code(),
        String::from_utf8(out.stdout).expect("stdout is UTF-8"),
        String::from_utf8(out.stderr).expect("stderr is UTF-8"),
    )
}

const GLOSSARY_PAGE: (&str, &str) = (
    "glossary/index.html",
    "<h1 id=\"glossary\">Glossary</h1>\n<p id=\"term-plug\">plug</p>",
);

#[test]
fn check_links_names_each_broken_link_its_page_and_line() {
    let dir = built_book(
        "links_broken",
        &[
            ("index.html", "<a href=\"basic/power/\">Power</a>"),
            (
                "basic/power/index.html",
                "<p>A <a href=\"../../glossary/#term-plug\">plug</a>.</p>\n\
                 <p><a href=\"../usb/\">USB</a></p>\n\
                 <p><a href=\"../../glossary/#term-socket\">socket</a></p>\n\
                 <p><a href=\"/glossary/#term-plug\">plug</a></p>",
            ),
            GLOSSARY_PAGE,
        ],
    );
    let (code, stdout, stderr) = vz_check_links(&dir);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert_eq!(
        stdout,
        "problem basic/power/index.html:2: ../usb/: no file at `basic/usb/` in the site\n\
         problem basic/power/index.html:3: ../../glossary/#term-socket: `glossary/index.html` has no anchor `term-socket`\n\
         problem basic/power/index.html:4: /glossary/#term-plug: root-absolute, outside the path `/book/` the site is served under\n"
    );
    assert_eq!(stderr, "vz: 3 problems in the book\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_links_passes_a_site_whose_links_resolve() {
    let dir = built_book(
        "links_ok",
        &[
            (
                "index.html",
                "<a href=\"glossary/#term-plug\">plug</a><a href=\"/book/glossary/\">g</a>\
                 <a href=\"https://example.org/book/\">home</a><a href=\"https://docs.rs/x\">outside</a>",
            ),
            GLOSSARY_PAGE,
        ],
    );
    let (code, stdout, stderr) = vz_check_links(&dir);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("(2 pages, 3 internal links)"), "{stdout}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_links_without_a_built_site_says_to_build_first() {
    let dir = built_book("links_unbuilt", &[]);
    let (code, _, stderr) = vz_check_links(&dir);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("build the book first"), "{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_external_needs_links() {
    let out = vz()
        .args(["--color", "never", "check", "--external"])
        .output()
        .expect("vz runs");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn check_passes_a_coloured_transcript_and_fails_one_it_cannot_show() {
    let cast = "/// cast | A run\n    recording: docs/w.cast\n    transcript: docs/w.txt\n///\n";
    let dir = frame_book(
        "ansi",
        r#"[{ "Basic" = ["a.md"] }, { "Advanced" = ["b.md"] }]"#,
        "",
        &[("a.md", "basic", cast), ("b.md", "advanced", "")],
    );
    std::fs::write(
        dir.join("docs/w.cast"),
        "{\"version\": 2, \"width\": 80, \"height\": 24}\n[0.5, \"o\", \"\\u001b[32mok\\u001b[0m\"]\n",
    )
    .expect("the scratch book is writable");
    std::fs::write(
        dir.join("docs/w.txt"),
        "$ pw power watch\n\x1b[1m3V3\x1b[0m  \x1b[32m3.31 V\x1b[0m\n",
    )
    .expect("the scratch book is writable");
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(0), "{stdout}{stderr}");

    std::fs::write(
        dir.join("docs/w.txt"),
        "$ pw flash\n\x1b[38;2;255;0;0mfailed\x1b[0m\n",
    )
    .expect("the scratch book is writable");
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert_eq!(
        stdout,
        "problem a.md: line 7: the transcript `docs/w.txt`: line 2, column 1: `ESC[38;2;255;0;0m`: a 24-bit colour: a page shows the 16 terminal colours in its own code colours\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A `KiCad` 10 board of one rectangle, a 10k resistor, and a logo without a reference
fn rect_board(value: &str) -> String {
    format!(
        r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0")
  (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user) (35 "F.Fab" user))
  (setup (aux_axis_origin 100 50))
  (gr_rect (start 100 50) (end 140 80) (stroke (width 0.05) (type default)) (fill none) (layer "Edge.Cuts"))
  (footprint "Resistor_SMD:R_0603_1608Metric" (layer "F.Cu") (at 110 60)
    (property "Reference" "R1" (at 0 -1.4 0) (layer "F.SilkS"))
    (property "Value" "{value}" (at 0 1.4 0) (layer "F.Fab")))
  (footprint "Symbol:Logo" (layer "F.Cu") (at 135 78)
    (property "Reference" "REF**" (at 0 0 0) (layer "F.SilkS")))
)
"#
    )
}

/// Runs `vz board pull` with `args` in `dir`: its exit code, stdout and stderr
fn vz_board_pull(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = vz()
        .args(["--color", "never", "board", "pull"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("vz runs");
    (
        out.status.code(),
        String::from_utf8(out.stdout).expect("stdout is UTF-8"),
        String::from_utf8(out.stderr).expect("stderr is UTF-8"),
    )
}

#[test]
fn board_pull_writes_a_snapshot_and_check_compares_it_with_its_board() {
    let dir = std::env::temp_dir().join(format!("vz_cli_it_board_{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("hw")).expect("the scratch folder is writable");
    std::fs::create_dir_all(dir.join("docs")).expect("the scratch folder is writable");
    std::fs::write(dir.join("hw/demo.kicad_pcb"), rect_board("10k"))
        .expect("the scratch board is writable");
    let to = "docs/demo.board.toml";

    let (code, stdout, stderr) = vz_board_pull(&dir, &["hw/demo.kicad_pcb", "--to", to]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("note footprint \"REF**\" left out: its reference is no name\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("docs/demo.board.toml (1 footprint, 0 regions, 0 holes, 1 KB)"),
        "{stdout}"
    );
    let text = std::fs::read_to_string(dir.join(to)).expect("the snapshot is written");
    assert!(
        text.starts_with("format = 1\nboard = \"../hw/demo.kicad_pcb\"\n"),
        "{text}"
    );
    assert!(text.contains("origin = [100.0, 50.0]\n"), "{text}");

    let (code, stdout, stderr) = vz_board_pull(&dir, &["hw/demo.kicad_pcb", "--to", to]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert_eq!(
        std::fs::read_to_string(dir.join(to)).unwrap(),
        text,
        "a second pull changes nothing"
    );

    let (code, stdout, stderr) = vz_board_pull(&dir, &["--check", "--to", to]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("unchanged"), "{stdout}");

    std::fs::write(dir.join("hw/demo.kicad_pcb"), rect_board("22k")).unwrap();
    let (code, stdout, stderr) = vz_board_pull(&dir, &["--check", "--to", to]);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("changed: pull it again"), "{stdout}");

    std::fs::remove_file(dir.join("hw/demo.kicad_pcb")).unwrap();
    let (code, stdout, stderr) = vz_board_pull(&dir, &["--check", "--to", to]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("is not here: not compared"), "{stdout}");

    let (code, stdout, stderr) = vz_board_pull(&dir, &["hw/demo.kicad_pcb", "--to", to]);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert!(stderr.contains("hw/demo.kicad_pcb"), "{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn usage_errors_list_the_choices() {
    let bin = Path::new(env!("CARGO_BIN_EXE_vz"));
    vc_test::missing_choices_listed(bin, &vz_cli::command());
}

/// A book whose first page is `page`, the boards extension on or not, with the core crate's fixture diagram `ok` and
/// a diagram `long` of the same board, whose one caption is too long for its leaders to keep apart
fn board_book(name: &str, extension: bool, waived: &str, page: &str) -> PathBuf {
    let dir = frame_book(
        name,
        r#"[{ "Basic" = ["a.md"] }, { "Advanced" = ["b.md"] }]"#,
        waived,
        &[("a.md", "basic", page), ("b.md", "advanced", "")],
    );
    let config = std::fs::read_to_string(dir.join("zensical.toml")).expect("the book was written");
    let on = if extension {
        "extra_css = [\"stylesheets/vz-figures.css\"]\n[project.markdown_extensions]\n\"vhrd_zensical.boards\" = {}\n\"vhrd_zensical.numbers\" = {}\n"
    } else {
        ""
    };
    std::fs::write(dir.join("zensical.toml"), config + on).expect("the scratch book is writable");
    let figures = dir.join("docs/figures");
    std::fs::create_dir_all(&figures).expect("the scratch book is writable");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vz_core/tests/fixtures/board");
    for file in ["ok.board.toml", "ok.diagram.toml"] {
        std::fs::copy(fixtures.join(file), figures.join(file)).expect("the fixture copies");
    }
    std::fs::write(
        figures.join("long.diagram.toml"),
        "format = 1\nboard = \"ok.board.toml\"\nsides = [\"front\"]\n\n[elements]\n\
         J1 = { label = \"USB-C receptacle for the computer that the board is programmed from and powered by\" }\n\
         hub = { block = \"USB Hub\", label = \"USB hub\" }\npower = { room = \"Power\" }\n",
    )
    .expect("the scratch book is writable");
    dir
}

#[test]
fn check_draws_board_blocks_and_counts_them_with_the_figures() {
    let page = "/// board | ok\n    view: back\n    caption: From below.\n    label: fig:back\n///\n\nSee [[fig:back]].\n\n/// board | ok\n///\n";
    let dir = board_book("boards_ok", true, "", page);
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("the layout of 2 figures"), "{stdout}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_a_board_blocks_unknown_diagram_view_and_element() {
    let page = "/// board | gone\n///\n\n/// board | ok\n    view: gone\n///\n\n/// board | ok\n    dim: Q9\n///\n";
    let dir = board_book("boards_unknown", true, "", page);
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    assert_eq!(
        stdout,
        "problem a.md: line 7: `docs/figures/gone.diagram.toml`: no such file\n\
         problem a.md: line 10: the diagram declares no view \"gone\"\n\
         problem a.md: line 14: the block: \"Q9\" names no element, group, set (connectors, rooms, blocks) or footprint of the board\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_a_view_that_breaks_a_layout_rule_until_waived() {
    let page = "/// board | long\n///\n";
    let dir = board_book("boards_layout", true, "", page);
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}{stderr}");
    let findings: Vec<&str> = stdout
        .lines()
        .map(|l| {
            l.strip_prefix("problem a.md:7: board long: leader-near ")
                .expect("every problem is the block's, by line and name")
        })
        .collect();
    assert!(!findings.is_empty(), "{stdout}");
    std::fs::remove_dir_all(&dir).unwrap();
    // the same findings, waived by the page, the drawing, the rule and the items
    let lines: String = findings
        .iter()
        .map(|finding| {
            let (items, _) = finding
                .rsplit_once(": ")
                .expect("a finding ends in its measure");
            [
                "\"a.md: board long: leader-near ",
                items,
                "\" = \"a test\"\n",
            ]
            .concat()
        })
        .collect();
    let waivers = format!("\n[figure_layout_waivers]\n{lines}");
    let dir = board_book("boards_waived", true, &waivers, page);
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_fails_a_board_block_while_the_extension_is_off() {
    let dir = board_book("boards_off", false, "", "/// board | ok\n///\n");
    let (code, stdout, _) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}");
    assert_eq!(
        stdout,
        "problem a.md: shows a board diagram, but \"vhrd_zensical.boards\" is not in markdown_extensions\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_takes_a_generated_snapshot_a_block_draws_as_used() {
    let dir = board_book(
        "boards_generated",
        true,
        "",
        "/// board | made\n    view: back\n///\n",
    );
    let figures = dir.join("docs/figures");
    let generated = dir.join("docs/generated");
    std::fs::create_dir_all(&generated).unwrap();
    std::fs::rename(
        figures.join("ok.board.toml"),
        generated.join("ok.board.toml"),
    )
    .unwrap();
    std::fs::rename(
        figures.join("ok.diagram.toml"),
        generated.join("made.diagram.toml"),
    )
    .unwrap();
    let config = std::fs::read_to_string(dir.join("zensical.toml")).unwrap();
    std::fs::write(
        dir.join("zensical.toml"),
        config.replace(
            "\"vhrd_zensical.boards\" = {}",
            "\"vhrd_zensical.boards\" = { folder = \"docs/generated\" }",
        ),
    )
    .unwrap();
    let (code, stdout, stderr) = vz_check(&dir);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    std::fs::write(generated.join("orphan.board.toml"), "").unwrap();
    let (code, stdout, _) = vz_check(&dir);
    assert_eq!(code, Some(1), "{stdout}");
    assert_eq!(
        stdout,
        "problem docs/generated/orphan.board.toml: no page in the nav includes it\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
