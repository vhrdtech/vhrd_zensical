//! `vz_board` on boards that the tests write, as `KiCad` 8, 9 and 10 save them, and on a lab board when one is
//! named.

use std::path::{Path, PathBuf};
use vz_board::{Freshness, Note, pull, to_toml};
use vz_core::board::snapshot::{PadShape, Snapshot};
use vz_core::board::{Layer, Mm, Point, Side};

/// The `KiCad` versions whose files the tests write
#[derive(Clone, Copy, Debug)]
enum Kicad {
    V8,
    V9,
    V10,
}

impl Kicad {
    /// The file's header and layer table: the file format's date, the layer numbers and kinds of that version
    fn head(self) -> String {
        let (version, generator, rows) = match self {
            Self::V8 => (
                20_240_108,
                "8.0",
                "(0 \"F.Cu\" signal) (31 \"B.Cu\" signal) (44 \"Edge.Cuts\" user) (46 \"B.CrtYd\" user \"B.Courtyard\")
                 (47 \"F.CrtYd\" user \"F.Courtyard\") (48 \"B.Fab\" user) (49 \"F.Fab\" user)
                 (50 \"User.1\" user \"Rooms.F\") (51 \"User.2\" user \"Rooms.B\") (52 \"User.3\" user \"Blocks.F\")
                 (53 \"User.4\" user \"Blocks.B\") (54 \"User.5\" user \"Body.F\")",
            ),
            Self::V9 => (
                20_241_229,
                "9.0",
                "(0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user) (29 \"B.CrtYd\" user \"B.Courtyard\")
                 (31 \"F.CrtYd\" user \"F.Courtyard\") (33 \"B.Fab\" user) (35 \"F.Fab\" user)
                 (39 \"User.1\" user \"Rooms.F\") (41 \"User.2\" user \"Rooms.B\") (43 \"User.3\" user \"Blocks.F\")
                 (45 \"User.4\" user \"Blocks.B\") (47 \"User.5\" user \"Body.F\")",
            ),
            Self::V10 => (
                20_260_206,
                "10.0",
                "(0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user) (29 \"B.CrtYd\" user \"B.Courtyard\")
                 (31 \"F.CrtYd\" user \"F.Courtyard\") (33 \"B.Fab\" user) (35 \"F.Fab\" user)
                 (39 \"User.1\" front \"Rooms.F\") (41 \"User.2\" back \"Rooms.B\") (43 \"User.3\" front \"Blocks.F\")
                 (45 \"User.4\" back \"Blocks.B\") (47 \"User.5\" front \"Body.F\")",
            ),
        };
        format!(
            "(kicad_pcb (version {version}) (generator \"pcbnew\") (generator_version \"{generator}\")
  (general (thickness 1.6)) (paper \"A4\")
  (layers {rows})
  (setup (pad_to_mask_clearance 0) (aux_axis_origin 100 50) (grid_origin 100 50))
  (net 0 \"\")
"
        )
    }
}

/// A board 40 x 30 mm with its place origin at its top left corner (100, 50):
///
/// - an outline of four lines and four corner arcs, in no order and some drawn backwards, and a round cutout;
/// - a mounting hole H1, a switch SW1 with an unplated peg, a connector J1 on the back turned half round, a
///   resistor R1 with a fab drawing, a capacitor C1 with only a courtyard, an LED D1 whose fab lines draw its box
///   with a corner cut, a USB-C plug P1 drawn on the Body.F layer, with a step and a pin tooth, and its fab layer, a SOT-23 U1 under 3 mm drawn
///   on both too, a logo without a reference, a second R1;
/// - Rooms: Power (around a smaller Core), one polygon with two labels, a stray label; Blocks: USB Hub on the
///   back, a polygon without a label, a line.
fn board(kicad: Kicad) -> String {
    const ITEMS: &str = r#"
  (gr_line (start 102 50) (end 138 50) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_line (start 100 52) (end 100 78) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_arc (start 140 78) (mid 139.414214 79.414214) (end 138 80) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_line (start 140 52) (end 140 78) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_arc (start 102 50) (mid 100.585786 50.585786) (end 100 52) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_line (start 138 80) (end 102 80) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_arc (start 138 50) (mid 139.414214 50.585786) (end 140 52) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_arc (start 102 80) (mid 100.585786 79.414214) (end 100 78) (stroke (width 0.05) (type default)) (layer "Edge.Cuts"))
  (gr_circle (center 130 60) (end 131.5 60) (stroke (width 0.05) (type default)) (fill none) (layer "Edge.Cuts"))
  (footprint "MountingHole:MountingHole_3.2mm_M3" (layer "F.Cu") (at 104 54)
    (property "Reference" "H1" (at 0 -4 0) (layer "F.SilkS"))
    (property "Value" "MountingHole_3.2mm_M3" (at 0 4 0) (layer "F.Fab"))
    (fp_circle (center 0 0) (end 3.45 0) (stroke (width 0.05) (type solid)) (fill none) (layer "F.CrtYd"))
    (pad "" np_thru_hole circle (at 0 0) (size 3.2 3.2) (drill 3.2) (layers "*.Cu" "*.Mask")))
  (footprint "Button_Switch_SMD:SW_Push_1P1T_NO" (layer "F.Cu") (at 125 70)
    (property "Reference" "SW1" (at 0 -3 0) (layer "F.SilkS"))
    (property "Value" "Reset" (at 0 3 0) (layer "F.Fab"))
    (fp_rect (start -2 -1.5) (end 2 1.5) (stroke (width 0.1) (type solid)) (fill none) (layer "F.Fab"))
    (pad "1" smd rect (at -2.5 0) (size 1 1) (layers "F.Cu" "F.Mask"))
    (pad "" np_thru_hole circle (at 1 0) (size 1 1) (drill 1) (layers "*.Cu" "*.Mask")))
  (footprint "Connector_JST:JST_PH_B2B-PH-K_1x02_P2.00mm_Vertical" (layer "B.Cu") (at 120 75 180)
    (property "Reference" "J1" (at 0 -3 180) (layer "B.SilkS"))
    (property "Value" "PH2" (at 0 3 180) (layer "B.Fab"))
    (fp_rect (start -3 -2) (end 1 2.5) (stroke (width 0.1) (type solid)) (fill none) (layer "B.Fab"))
    (pad "1" thru_hole roundrect (at 0 0 180) (size 1.2 1.75) (drill 0.75) (layers "*.Cu" "*.Mask") (roundrect_rratio 0.2))
    (pad "2" thru_hole oval (at -2 0 270) (size 1.2 1.75) (drill 0.75) (layers "*.Cu" "*.Mask")))
  (footprint "Resistor_SMD:R_0603_1608Metric" (layer "F.Cu") (at 110 60 90)
    (property "Reference" "R1" (at 0 -1.4 90) (layer "F.SilkS"))
    (property "Value" "10k" (at 0 1.4 90) (layer "F.Fab"))
    (fp_rect (start -0.8 -0.4) (end 0.8 0.4) (stroke (width 0.1) (type solid)) (fill none) (layer "F.Fab"))
    (fp_rect (start -1.5 -0.75) (end 1.5 0.75) (stroke (width 0.05) (type solid)) (fill none) (layer "F.CrtYd"))
    (pad "1" smd roundrect (at -0.825 0 90) (size 0.8 0.95) (layers "F.Cu" "F.Mask") (roundrect_rratio 0.25))
    (pad "2" smd roundrect (at 0.825 0 90) (size 0.8 0.95) (layers "F.Cu" "F.Mask") (roundrect_rratio 0.25)))
  (footprint "Capacitor_SMD:C_0402_1005Metric" (layer "F.Cu") (at 112 62)
    (property "Reference" "C1" (at 0 -1.2 0) (layer "F.SilkS"))
    (property "Value" "100n" (at 0 1.2 0) (layer "F.Fab"))
    (fp_rect (start -0.9 -0.5) (end 0.9 0.5) (stroke (width 0.05) (type solid)) (fill none) (layer "F.CrtYd")))
  (footprint "LED_SMD:LED_0603_1608Metric" (layer "F.Cu") (at 116 62)
    (property "Reference" "D1" (at 0 -1.4 0) (layer "F.SilkS"))
    (fp_line (start 0.8 -0.4) (end -0.5 -0.4) (stroke (width 0.1) (type solid)) (layer "F.Fab"))
    (fp_line (start -0.8 -0.1) (end -0.5 -0.4) (stroke (width 0.1) (type solid)) (layer "F.Fab"))
    (fp_line (start -0.8 0.4) (end -0.8 -0.1) (stroke (width 0.1) (type solid)) (layer "F.Fab"))
    (fp_line (start 0.8 0.4) (end -0.8 0.4) (stroke (width 0.1) (type solid)) (layer "F.Fab"))
    (fp_line (start 0.8 -0.4) (end 0.8 0.4) (stroke (width 0.1) (type solid)) (layer "F.Fab")))
  (footprint "Connector_USB:USB_C_Plug" (layer "F.Cu") (at 130 50)
    (property "Reference" "P1" (at 0 -4 0) (layer "F.SilkS"))
    (fp_rect (start -5 -4) (end 5 11) (stroke (width 0.05) (type solid)) (fill none) (layer "F.CrtYd"))
    (fp_rect (start -4 -2) (end 4 10) (stroke (width 0.1) (type solid)) (fill none) (layer "F.Fab"))
    (fp_poly (pts (xy -4.35 -3) (xy 4.35 -3) (xy 4.35 0) (xy 3.8 0) (xy 3.8 10.5) (xy 1.1 10.5) (xy 1.1 10.88)
      (xy 0.9 10.88) (xy 0.9 10.5) (xy -3.8 10.5) (xy -3.8 0) (xy -4.35 0))
      (stroke (width 0.05) (type solid)) (fill none) (layer "User.5")))
  (footprint "Package_TO_SOT_SMD:SOT-23" (layer "F.Cu") (at 118 66)
    (property "Reference" "U1" (at 0 -2.5 0) (layer "F.SilkS"))
    (fp_rect (start -1.5 -1.5) (end 1.5 1.5) (stroke (width 0.1) (type solid)) (fill none) (layer "F.Fab"))
    (fp_poly (pts (xy -0.65 -1.45) (xy 0.65 -1.45) (xy 0.65 -0.25) (xy 1.2 -0.25) (xy 1.2 0.25) (xy 0.65 0.25)
      (xy 0.65 1.45) (xy -0.65 1.45) (xy -0.65 1.2) (xy -1.2 1.2) (xy -1.2 -1.2) (xy -0.65 -1.2))
      (stroke (width 0.05) (type solid)) (fill none) (layer "User.5")))
  (footprint "Symbol:Logo" (layer "F.Cu") (at 135 78)
    (property "Reference" "REF**" (at 0 0 0) (layer "F.SilkS") (hide yes)))
  (footprint "Resistor_SMD:R_0603_1608Metric" (layer "F.Cu") (at 114 60)
    (property "Reference" "R1" (at 0 -1.4 0) (layer "F.SilkS")))
  (gr_poly (pts (xy 100 50) (xy 120 50) (xy 120 65) (xy 100 65)) (stroke (width 0.1) (type solid)) (fill none) (layer "User.1"))
  (gr_text "Power\nIn" (at 110 57 0) (layer "User.1") (effects (font (size 1 1) (thickness 0.15))))
  (gr_poly (pts (xy 104 58) (xy 108 58) (xy 108 62) (xy 104 62)) (stroke (width 0.1) (type solid)) (fill none) (layer "User.1"))
  (gr_text "Core" (at 106 60 0) (layer "User.1") (effects (font (size 1 1) (thickness 0.15))))
  (gr_poly (pts (xy 120 50) (xy 140 50) (xy 140 65) (xy 120 65)) (stroke (width 0.1) (type solid)) (fill none) (layer "User.1"))
  (gr_text "A" (at 125 55 0) (layer "User.1") (effects (font (size 1 1) (thickness 0.15))))
  (gr_text "B" (at 135 55 0) (layer "User.1") (effects (font (size 1 1) (thickness 0.15))))
  (gr_text "Lost" (at 139 79 0) (layer "User.1") (effects (font (size 1 1) (thickness 0.15))))
  (gr_rect (start 120 65) (end 140 80) (stroke (width 0.1) (type solid)) (fill none) (layer "User.4"))
  (gr_text "USB Hub" (at 130 72 0) (layer "User.4") (effects (font (size 1 1) (thickness 0.15)) (justify mirror)))
  (gr_poly (pts (xy 100 65) (xy 110 65) (xy 110 80)) (stroke (width 0.1) (type solid)) (fill none) (layer "User.3"))
  (gr_line (start 100 70) (end 105 70) (stroke (width 0.1) (type solid)) (layer "User.3"))
)
"#;
    kicad.head() + ITEMS
}

/// A scratch folder of its own for the test `name`
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vz_board_it_{}_{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("hw")).expect("the scratch folder is writable");
    dir
}

/// Writes `kicad`'s board into `dir/hw/demo.kicad_pcb`: its path
fn write_board(dir: &Path, kicad: Kicad) -> PathBuf {
    let path = dir.join("hw").join("demo.kicad_pcb");
    std::fs::write(&path, board(kicad)).expect("the scratch board is writable");
    path
}

fn mm(x: f64, y: f64) -> Point {
    Point { x: Mm(x), y: Mm(y) }
}

fn close(a: Point, b: Point) -> bool {
    (a.x.0 - b.x.0).abs() < 1e-6 && (a.y.0 - b.y.0).abs() < 1e-6
}

#[test]
fn each_kicad_version_gives_the_same_snapshot() {
    let dir = scratch("versions");
    let mut taken: Vec<Snapshot> = Vec::new();
    for kicad in [Kicad::V8, Kicad::V9, Kicad::V10] {
        let path = write_board(&dir, kicad);
        let pulled =
            pull(&path, &dir.join("demo.board.toml")).unwrap_or_else(|e| panic!("{kicad:?}: {e}"));
        let mut s = pulled.snapshot;
        assert_eq!(s.board, "hw/demo.kicad_pcb", "{kicad:?}");
        s.sha256.clear();
        taken.push(s);
    }
    assert_eq!(taken[0], taken[1], "KiCad 8 and 9");
    assert_eq!(taken[1], taken[2], "KiCad 9 and 10");
}

#[test]
fn the_outline_joins_lines_and_arcs_and_a_circle_is_a_cutout() {
    let dir = scratch("outline");
    let s = pull(&write_board(&dir, Kicad::V10), &dir.join("demo.board.toml"))
        .unwrap()
        .snapshot;
    assert_eq!(s.origin, mm(100.0, 50.0));
    let o = &s.outline;
    assert_eq!(o.edges.len(), 8);
    assert_eq!(o.edges.iter().filter(|e| e.mid.is_some()).count(), 4);
    assert!(close(o.edges[7].to, o.start), "the loop closes");
    for e in &o.edges {
        assert!((0.0..=40.0).contains(&e.to.x.0), "{:?}", e.to);
        assert!((0.0..=30.0).contains(&e.to.y.0), "{:?}", e.to);
    }
    let corners: Vec<Point> = o.edges.iter().filter_map(|e| e.mid).collect();
    assert!(corners.iter().any(|&m| close(m, mm(39.414214, 29.414214))));
    assert_eq!(s.cutouts.len(), 1);
    let c = &s.cutouts[0];
    assert_eq!(c.edges.len(), 2);
    assert!(
        c.edges.iter().all(|e| e.mid.is_some()),
        "a circle is two arcs"
    );
    assert!(close(c.start, mm(31.5, 10.0)) || close(c.start, mm(28.5, 10.0)));
}

#[test]
fn footprints_holes_and_connector_pads_are_taken() {
    let dir = scratch("footprints");
    let pulled = pull(&write_board(&dir, Kicad::V9), &dir.join("demo.board.toml")).unwrap();
    let s = &pulled.snapshot;
    let refs: Vec<&str> = s.footprints.iter().map(|f| f.reference.as_str()).collect();
    assert_eq!(refs, ["H1", "SW1", "J1", "R1", "C1", "D1", "P1", "U1"]);

    let holes: Vec<(Point, f64)> = s.holes.iter().map(|h| (h.at, h.diameter.0)).collect();
    assert_eq!(holes, [(mm(4.0, 4.0), 3.2), (mm(26.0, 20.0), 1.0)]);

    let j1 = &s.footprints[2];
    assert!(j1.connector);
    assert_eq!(j1.side, Side::Back);
    assert_eq!(j1.at, mm(20.0, 25.0));
    assert!((j1.rotation.0 - 180.0).abs() < 1e-9);
    assert_eq!(
        j1.library,
        "Connector_JST:JST_PH_B2B-PH-K_1x02_P2.00mm_Vertical"
    );
    assert_eq!(j1.value, "PH2");
    let body = j1.body.expect("J1 has a fab drawing");
    assert!(
        close(body.min, mm(-3.0, -2.0)) && close(body.max, mm(1.0, 2.5)),
        "{body:?}"
    );
    assert_eq!(j1.pads.len(), 2);
    let (p1, p2) = (&j1.pads[0], &j1.pads[1]);
    assert_eq!((p1.number.as_str(), p1.shape), ("1", PadShape::RoundRect));
    assert!(close(p1.at, mm(0.0, 0.0)), "{:?}", p1.at);
    assert_eq!((p1.size.width.0, p1.size.height.0), (1.2, 1.75));
    assert!(p1.rotation.0.abs() < 1e-9, "{:?}", p1.rotation);
    assert_eq!(p1.drill.map(|d| d.0), Some(0.75));
    assert_eq!((p2.number.as_str(), p2.shape), ("2", PadShape::Oval));
    assert!(close(p2.at, mm(-2.0, 0.0)), "{:?}", p2.at);
    assert!((p2.rotation.0 - 90.0).abs() < 1e-9, "{:?}", p2.rotation);

    let r1 = &s.footprints[3];
    assert!(!r1.connector);
    assert!(r1.pads.is_empty(), "only a connector carries pads");
    assert_eq!((r1.side, r1.at), (Side::Front, mm(10.0, 10.0)));
    let body = r1.body.expect("R1 has a fab drawing");
    assert!(
        close(body.min, mm(-0.8, -0.4)) && close(body.max, mm(0.8, 0.4)),
        "{body:?}"
    );
    let c1 = s.footprints[4].body.expect("C1 has a courtyard");
    assert!(
        close(c1.min, mm(-0.9, -0.5)) && close(c1.max, mm(0.9, 0.5)),
        "{c1:?}"
    );

    let left_out: Vec<&Note> = pulled
        .notes
        .iter()
        .filter(|n| matches!(n, Note::Reference { .. } | Note::Twice { .. }))
        .collect();
    assert_eq!(
        left_out,
        [
            &Note::Reference {
                reference: "REF**".to_owned()
            },
            &Note::Twice {
                reference: "R1".to_owned()
            }
        ]
    );
}

#[test]
fn a_body_drawing_gives_its_box_and_an_outline_unless_it_is_a_box_or_small() {
    let dir = scratch("outlines");
    let pulled = pull(&write_board(&dir, Kicad::V9), &dir.join("demo.board.toml")).unwrap();
    let s = &pulled.snapshot;
    let by = |r: &str| {
        s.footprint(r)
            .unwrap_or_else(|| panic!("{r} is in the snapshot"))
    };
    for r in ["R1", "C1", "D1"] {
        assert_eq!(by(r).outline, [], "{r} is its box, a corner cut or not");
    }
    let d1 = by("D1").body.expect("D1's fab lines draw its body");
    assert!(
        close(d1.min, mm(-0.8, -0.4)) && close(d1.max, mm(0.8, 0.4)),
        "{d1:?}"
    );
    let p1 = by("P1");
    let body = p1.body.expect("P1 is drawn on Body.F");
    assert!(
        close(body.min, mm(-4.35, -3.0)) && close(body.max, mm(4.35, 10.5)),
        "the body layer wins over the fab drawing and the courtyard, its pin tooth left out: {body:?}"
    );
    assert_eq!(
        p1.outline.len(),
        8,
        "the step stays, the tooth goes: {:?}",
        p1.outline
    );
    assert!(close(p1.outline[5], mm(-3.8, 10.5)), "{:?}", p1.outline);
    let u1 = by("U1");
    let body = u1.body.expect("U1 is drawn on Body.F");
    assert!(
        close(body.min, mm(-1.2, -1.45)) && close(body.max, mm(1.2, 1.45)),
        "the body layer wins over the fab drawing: {body:?}"
    );
    assert_eq!(u1.outline, [], "a body under 3 mm keeps no outline");
}

#[test]
fn regions_take_the_one_label_inside_them() {
    let dir = scratch("regions");
    let pulled = pull(&write_board(&dir, Kicad::V8), &dir.join("demo.board.toml")).unwrap();
    let regions: Vec<(Layer, Side, &str, usize)> = pulled
        .snapshot
        .regions
        .iter()
        .map(|r| (r.layer, r.side, r.label.as_str(), r.points.len()))
        .collect();
    assert_eq!(
        regions,
        [
            (Layer::Rooms, Side::Front, "Power In", 4),
            (Layer::Rooms, Side::Front, "Core", 4),
            (Layer::Blocks, Side::Back, "USB Hub", 4),
        ]
    );
    assert_eq!(pulled.snapshot.regions[0].points[0], mm(0.0, 0.0));
    let notes: Vec<String> = pulled
        .notes
        .iter()
        .filter(|n| !matches!(n, Note::Reference { .. } | Note::Twice { .. }))
        .map(ToString::to_string)
        .collect();
    let mut want = [
        "rooms front: a polygon has 2 labels inside it (A, B): left out",
        "rooms front: the label \"Lost\" is inside no polygon",
        "blocks front: the polygon at [100, 65] mm (board file) has no label inside it",
        "blocks front: a shape that is no polygon left out",
    ];
    let mut got: Vec<&str> = notes.iter().map(String::as_str).collect();
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want);
}

#[test]
fn a_written_snapshot_reads_back_and_checks_fresh_then_stale() {
    let dir = scratch("check");
    let board_file = write_board(&dir, Kicad::V10);
    let path = dir.join("demo.board.toml");
    let s = pull(&board_file, &path).unwrap().snapshot;
    let text = to_toml(&s, &path).unwrap();
    assert_eq!(Snapshot::parse(&text).unwrap(), s);
    std::fs::write(&path, &text).unwrap();
    assert!(matches!(
        vz_board::check(&path, None).unwrap(),
        Freshness::Fresh { .. }
    ));
    std::fs::write(&board_file, board(Kicad::V10).replace("\"10k\"", "\"22k\"")).unwrap();
    assert!(matches!(
        vz_board::check(&path, None).unwrap(),
        Freshness::Stale { .. }
    ));
    std::fs::remove_file(&board_file).unwrap();
    assert!(matches!(
        vz_board::check(&path, None).unwrap(),
        Freshness::Unreachable { .. }
    ));
}

#[test]
fn an_open_outline_is_refused() {
    let dir = scratch("open");
    let path = dir.join("hw").join("demo.kicad_pcb");
    let text = board(Kicad::V10).replace(
        "  (gr_line (start 140 52) (end 140 78) (stroke (width 0.05) (type default)) (layer \"Edge.Cuts\"))\n",
        "",
    );
    std::fs::write(&path, text).unwrap();
    let e = pull(&path, &dir.join("demo.board.toml")).unwrap_err();
    assert!(e.to_string().contains("open at"), "{e}");
}

/// The lab's B153 rev B, when `VZ_B153_BOARD` names its `.kicad_pcb`: the snapshot stays under 100 KB. The board
/// is no open source, so it stays outside this repository and the test is skipped without it.
#[test]
#[expect(
    clippy::print_stderr,
    reason = "a skipped test says so where the test run shows it"
)]
fn the_b153_board_pulls_under_100_kb() {
    let Some(board) = std::env::var_os("VZ_B153_BOARD").map(PathBuf::from) else {
        eprintln!(
            "note: skipped: VZ_B153_BOARD unset (the B153 rev B .kicad_pcb, kept outside this repository)"
        );
        return;
    };
    let dir = scratch("b153");
    let path = dir.join("b153.board.toml");
    let pulled = pull(&board, &path).unwrap_or_else(|e| panic!("{}: {e}", board.display()));
    let s = &pulled.snapshot;
    let text = to_toml(s, &path).unwrap();
    assert!(text.len() < 100_000, "{} bytes", text.len());
    assert!(
        s.footprints.len() > 300,
        "{} footprints",
        s.footprints.len()
    );
    assert!(s.regions.len() > 100, "{} regions", s.regions.len());
    assert!(
        s.footprints
            .iter()
            .any(|f| f.connector && !f.pads.is_empty())
    );
    assert!(pulled.notes.is_empty(), "{:?}", pulled.notes);
}
