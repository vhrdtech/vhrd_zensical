//! A page's board blocks drawn from files the test holds in memory

use std::collections::BTreeMap;
use vz_core::font_metrics::BookFont;
use vz_diagram::page::{Boards, name, own_faults};
use vz_diagram::{Fault, Figure};

const FOLDER: &str = "docs/figures";

/// The demo board's files, by path from the project root
fn files() -> BTreeMap<String, String> {
    [
        (
            "docs/figures/demo.diagram.toml",
            crate::DEMO_DIAGRAM.to_owned(),
        ),
        ("docs/figures/demo.board.toml", crate::demo().to_toml()),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text))
    .collect()
}

/// The page's lines with its blocks drawn, or the problem's text
fn expand(files: &BTreeMap<String, String>, page: &str) -> Result<Vec<String>, String> {
    let font = BookFont::new(None);
    let mut read = |path: &str| Ok(files.get(path).cloned());
    Boards::new(FOLDER, &font, &mut read)
        .expand(page.lines().map(str::to_owned).collect(), "guide/power.md")
        .map_err(|e| e.to_string())
}

#[test]
fn a_block_becomes_a_figure_of_its_view_with_caption_and_label() {
    let page = "# Power\n\n/// board | demo\n    view: power\n    caption: The `VBUS` path.\n    label: fig:vbus\n///\n\nAfter.";
    let out = expand(&files(), page).unwrap();
    assert_eq!(
        out[..4],
        [
            "# Power",
            "",
            "<figure class=\"vz-figure\" id=\"fig:vbus\" markdown=\"1\">",
            "<div markdown=\"0\">",
        ]
    );
    assert_eq!(
        out[out.len() - 5..],
        [
            "</div>",
            "<figcaption markdown=\"span\">The `VBUS` path.</figcaption>",
            "</figure>",
            "",
            "After.",
        ]
    );
    let svg = out[4..out.len() - 5].join("\n") + "\n";
    let drawn = crate::draw(&crate::demo(), crate::DEMO_DIAGRAM, Some("power")).unwrap();
    assert_eq!(
        svg,
        drawn.svg.replace("A board", "board demo, view power"),
        "the figure is the renderer's, titled by what it shows"
    );
}

#[test]
fn the_blocks_lists_apply_on_top_of_the_view() {
    let svg = |options: &str| {
        expand(&files(), &format!("/// board | demo\n{options}///"))
            .unwrap()
            .join("\n")
    };
    let plain = svg("    view: top\n");
    assert!(plain.contains(">USB-C<") && !plain.contains("class=\"dim\""));
    assert!(!plain.contains("figcaption"), "no caption, no figcaption");
    assert!(!svg("    view: top\n    hide: J1\n").contains(">USB-C<"));
    assert!(svg("    view: top\n    dim: usb\n").contains("class=\"dim\""));
    assert!(svg("    view: top\n    highlight: U2\n").contains("accent-line"));
    let only = svg("    view: top\n    show: U1\n");
    assert!(only.contains(">Microcontroller<") && !only.contains(">USB-C<"));
}

#[test]
fn a_page_without_blocks_is_unchanged_and_reads_nothing() {
    let page = "# Plain\n\n```text\n/// board | demo\n```";
    let font = BookFont::new(None);
    let mut read = |path: &str| -> Result<Option<String>, String> { panic!("{path} read") };
    let lines: Vec<String> = page.lines().map(str::to_owned).collect();
    let out = Boards::new(FOLDER, &font, &mut read)
        .expand(lines.clone(), "a.md")
        .unwrap();
    assert_eq!(out, lines);
}

#[test]
fn an_unknown_diagram_view_or_element_fails_with_its_page_and_line() {
    let cases = [
        (
            "\n/// board | gone\n///",
            "guide/power.md: line 2: `docs/figures/gone.diagram.toml`: no such file",
        ),
        (
            "/// board | demo\n    view: gone\n///",
            "guide/power.md: line 1: the diagram declares no view \"gone\"",
        ),
        (
            "/// board | demo\n    highlight: Q9\n///",
            "guide/power.md: line 1: the block: \"Q9\" names no element, group, set (connectors, rooms, blocks) or footprint of the board",
        ),
        (
            "/// board | demo\n    view: top\n    highlight: J2, connectors\n///",
            "guide/power.md: line 1: J2 on a side of the board the view does not draw",
        ),
        (
            "/// board | demo\n    zoom: 2\n///",
            "guide/power.md: line 2: ",
        ),
    ];
    for (page, message) in cases {
        let e = expand(&files(), page).unwrap_err();
        assert!(e.starts_with(message), "{e}");
    }
}

#[test]
fn a_set_reaches_over_to_the_side_a_view_leaves_out() {
    let page = "/// board | demo\n    view: top\n    highlight: connectors\n///";
    expand(&files(), page).unwrap();
}

#[test]
fn a_refused_file_is_named_with_why() {
    let diagram = "docs/figures/demo.diagram.toml";
    let case = |path: &str, text: Option<&str>| {
        let mut files = files();
        match text {
            Some(text) => files.insert(path.to_owned(), text.to_owned()),
            None => files.remove(path),
        };
        expand(&files, "/// board | demo\n///").unwrap_err()
    };
    assert_eq!(
        case("docs/figures/demo.board.toml", None),
        "guide/power.md: line 1: `docs/figures/demo.board.toml`: no such file"
    );
    for path in [diagram, "docs/figures/demo.board.toml"] {
        let e = case(path, Some("x"));
        assert!(
            e.starts_with(&format!("guide/power.md: line 1: `{path}`: ")),
            "{e}"
        );
    }
    let e = case(
        diagram,
        Some("format = 1\nboard = \"demo.board.toml\"\n[elements]\nQ9 = { label = \"Switch\" }\n"),
    );
    assert!(
        e.starts_with(&format!(
            "guide/power.md: line 1: `{diagram}`: element \"Q9\": the board has no footprint"
        )),
        "{e}"
    );
}

#[test]
fn each_file_is_read_once_and_every_block_is_drawn() {
    let files = files();
    let mut reads = Vec::new();
    let font = BookFont::new(None);
    let mut read = |path: &str| {
        reads.push(path.to_owned());
        Ok(files.get(path).cloned())
    };
    let mut boards = Boards::new("./docs/figures/", &font, &mut read);
    let page = "/// board | demo\n    view: top\n///\n\n/// board | demo\n    view: gone\n///\n\n/// board | demo\n///";
    let drawn = boards.draw("a.md", page).unwrap();
    let names: Vec<(String, bool)> = drawn
        .iter()
        .map(|(block, figure)| (name(block), figure.is_ok()))
        .collect();
    assert_eq!(
        names,
        [
            ("board demo, view top".to_owned(), true),
            ("board demo, view gone".to_owned(), false),
            ("board demo".to_owned(), true),
        ]
    );
    let expected = [
        "docs/figures/demo.diagram.toml",
        "docs/figures/demo.board.toml",
    ];
    assert_eq!(boards.files(), expected);
    assert_eq!(reads, expected);
}

#[test]
fn a_figures_own_faults_are_those_no_book_rule_finds() {
    let fault = |rule, what: &str| Fault {
        rule,
        what: what.to_owned(),
    };
    let figure = Figure {
        faults: vec![
            fault("text-overlap", "'a' and 'b'"),
            fault("text-on-part", "'a'"),
        ],
        ..crate::draw(&crate::tiny(), crate::TINY_DIAGRAM, None).unwrap()
    };
    assert_eq!(own_faults(&figure), ["text-on-part 'a'"]);
}
