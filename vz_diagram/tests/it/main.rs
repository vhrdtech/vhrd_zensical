//! Board views of synthetic boards drawn and compared with their golden SVGs (`tests/golden`); `VZ_BLESS=1`
//! writes the goldens anew.

mod boards;
mod extended;
mod page;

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

/// Two LEDs, one under the other, beside a button near the board's edge: what a leader to the lower one must find
/// its way past
fn stacked_leds() -> Snapshot {
    let led = |reference, at| Part {
        library: "Demo:LED_0603",
        ..Part::new(reference, "LED", "front", at).body(1.6, 0.8)
    };
    let parts = [
        led("LD1", (10.0, 2.0)),
        led("LD2", (10.0, 4.0)),
        Part {
            library: "Demo:PTS815",
            ..Part::new("SW1", "PTS815", "front", (13.0, 2.5)).body(3.4, 3.4)
        },
    ];
    let text = snapshot(30.0, 16.0, 1.0, &[], &parts, &[]);
    Snapshot::parse(&text).expect("the stacked LEDs are a good snapshot")
}

const STACKED_DIAGRAM: &str = r#"format = 1
board = "stacked.board.toml"

[elements]
LD1 = { label = "Green LED", colour = "green" }
LD2 = { label = "Red LED", note = "plug VBUS on", colour = "red" }
SW1 = { label = "Button", shape = "button" }
"#;

#[test]
fn a_part_far_from_every_edge_is_captioned_beside_it_without_a_leader() {
    let parts = [Part {
        library: "Demo:LED_0603",
        ..Part::new("LD1", "LED", "front", (15.0, 8.0)).body(1.6, 0.8)
    }];
    let text = snapshot(30.0, 16.0, 1.0, &[], &parts, &[]);
    let board = Snapshot::parse(&text).expect("the LED is a good snapshot");
    let diagram = "format = 1\nboard = \"led.board.toml\"\n\n[elements]\nLD1 = { label = \"Red LED\", colour = \"red\" }\n";
    let figure = draw(&board, diagram, None).unwrap();
    assert!(figure.faults.is_empty(), "{:?}", figure.faults);
    assert_eq!(
        leaders(&figure.svg),
        Vec::<Vec<(f64, f64)>>::new(),
        "{}",
        figure.svg
    );
    let led = rects(&figure.svg, "red");
    let line = figure
        .svg
        .lines()
        .find(|l| l.contains(">Red LED</text>"))
        .expect("the caption is drawn");
    let number = |n: &str| -> f64 {
        attribute(line, n)
            .and_then(|v| v.parse().ok())
            .expect("a text has its place")
    };
    let ((x0, _), (x1, y1)) = led[0];
    assert!(
        (number("x") - f64::midpoint(x0, x1)).abs() < 1.0,
        "centred under the LED: {line}"
    );
    let below = number("y") - y1;
    assert!(below > 0.0 && below < 24.0, "right under the LED: {line}");
    golden("beside", &figure);
}

#[test]
fn a_button_is_drawn_from_its_outline_and_round_only_when_named() {
    let mut parts = vec![Part {
        library: "Demo:PTS815",
        ..Part::new("SW1", "PTS815", "front", (13.0, 5.5)).body(3.4, 3.4)
    }];
    parts[0].outline = vec![
        (-1.7, -1.0),
        (-1.0, -1.7),
        (1.0, -1.7),
        (1.7, -1.0),
        (1.7, 1.0),
        (1.0, 1.7),
        (-1.0, 1.7),
        (-1.7, 1.0),
    ];
    let text = snapshot(30.0, 16.0, 1.0, &[], &parts, &[]);
    let board = Snapshot::parse(&text).expect("the button is a good snapshot");
    let diagram =
        "format = 1\nboard = \"button.board.toml\"\n\n[elements]\nSW1 = { label = \"Button\" }\n";
    let figure = draw(&board, diagram, None).unwrap();
    assert!(figure.faults.is_empty(), "{:?}", figure.faults);
    assert!(circles(&figure.svg).is_empty(), "no guessed round button");
    assert!(
        figure.svg.contains("<polygon"),
        "the button's own outline: {}",
        figure.svg
    );
    let named = diagram.replace("\"Button\" }", "\"Button\", shape = \"button\" }");
    let figure = draw(&board, &named, None).unwrap();
    assert_eq!(circles(&figure.svg).len(), 1, "a named button is round");
}

/// The numbers of an SVG attribute, `name="..."`, in an element's text
fn attribute(element: &str, name: &str) -> Option<String> {
    let start = element.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = element[start..].find('"')?;
    Some(element[start..start + len].to_owned())
}

/// The circles of an SVG, as centre and radius
fn circles(svg: &str) -> Vec<(f64, f64, f64)> {
    let number = |e: &str, n: &str| {
        attribute(e, n)
            .and_then(|v| v.parse().ok())
            .expect("a circle has its centre and radius")
    };
    svg.lines()
        .filter(|l| l.trim_start().starts_with("<circle"))
        .map(|e| (number(e, "cx"), number(e, "cy"), number(e, "r")))
        .collect()
}

/// The rects of an SVG with class `class`, as their corners
fn rects(svg: &str, class: &str) -> Vec<((f64, f64), (f64, f64))> {
    let number = |e: &str, n: &str| -> f64 {
        attribute(e, n)
            .and_then(|v| v.parse().ok())
            .expect("a rect has its place and size")
    };
    svg.lines()
        .filter(|l| {
            l.trim_start().starts_with("<rect") && l.contains(&format!("class=\"{class}\""))
        })
        .map(|e| {
            let (x, y) = (number(e, "x"), number(e, "y"));
            ((x, y), (x + number(e, "width"), y + number(e, "height")))
        })
        .collect()
}

/// How far segment `a`-`b` comes to the box from `min` to `max`, measured at quarter pixels along it
fn box_distance(a: (f64, f64), b: (f64, f64), (min, max): ((f64, f64), (f64, f64))) -> f64 {
    let steps = ((b.0 - a.0).hypot(b.1 - a.1) * 4.0).ceil().max(1.0);
    (0..=steps as usize)
        .map(|i| {
            let t = i as f64 / steps;
            let p = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
            let dx = (min.0 - p.0).max(p.0 - max.0).max(0.0);
            let dy = (min.1 - p.1).max(p.1 - max.1).max(0.0);
            dx.hypot(dy)
        })
        .fold(f64::MAX, f64::min)
}

/// The leaders of an SVG: its paths of straight runs only, as points
fn leaders(svg: &str) -> Vec<Vec<(f64, f64)>> {
    svg.lines()
        .filter(|l| l.trim_start().starts_with("<path") && l.contains("class=\"thin\""))
        .filter_map(|e| attribute(e, "d"))
        .filter(|d| !d.contains(['C', 'Z']))
        .map(|d| {
            let numbers: Vec<f64> = d
                .split([' ', 'M', 'L'])
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().expect("a leader's points are numbers"))
                .collect();
            numbers.chunks(2).map(|c| (c[0], c[1])).collect()
        })
        .collect()
}

/// How far point `p` lies from segment `a`-`b`
fn segment_distance(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (ux, uy) = (b.0 - a.0, b.1 - a.1);
    let len = ux * ux + uy * uy;
    let t = if len == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * ux + (p.1 - a.1) * uy) / len).clamp(0.0, 1.0)
    };
    (a.0 + t * ux - p.0).hypot(a.1 + t * uy - p.1)
}

#[test]
fn a_leader_keeps_off_the_parts_it_passes() {
    let figure = draw(&stacked_leds(), STACKED_DIAGRAM, None).unwrap();
    assert!(figure.faults.is_empty(), "{:?}", figure.faults);
    let circles = circles(&figure.svg);
    assert_eq!(circles.len(), 1, "the button");
    let leds = [rects(&figure.svg, "green"), rects(&figure.svg, "red")].concat();
    assert_eq!(leds.len(), 2, "a green and a red LED, each in its colour");
    let leaders = leaders(&figure.svg);
    assert_eq!(leaders.len(), 3, "a leader to each part");
    for leader in &leaders {
        let end = *leader.last().expect("a leader has an end");
        // its own circle, which it ends on within the rounding to the half pixel
        let own = |c: &&(f64, f64, f64)| segment_distance(end, end, (c.0, c.1)) <= c.2 + 1.0;
        for c in circles.iter().filter(|c| !own(c)) {
            for s in leader.windows(2) {
                let d = segment_distance(s[0], s[1], (c.0, c.1));
                assert!(d >= c.2 + 1.0, "{leader:?} runs {d} px from {c:?}");
            }
        }
        for led in leds.iter().filter(|&&r| box_distance(end, end, r) > 0.75) {
            for s in leader.windows(2) {
                let d = box_distance(s[0], s[1], *led);
                assert!(d >= 1.0, "{leader:?} runs {d} px from {led:?}");
            }
        }
    }
    golden("stacked", &figure);
}
