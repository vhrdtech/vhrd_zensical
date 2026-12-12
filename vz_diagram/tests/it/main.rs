//! Board views of synthetic boards drawn and compared with their golden SVGs (`tests/golden`); `VZ_BLESS=1`
//! writes the goldens anew.

mod boards;
mod extended;

use boards::{Part, Region, rect, snapshot};
use std::path::Path;
use vz_core::board::diagram::{Diagram, Lists};
use vz_core::board::snapshot::Snapshot;
use vz_core::font_metrics::BookFont;
use vz_diagram::{Figure, RenderError, WIDTH_MAX, render};

/// The demo board: 40 x 24 mm, a USB-C receptacle, a header on each side, a microcontroller, two blocks, a room
fn demo() -> Snapshot {
    let parts = [
        Part::new("J1", "USB-C", "front", (20.0, 20.5)).usb_c(),
        Part::new("J2", "Header 1x4", "back", (6.0, 12.0))
            .header(4, 2.54)
            .rotated(90.0),
        Part::new("J3", "Header 1x6", "front", (33.0, 3.5)).header(6, 1.27),
        Part::new("U1", "MCU", "front", (20.0, 9.0)).body(5.0, 5.0),
        Part::new("U2", "LDO", "front", (8.0, 18.0)).body(3.0, 1.6),
        Part::new("R1", "10k", "back", (12.0, 6.0)).rotated(-90.0),
        Part::new("C1", "100n", "front", (12.0, 6.0)),
    ];
    let regions = [
        Region {
            layer: "rooms",
            side: "front",
            label: "Power",
            points: rect(1.0, 14.0, 14.0, 23.0),
        },
        Region {
            layer: "blocks",
            side: "front",
            label: "USB Hub",
            points: rect(15.0, 14.5, 25.0, 23.5),
        },
        Region {
            layer: "blocks",
            side: "front",
            label: "Processor",
            points: rect(13.0, 2.0, 27.0, 13.0),
        },
        Region {
            layer: "blocks",
            side: "back",
            label: "Debug",
            points: rect(2.0, 2.0, 16.0, 22.0),
        },
    ];
    let text = snapshot(
        40.0,
        24.0,
        2.0,
        &[(3.5, 3.5), (36.5, 20.5)],
        &parts,
        &regions,
    );
    Snapshot::parse(&text).expect("the demo board is a good snapshot")
}

const DEMO_DIAGRAM: &str = r#"format = 1
board = "demo.board.toml"
sides = ["front", "back"]

[elements]
J1 = { label = "USB-C", note = "to the computer" }
J2 = { label = "SWD", note = "debug probe" }
J3 = { label = "Expansion" }
U1 = { label = "Microcontroller" }
U2 = { label = "Regulator", note = "3.3 V" }
hub = { block = "USB Hub", label = "USB hub" }
cpu = { block = "Processor" }
power = { room = "Power" }

[groups]
usb = ["J1", "hub"]

[views.top]
sides = ["front"]

[views.power]
sides = ["front"]
show = ["power", "connectors", "U2"]
dim = ["usb"]
highlight = ["power", "U2"]

[views.debug]
sides = ["back"]
highlight = ["J2"]

[views.no-usb]
sides = ["front"]
hide = ["usb"]
"#;

/// A long narrow board with a row of connectors along each long edge: crowded captions
fn crowded() -> Snapshot {
    let mut parts = Vec::new();
    let refs = ["J1", "J2", "J3", "J4", "J5", "J6", "J7", "J8"];
    for (i, r) in refs.iter().enumerate() {
        let x = 8.0 + i as f64 * 12.0;
        let y = if i % 2 == 0 { 3.0 } else { 17.0 };
        parts.push(Part::new(r, "Header 1x4", "front", (x, y)).header(4, 2.54));
    }
    let text = snapshot(100.0, 20.0, 1.0, &[], &parts, &[]);
    Snapshot::parse(&text).expect("the crowded board is a good snapshot")
}

const CROWDED_DIAGRAM: &str = r#"format = 1
board = "crowded.board.toml"
sides = ["front"]

[elements]
J1 = { label = "Motor A", note = "phase U, V, W" }
J2 = { label = "Motor B", note = "phase U, V, W" }
J3 = { label = "Encoder A" }
J4 = { label = "Encoder B" }
J5 = { label = "CAN", note = "to the bus" }
J6 = { label = "Power in", note = "12 to 48 V" }
J7 = { label = "Limit switches" }
J8 = { label = "Fan" }
"#;

/// A tiny board with one part: the scale stops at its cap
fn tiny() -> Snapshot {
    let parts = [Part::new("U1", "Sensor", "front", (5.0, 5.0)).body(3.0, 3.0)];
    let text = snapshot(10.0, 10.0, 0.5, &[], &parts, &[]);
    Snapshot::parse(&text).expect("the tiny board is a good snapshot")
}

const TINY_DIAGRAM: &str = r#"format = 1
board = "tiny.board.toml"

[elements]
U1 = { label = "Sensor", note = "humidity" }
"#;

fn draw(board: &Snapshot, diagram: &str, view: Option<&str>) -> Result<Figure, RenderError> {
    let diagram = Diagram::parse(diagram).expect("a good diagram");
    let selection = diagram
        .select(board, view, &Lists::default())
        .expect("the view resolves");
    render(board, &diagram, &selection, &BookFont::new(None), "A board")
}

/// Compares a figure with its golden file, or writes it with `VZ_BLESS=1`; checks what every figure must keep
/// The findings of the book's figure layout rules (`vz_figures`) on an SVG, and what it could not measure
fn book_rules(svg: &str) -> Vec<String> {
    let geometry =
        vz_core::svg_geometry::read(svg, &BookFont::new(None)).expect("the figure reads");
    let found = vz_figures::check(&geometry).expect("a figure has few items");
    geometry
        .unmeasured
        .iter()
        .map(|u| format!("unmeasured: {u:?}"))
        .chain(
            found
                .iter()
                .map(|f| format!("{}: {}: {}", f.rule, f.key(), f.detail)),
        )
        .collect()
}

fn golden(name: &str, figure: &Figure) {
    assert_eq!(
        figure.faults,
        [],
        "{name}: the figure keeps its layout rules"
    );
    assert_eq!(
        book_rules(&figure.svg),
        Vec::<String>::new(),
        "{name}: the figure keeps the book's layout rules"
    );
    assert!(
        figure.width <= WIDTH_MAX,
        "{name}: the figure fits the width"
    );
    let drawing = vz_core::figures::read(&figure.svg).expect("the figure is an SVG");
    assert!(
        drawing.colours.is_empty(),
        "{name}: no literal colour: {:?}",
        drawing.colours
    );
    assert!(drawing.fonts.is_empty(), "{name}: no font of its own");
    assert!(drawing.labelled, "{name}: the figure names itself");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.svg"));
    if std::env::var_os("VZ_BLESS").is_some() {
        std::fs::write(&path, &figure.svg).expect("the golden folder is writable");
        return;
    }
    let want =
        std::fs::read_to_string(&path).expect("the golden file is there; VZ_BLESS=1 writes it");
    assert!(
        figure.svg == want,
        "{name}: the figure differs from {}",
        path.display()
    );
}

#[test]
fn demo_both_sides() {
    golden("demo", &draw(&demo(), DEMO_DIAGRAM, None).unwrap());
}

#[test]
fn demo_top() {
    golden(
        "demo-top",
        &draw(&demo(), DEMO_DIAGRAM, Some("top")).unwrap(),
    );
}

#[test]
fn demo_dim_and_highlight() {
    let figure = draw(&demo(), DEMO_DIAGRAM, Some("power")).unwrap();
    assert!(
        figure.svg.contains("class=\"dim\""),
        "the dimmed items are faint"
    );
    assert!(
        !figure.svg.contains(">USB hub<"),
        "a dimmed item has no caption"
    );
    assert!(
        figure.svg.contains("accent"),
        "the highlighted items are in the accent colour"
    );
    golden("demo-power", &figure);
}

#[test]
fn demo_bottom_seen_from_below() {
    golden(
        "demo-debug",
        &draw(&demo(), DEMO_DIAGRAM, Some("debug")).unwrap(),
    );
}

#[test]
fn hidden_items_free_their_caption_space() {
    let all = draw(&demo(), DEMO_DIAGRAM, Some("top")).unwrap();
    let fewer = draw(&demo(), DEMO_DIAGRAM, Some("no-usb")).unwrap();
    assert!(!fewer.svg.contains(">USB-C<"), "a hidden item is not drawn");
    assert!(fewer.height < all.height, "its caption's room is freed");
    golden("demo-no-usb", &fewer);
}

#[test]
fn crowded_captions_spread_without_crossing() {
    golden("crowded", &draw(&crowded(), CROWDED_DIAGRAM, None).unwrap());
}

#[test]
fn tiny_board_is_not_blown_up() {
    let figure = draw(&tiny(), TINY_DIAGRAM, None).unwrap();
    assert!(figure.width < WIDTH_MAX / 2.0, "the scale stops at its cap");
    golden("tiny", &figure);
}

#[test]
fn the_same_view_gives_the_same_svg() {
    let a = draw(&demo(), DEMO_DIAGRAM, None).unwrap();
    let b = draw(&demo(), DEMO_DIAGRAM, None).unwrap();
    assert_eq!(a, b);
}

#[test]
fn a_view_of_no_side_is_refused() {
    let board = demo();
    let diagram = Diagram::parse(DEMO_DIAGRAM).unwrap();
    let mut selection = diagram.select(&board, None, &Lists::default()).unwrap();
    selection.sides.clear();
    let err = render(
        &board,
        &diagram,
        &selection,
        &BookFont::new(None),
        "A board",
    )
    .unwrap_err();
    assert_eq!(err, RenderError::NoSide);
}

#[test]
fn a_turned_board_lies_on_its_side() {
    let turned = DEMO_DIAGRAM.replacen(
        "sides = [\"front\", \"back\"]\n",
        "sides = [\"front\"]\nturn = 90\n",
        1,
    );
    let figure = draw(&demo(), &turned, Some("top")).unwrap();
    let flat = draw(&demo(), DEMO_DIAGRAM, Some("top")).unwrap();
    assert!(figure.height > flat.height, "the wide board stands up");
    golden("demo-turned", &figure);
}
