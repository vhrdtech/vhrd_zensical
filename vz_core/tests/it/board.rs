//! The board diagram fixtures: the snapshot, the diagram file and the page block (`tests/fixtures/board`).

use super::{error_files, fixtures, read};
use std::collections::BTreeMap;
use vz_core::board::block::{self, BlockError};
use vz_core::board::diagram::{
    Colour, Diagram, DiagramError, Item, Lists, Look, ResolveError, Shape, Target,
};
use vz_core::board::snapshot::{PadShape, Snapshot, SnapshotError};
use vz_core::board::{Layer, Mm, Point, Side};
use vz_core::numbers;

fn snapshot() -> Snapshot {
    Snapshot::parse(&read(&fixtures("board").join("ok.board.toml")))
        .expect("the snapshot fixture reads")
}

fn diagram() -> Diagram {
    Diagram::parse(&read(&fixtures("board").join("ok.diagram.toml")))
        .expect("the diagram fixture reads")
}

fn fp(reference: &str) -> Item {
    Item::Footprint(reference.to_owned())
}

fn region(layer: Layer, label: &str) -> Item {
    Item::Region(layer, label.to_owned())
}

#[test]
fn the_snapshot_fixture_reads() {
    let s = snapshot();
    assert_eq!(s.board, "hw/demo/demo.kicad_pcb");
    assert_eq!(
        s.origin,
        Point {
            x: Mm(100.0),
            y: Mm(50.0)
        }
    );
    assert_eq!(s.outline.edges.len(), 8);
    assert_eq!(
        s.outline.edges.iter().filter(|e| e.mid.is_some()).count(),
        4
    );
    assert_eq!(s.cutouts.len(), 1);
    assert_eq!(s.holes[1].diameter, Mm(3.2));
    let refs: Vec<&str> = s.footprints.iter().map(|f| f.reference.as_str()).collect();
    assert_eq!(refs, ["J1", "J2", "U1", "R1"]);
    let j1 = s.footprint("J1").unwrap();
    assert!(j1.connector);
    assert_eq!(j1.side, Side::Front);
    assert_eq!(
        j1.at,
        Point {
            x: Mm(20.0),
            y: Mm(21.0)
        }
    );
    assert_eq!(
        j1.body.unwrap().max,
        Point {
            x: Mm(4.5),
            y: Mm(3.6)
        }
    );
    assert_eq!(j1.pads[2].drill, Some(Mm(0.6)));
    assert_eq!(j1.pads[2].shape, PadShape::Oval);
    let j2 = s.footprint("J2").unwrap();
    assert_eq!(j2.pads[2].shape, PadShape::Custom);
    assert_eq!(j2.pads[2].rotation.0, 45.0);
    let r1 = s.footprint("R1").unwrap();
    assert_eq!((r1.value.as_str(), r1.library.as_str()), ("10k", ""));
    assert_eq!(r1.body, None);
    assert_eq!(s.regions.len(), 4);
    assert_eq!(
        s.labels(Layer::Blocks).into_iter().collect::<Vec<_>>(),
        ["MCU", "USB Hub"]
    );
}

#[test]
fn a_written_snapshot_reads_back_the_same() {
    let s = snapshot();
    let text = s.to_toml();
    assert!(text.starts_with("format = 1\n"), "{text}");
    assert_eq!(Snapshot::parse(&text).unwrap(), s);
}

#[test]
fn the_fixture_is_laid_out_as_a_snapshot_is_written() {
    let text = read(&fixtures("board").join("ok.board.toml"));
    let (_, body) = text
        .split_once('\n')
        .expect("the fixture opens with a comment line");
    assert_eq!(snapshot().to_toml(), body);
}

#[test]
fn every_snapshot_error_fixture_fails_with_its_kind() {
    let kinds = [
        "parse",
        "format",
        "board",
        "sha256",
        "number",
        "loop",
        "footprint",
        "region",
    ];
    for (path, kind) in error_files("board", ".board.toml", &kinds) {
        let got = match Snapshot::parse(&read(&path)).unwrap_err() {
            SnapshotError::TooLarge => "too-large",
            SnapshotError::TooMany { .. } => "too-many",
            SnapshotError::Parse(_) => "parse",
            SnapshotError::Format { .. } => "format",
            SnapshotError::Board => "board",
            SnapshotError::Sha256 { .. } => "sha256",
            SnapshotError::Number { .. } => "number",
            SnapshotError::Loop { .. } => "loop",
            SnapshotError::Footprint { .. } => "footprint",
            SnapshotError::Region { .. } => "region",
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

#[test]
fn the_diagram_fixture_reads_and_resolves() {
    let d = diagram();
    assert_eq!(d.board, "ok.board.toml");
    assert_eq!(d.sides, [Side::Front, Side::Back]);
    assert_eq!(d.elements["J1"].note.as_deref(), Some("to your computer"));
    assert_eq!(
        (d.elements["U1"].shape, d.elements["U1"].colour),
        (Some(Shape::Box), Some(Colour::Teal))
    );
    assert_eq!(
        d.elements["hub"].target,
        Target::Region(Layer::Blocks, "USB Hub".to_owned())
    );
    assert_eq!(d.groups["parts"], ["U1", "R1"]);
    assert_eq!(
        d.views.keys().collect::<Vec<_>>(),
        ["back", "power", "tour"]
    );
    assert_eq!(d.check(&snapshot()), []);
}

#[test]
fn a_view_selects_what_it_names() {
    let (d, s) = (diagram(), snapshot());
    let tour = d.select(&s, Some("tour"), &Lists::default()).unwrap();
    assert_eq!(tour, d.select(&s, None, &Lists::default()).unwrap());
    assert_eq!(
        tour.items.keys().cloned().collect::<Vec<_>>(),
        [
            fp("J1"),
            fp("J2"),
            fp("U1"),
            region(Layer::Rooms, "Power"),
            region(Layer::Blocks, "USB Hub"),
        ],
        "the elements: an unnamed block is not drawn"
    );
    let power = d.select(&s, Some("power"), &Lists::default()).unwrap();
    assert_eq!(power.sides, [Side::Front]);
    assert_eq!(
        power.items,
        BTreeMap::from([
            (fp("J1"), Look::Dim),
            (fp("R1"), Look::Plain),
            (region(Layer::Rooms, "Power"), Look::Highlight),
            (region(Layer::Blocks, "USB Hub"), Look::Dim),
        ])
    );
}

#[test]
fn every_diagram_error_fixture_fails_with_its_kind() {
    let kinds = [
        "parse",
        "format",
        "board",
        "name",
        "taken",
        "room-and-block",
        "text",
        "sides",
        "empty-group",
        "turn",
        "region-part",
        "unknown",
        "no-footprint",
        "no-region",
        "shadows",
    ];
    let s = snapshot();
    for (path, kind) in error_files("board", ".diagram.toml", &kinds) {
        let got = match Diagram::parse(&read(&path)) {
            Err(DiagramError::TooLarge) => "too-large",
            Err(DiagramError::TooMany { .. }) => "too-many",
            Err(DiagramError::Parse(_)) => "parse",
            Err(DiagramError::Format { .. }) => "format",
            Err(DiagramError::Board { .. }) => "board",
            Err(DiagramError::Name { .. }) => "name",
            Err(DiagramError::Taken { .. }) => "taken",
            Err(DiagramError::RoomAndBlock { .. }) => "room-and-block",
            Err(DiagramError::Text { .. }) => "text",
            Err(DiagramError::Sides { .. }) => "sides",
            Err(DiagramError::EmptyGroup { .. }) => "empty-group",
            Err(DiagramError::Turn { .. }) => "turn",
            Err(DiagramError::RegionPart { .. }) => "region-part",
            Ok(d) => match d.check(&s).as_slice() {
                [problem] => resolve_kind(problem),
                problems => panic!("{}: {problems:?}", path.display()),
            },
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

fn resolve_kind(e: &ResolveError) -> &'static str {
    match e {
        ResolveError::Unknown { .. } => "unknown",
        ResolveError::NoFootprint { .. } => "no-footprint",
        ResolveError::NoRegion { .. } => "no-region",
        ResolveError::Shadows { .. } => "shadows",
        ResolveError::NoView { .. } => "no-view",
    }
}

#[test]
fn the_page_fixture_reads_and_resolves() {
    let page = read(&fixtures("board").join("ok.md"));
    let blocks = block::find(&page).unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!((blocks[0].line, blocks[0].diagram.as_str()), (3, "ok"));
    assert_eq!(blocks[0].view, None);
    let b = &blocks[1];
    assert_eq!((b.line, b.end), (8, 16));
    assert_eq!(b.view.as_deref(), Some("power"));
    assert_eq!(b.caption, "Power comes in at the receptacle.");
    assert_eq!(
        b.label.as_ref().map(numbers::Label::as_str),
        Some("fig:power-path")
    );
    let selection = diagram()
        .select(&snapshot(), b.view.as_deref(), &b.lists)
        .unwrap();
    assert_eq!(
        selection.items,
        BTreeMap::from([
            (fp("J1"), Look::Dim),
            (fp("U1"), Look::Dim),
            (region(Layer::Rooms, "Power"), Look::Highlight),
            (region(Layer::Blocks, "USB Hub"), Look::Highlight),
        ])
    );
}

#[test]
fn every_page_block_error_fixture_fails_with_its_kind() {
    let kinds = [
        "unclosed",
        "diagram",
        "not-an-option",
        "unknown-key",
        "twice",
        "empty",
        "name",
        "bad-label",
        "no-view",
        "unknown",
    ];
    let (d, s) = (diagram(), snapshot());
    for (path, kind) in error_files("board", ".md", &kinds) {
        let got = match block::find(&read(&path)) {
            Err(BlockError::Unclosed { .. }) => "unclosed",
            Err(BlockError::Diagram { .. }) => "diagram",
            Err(BlockError::NotAnOption { .. }) => "not-an-option",
            Err(BlockError::UnknownKey { .. }) => "unknown-key",
            Err(BlockError::Twice { .. }) => "twice",
            Err(BlockError::Empty { .. }) => "empty",
            Err(BlockError::Name { .. }) => "name",
            Err(BlockError::BadLabel { .. }) => "bad-label",
            Ok(blocks) => {
                let [b] = blocks.as_slice() else {
                    panic!("{}: one block", path.display())
                };
                resolve_kind(&d.select(&s, b.view.as_deref(), &b.lists).unwrap_err())
            }
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}
