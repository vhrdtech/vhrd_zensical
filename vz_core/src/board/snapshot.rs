//! The board snapshot, `NAME.board.toml`: what a board diagram draws, taken from the board file.
//!
//! `vz board pull` writes it from a `.kicad_pcb`; the book keeps it in git, so its build never reads the board.
//! Lengths are millimetres from the board's place origin (`KiCad`'s drill and place file origin, as the fab
//! drawings and the position files measure), x to the right, y down, seen from the top; angles are degrees,
//! counterclockwise seen from the top.
//!
//! ```toml
//! format = 1
//! board = "b153b/b153b_portwright.kicad_pcb"   # the board file as pull read it
//! sha256 = "9f86d081...0f00a08"                # its SHA-256, 64 hex digits
//! origin = [143.6175, 124.7]                   # the place origin in the board file's coordinates; [0, 0] if left out
//!
//! [outline]                                    # the board's edge: one closed loop
//! start = [0.0, 0.0]
//! edges = [{ to = [40.0, 0.0] }, { to = [40.0, 20.0] }, { to = [0.0, 20.0] }, { to = [0.0, 0.0] }]
//!
//! [[cutout]]                                   # a loop cut out of the board; an arc passes through `mid`
//! start = [10.0, 8.0]
//! edges = [{ to = [14.0, 8.0], mid = [12.0, 6.0] }, { to = [10.0, 8.0], mid = [12.0, 10.0] }]
//!
//! [[hole]]                                     # a drilled hole that is no pad of a connector
//! at = [3.0, 3.0]
//! diameter = 3.2
//!
//! [[footprint]]
//! ref = "J401"                                 # its reference, unique
//! value = "USB4105-GF-A"
//! library = "Connector_USB:USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal"
//! side = "back"                                # front when left out
//! at = [20.0, 18.5]                            # its origin on the board
//! rotation = 180.0
//! body = [[-4.47, -3.6], [4.47, 3.6]]          # its body's box, local: from its body layer (a user layer named
//!                                              # Body.F or Body.B), else its fab drawing, else its courtyard
//! outline = [[-4.47, -3.6], [4.47, -3.6], [4.2, 3.6], [-4.2, 3.6]]  # that drawing's outline: not its box, body 3 mm+
//! connector = true                             # only a connector carries pads
//! pads = [{ number = "A1", at = [-3.2, -2.7], size = [0.6, 1.15], shape = "roundrect" }]
//!
//! [[region]]                                   # a labelled polygon of the Rooms or Blocks layers
//! layer = "blocks"                             # rooms or blocks
//! side = "back"                                # front when left out
//! label = "USB Hub"                            # several polygons may share a label
//! points = [[5.0, 5.0], [15.0, 5.0], [15.0, 12.0], [5.0, 12.0]]
//! ```
//!
//! A footprint's local point `(u, v)` lies on the board at `at + (u cos r + v sin r, -u sin r + v cos r)` for its
//! rotation `r`; a bottom footprint's local points are already mirrored, as the board file holds them. A pad's own
//! `rotation` adds to its footprint's; its `drill`, when it has one, is the hole's smaller diameter. Pad shapes are
//! `circle`, `rect`, `oval`, `roundrect` and `custom`.
//!
//! A circular loop is two arcs. Readers ignore keys they do not know; `tests/fixtures/board/ok.board.toml` is the
//! layout's snapshot.

use super::{Deg, Layer, Mm, Point, Side, is_line, is_name};
use crate::FILE_BYTES_MAX;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

/// The version of the file's layout; a file of another is refused
pub const FORMAT: u32 = 1;

/// Footprints a snapshot holds at most
pub const FOOTPRINTS_MAX: usize = 10_000;

/// Pads a footprint holds at most
pub const PADS_MAX: usize = 1_000;

/// Regions, cutouts or holes a snapshot holds at most, each
pub const PARTS_MAX: usize = 10_000;

/// Edges of a loop or points of a region at most
pub const POINTS_MAX: usize = 10_000;

/// A board as a diagram draws it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The board file as `vz board pull` read it
    pub board: String,
    /// The board file's SHA-256, 64 lowercase hex digits
    pub sha256: String,
    /// Where the snapshot's `[0, 0]` lies in the board file's own coordinates: its place origin
    #[serde(default = "Point::zero", skip_serializing_if = "Point::is_zero")]
    pub origin: Point,
    /// The board's edge
    pub outline: Loop,
    /// Loops cut out of the board
    #[serde(default, rename = "cutout", skip_serializing_if = "Vec::is_empty")]
    pub cutouts: Vec<Loop>,
    /// Drilled holes that are no pads of a connector: mounting holes, unplated holes
    #[serde(default, rename = "hole", skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Hole>,
    /// The footprints, each reference once
    #[serde(default, rename = "footprint", skip_serializing_if = "Vec::is_empty")]
    pub footprints: Vec<Footprint>,
    /// The labelled polygons of the Rooms and Blocks layers
    #[serde(default, rename = "region", skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<Region>,
}

/// A closed loop of lines and arcs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loop {
    /// Where it starts, and ends
    pub start: Point,
    /// Its edges in order, each from where the one before it ends; the last ends at [`Loop::start`]
    pub edges: Vec<Edge>,
}

/// One edge of a loop: a line, or an arc through [`Edge::mid`]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    /// Where it ends
    pub to: Point,
    /// A point halfway along the arc; none: a line
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mid: Option<Point>,
}

/// A drilled hole
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    /// Its centre
    pub at: Point,
    /// Its diameter
    pub diameter: Mm,
}

/// A part on the board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Footprint {
    /// Its reference (`J401`), a name
    #[serde(rename = "ref")]
    pub reference: String,
    /// Its value field
    #[serde(default)]
    pub value: String,
    /// Its library id (`Connector_USB:USB_C_Receptacle_...`)
    #[serde(default)]
    pub library: String,
    /// The side it sits on
    #[serde(default)]
    pub side: Side,
    /// Its origin on the board
    pub at: Point,
    /// Its rotation
    #[serde(default)]
    pub rotation: Deg,
    /// Its body's box in its own coordinates: from its body layer (a user layer named `Body.F` or `Body.B`), else
    /// its fab drawing, else its courtyard; none when it has none of them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Rect>,
    /// The outline of that drawing in its own coordinates, a closed polygon: its largest closed loop without the
    /// notches and pin teeth under 0.5 mm deep and 1 mm wide, so a figure shows the body's shape and not its pins.
    /// Empty when it has none, when it is its box (a corner cut or not), or when the body's shorter side is under
    /// 3 mm: a part that small shows as its box in a figure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<Point>,
    /// Whether it is a connector, drawn from its pads
    #[serde(default)]
    pub connector: bool,
    /// A connector's pads; empty for other parts
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pads: Vec<Pad>,
}

/// A box, written `[[min x, min y], [max x, max y]]`
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[Point; 2]", into = "[Point; 2]")]
pub struct Rect {
    /// The corner with the smaller coordinates
    pub min: Point,
    /// The corner with the larger coordinates
    pub max: Point,
}

impl From<[Point; 2]> for Rect {
    fn from([min, max]: [Point; 2]) -> Self {
        Self { min, max }
    }
}

impl From<Rect> for [Point; 2] {
    fn from(r: Rect) -> Self {
        [r.min, r.max]
    }
}

/// A connector's pad
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pad {
    /// Its number (`A1`); empty for an unnumbered pad
    #[serde(default)]
    pub number: String,
    /// Its centre in its footprint's coordinates
    pub at: Point,
    /// Its width and height before its rotation
    pub size: Size,
    /// Its shape
    pub shape: PadShape,
    /// Its rotation relative to its footprint
    #[serde(default)]
    pub rotation: Deg,
    /// Its hole's diameter, the smaller one of a slot; none: a surface pad
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drill: Option<Mm>,
}

/// A width and a height, written `[width, height]`
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[Mm; 2]", into = "[Mm; 2]")]
pub struct Size {
    /// Along x
    pub width: Mm,
    /// Along y
    pub height: Mm,
}

impl From<[Mm; 2]> for Size {
    fn from([width, height]: [Mm; 2]) -> Self {
        Self { width, height }
    }
}

impl From<Size> for [Mm; 2] {
    fn from(s: Size) -> Self {
        [s.width, s.height]
    }
}

/// A pad's shape
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PadShape {
    /// A disc
    Circle,
    /// A rectangle
    Rect,
    /// A rectangle with half-round ends
    Oval,
    /// A rectangle with rounded corners
    RoundRect,
    /// Any other: drawn as its box
    Custom,
}

impl fmt::Display for PadShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Circle => "circle",
            Self::Rect => "rect",
            Self::Oval => "oval",
            Self::RoundRect => "roundrect",
            Self::Custom => "custom",
        })
    }
}

/// A labelled polygon of the Rooms or Blocks layers
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Region {
    /// The layer it is on
    pub layer: Layer,
    /// The side it is on
    #[serde(default)]
    pub side: Side,
    /// Its label, one line; several regions may share one
    pub label: String,
    /// Its corners in order; it closes from the last to the first
    pub points: Vec<Point>,
}

/// The file as written: the snapshot and its format
#[derive(Deserialize)]
struct File<S> {
    format: u32,
    #[serde(flatten)]
    snapshot: S,
}

/// Why a footprint is refused
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FootprintFault {
    /// Its reference is no name
    Reference,
    /// Another footprint has its reference
    Twice,
    /// Its body's `min` is not below its `max` in both coordinates
    Body,
    /// It holds pads but is no connector
    Pads,
    /// Its outline has fewer than 3 points
    Outline,
}

/// Why a region is refused
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionFault {
    /// Its label is blank or spans lines
    Label,
    /// It has fewer than 3 points
    Points,
}

/// Why a text is no snapshot
#[derive(Debug)]
pub enum SnapshotError {
    /// The text is longer than [`FILE_BYTES_MAX`]
    TooLarge,
    /// TOML syntax, a missing key, a value of the wrong type
    Parse(toml::de::Error),
    /// A `format` other than [`FORMAT`]
    Format {
        /// The format as written
        found: u32,
    },
    /// A `board` that is blank
    Board,
    /// A `sha256` that is no 64 lowercase hex digits
    Sha256 {
        /// As written
        found: String,
    },
    /// More of a kind than its limit
    TooMany {
        /// What
        what: &'static str,
        /// The limit
        max: usize,
    },
    /// A coordinate that is no finite number within [`super::MM_MAX`], or a size not above zero
    Number {
        /// Where
        at: String,
    },
    /// A loop with too few edges, or whose last edge does not end at its start
    Loop {
        /// Which: `outline`, or `cutout N` counted from 1
        which: String,
    },
    /// A footprint that is refused
    Footprint {
        /// Its reference as written
        reference: String,
        /// Why
        fault: FootprintFault,
    },
    /// A region that is refused
    Region {
        /// Its place in the file, counted from 1
        index: usize,
        /// Why
        fault: RegionFault,
    },
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "a board snapshot is {FILE_BYTES_MAX} bytes at most"),
            Self::Parse(e) => write!(f, "{e}"),
            Self::Format { found } => write!(
                f,
                "format {found} is not the board snapshot's format {FORMAT}: pull it again with this kit's `vz board pull`"
            ),
            Self::Board => write!(f, "`board` is blank: the snapshot names no board file"),
            Self::Sha256 { found } => {
                write!(f, "sha256 \"{found}\" is no 64 lowercase hex digits")
            }
            Self::TooMany { what, max } => write!(f, "more than {max} {what}"),
            Self::Number { at } => write!(
                f,
                "{at}: a coordinate is a finite number of millimetres within {}, a size is above zero",
                super::MM_MAX.0
            ),
            Self::Loop { which } => write!(
                f,
                "{which}: a loop has 3 edges at least, or 2 with an arc, and its last edge ends at its start"
            ),
            Self::Footprint { reference, fault } => write!(f, "footprint \"{reference}\": {fault}"),
            Self::Region { index, fault } => write!(f, "region {index}: {fault}"),
        }
    }
}

impl fmt::Display for FootprintFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reference => write!(
                f,
                "a reference is ASCII letters, digits and `_.-`, {} at most",
                super::NAME_CHARS_MAX
            ),
            Self::Twice => write!(f, "two footprints have this reference"),
            Self::Body => write!(f, "its body's min is not below its max"),
            Self::Pads => write!(f, "it has pads but is no connector"),
            Self::Outline => write!(f, "its outline has fewer than 3 points"),
        }
    }
}

impl fmt::Display for RegionFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Label => write!(f, "its label is blank or spans lines"),
            Self::Points => write!(f, "a region has 3 points at least"),
        }
    }
}

impl std::error::Error for SnapshotError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(e) => Some(e),
            _ => None,
        }
    }
}

impl Snapshot {
    /// Parses a snapshot
    ///
    /// # Errors
    ///
    /// The text is too large, no snapshot or of another format, holds more of a kind than its limit, a number out
    /// of range, an open loop, or a malformed footprint or region.
    pub fn parse(text: &str) -> Result<Self, SnapshotError> {
        if text.len() > FILE_BYTES_MAX {
            return Err(SnapshotError::TooLarge);
        }
        let file: File<Self> = toml::from_str(text).map_err(SnapshotError::Parse)?;
        if file.format != FORMAT {
            return Err(SnapshotError::Format { found: file.format });
        }
        file.snapshot.check()?;
        Ok(file.snapshot)
    }

    /// The snapshot's file: one edge, pad or region per line, keys in the order of the layout above, defaults left
    /// out. [`Snapshot::parse`] reads it back the same.
    pub fn to_toml(&self) -> String {
        self.to_string()
    }

    /// Writes the snapshot's file into `w`
    fn write(&self, w: &mut impl fmt::Write) -> fmt::Result {
        writeln!(
            w,
            "format = {FORMAT}\nboard = {}\nsha256 = {}",
            Str(&self.board),
            Str(&self.sha256)
        )?;
        if !self.origin.is_zero() {
            writeln!(w, "origin = {}", Pt(self.origin))?;
        }
        w.write_str("\n[outline]\n")?;
        write_loop(w, &self.outline)?;
        for cutout in &self.cutouts {
            w.write_str("\n[[cutout]]\n")?;
            write_loop(w, cutout)?;
        }
        for hole in &self.holes {
            writeln!(
                w,
                "\n[[hole]]\nat = {}\ndiameter = {}",
                Pt(hole.at),
                Num(hole.diameter)
            )?;
        }
        for footprint in &self.footprints {
            write_footprint(w, footprint)?;
        }
        for region in &self.regions {
            write_region(w, region)?;
        }
        Ok(())
    }

    /// The footprint of a reference
    pub fn footprint(&self, reference: &str) -> Option<&Footprint> {
        self.footprints.iter().find(|f| f.reference == reference)
    }

    /// The distinct labels of a layer's regions, sorted
    pub fn labels(&self, layer: Layer) -> BTreeSet<&str> {
        self.regions
            .iter()
            .filter(|r| r.layer == layer)
            .map(|r| r.label.as_str())
            .collect()
    }

    fn check(&self) -> Result<(), SnapshotError> {
        self.check_header()?;
        if !self.origin.is_sane() {
            return Err(number("origin".to_owned()));
        }
        check_loop(&self.outline, "outline")?;
        for (i, cutout) in self.cutouts.iter().enumerate() {
            check_loop(cutout, &format!("cutout {}", i + 1))?;
        }
        for (i, hole) in self.holes.iter().enumerate() {
            if !hole.at.is_sane() || !hole.diameter.is_size() {
                return Err(number(format!("hole {}", i + 1)));
            }
        }
        let mut references = BTreeSet::new();
        for footprint in &self.footprints {
            check_footprint(footprint)?;
            if !references.insert(footprint.reference.as_str()) {
                return Err(SnapshotError::Footprint {
                    reference: footprint.reference.clone(),
                    fault: FootprintFault::Twice,
                });
            }
        }
        for (i, region) in self.regions.iter().enumerate() {
            check_region(i + 1, region)?;
        }
        Ok(())
    }

    /// Checks the board path, the hash and how many parts the snapshot holds
    fn check_header(&self) -> Result<(), SnapshotError> {
        if self.board.trim().is_empty() {
            return Err(SnapshotError::Board);
        }
        if self.sha256.len() != 64
            || !self
                .sha256
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
        {
            return Err(SnapshotError::Sha256 {
                found: self.sha256.clone(),
            });
        }
        for (what, len, max) in [
            ("footprints", self.footprints.len(), FOOTPRINTS_MAX),
            ("cutouts", self.cutouts.len(), PARTS_MAX),
            ("holes", self.holes.len(), PARTS_MAX),
            ("regions", self.regions.len(), PARTS_MAX),
        ] {
            if len > max {
                return Err(SnapshotError::TooMany { what, max });
            }
        }
        Ok(())
    }
}

/// The snapshot's file, as [`Snapshot::to_toml`] gives it
impl fmt::Display for Snapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f)
    }
}

/// A TOML basic string
struct Str<'a>(&'a str);

impl fmt::Display for Str<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for c in self.0.chars() {
            match c {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\t' => f.write_str("\\t")?,
                c if c.is_control() => write!(f, "\\u{:04X}", u32::from(c))?,
                c => f.write_char(c)?,
            }
        }
        f.write_char('"')
    }
}

/// A number as TOML writes a float: `0.0`, `2.54`, `1e-6`
struct Num(Mm);

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0.0)
    }
}

/// A point as `[x, y]`
struct Pt(Point);

impl fmt::Display for Pt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", Num(self.0.x), Num(self.0.y))
    }
}

fn write_loop(w: &mut impl fmt::Write, l: &Loop) -> fmt::Result {
    writeln!(w, "start = {}\nedges = [", Pt(l.start))?;
    for e in &l.edges {
        match e.mid {
            Some(mid) => writeln!(w, "  {{ to = {}, mid = {} }},", Pt(e.to), Pt(mid))?,
            None => writeln!(w, "  {{ to = {} }},", Pt(e.to))?,
        }
    }
    w.write_str("]\n")?;
    Ok(())
}

fn write_footprint(w: &mut impl fmt::Write, f: &Footprint) -> fmt::Result {
    writeln!(w, "\n[[footprint]]\nref = {}", Str(&f.reference))?;
    if !f.value.is_empty() {
        writeln!(w, "value = {}", Str(&f.value))?;
    }
    if !f.library.is_empty() {
        writeln!(w, "library = {}", Str(&f.library))?;
    }
    if f.side != Side::Front {
        writeln!(w, "side = \"{}\"", f.side)?;
    }
    writeln!(w, "at = {}", Pt(f.at))?;
    if f.rotation.0 != 0.0 {
        writeln!(w, "rotation = {:?}", f.rotation.0)?;
    }
    write_body(w, f)?;
    if f.connector {
        w.write_str("connector = true\n")?;
    }
    write_pads(w, &f.pads)
}

/// A footprint's `body` and `outline`, each when it has one
fn write_body(w: &mut impl fmt::Write, f: &Footprint) -> fmt::Result {
    if let Some(b) = f.body {
        writeln!(w, "body = [{}, {}]", Pt(b.min), Pt(b.max))?;
    }
    if !f.outline.is_empty() {
        let points: Vec<String> = f.outline.iter().map(|&p| Pt(p).to_string()).collect();
        writeln!(w, "outline = [{}]", points.join(", "))?;
    }
    Ok(())
}

/// A footprint's `pads`, one pad per line; nothing when it has none
fn write_pads(w: &mut impl fmt::Write, pads: &[Pad]) -> fmt::Result {
    if pads.is_empty() {
        return Ok(());
    }
    w.write_str("pads = [\n")?;
    for pad in pads {
        write_pad(w, pad)?;
    }
    w.write_str("]\n")
}

/// A pad as one line of its footprint's `pads`
fn write_pad(w: &mut impl fmt::Write, p: &Pad) -> fmt::Result {
    w.write_str("  { ")?;
    if !p.number.is_empty() {
        write!(w, "number = {}, ", Str(&p.number))?;
    }
    write!(
        w,
        "at = {}, size = [{}, {}], shape = \"{}\"",
        Pt(p.at),
        Num(p.size.width),
        Num(p.size.height),
        p.shape
    )?;
    if p.rotation.0 != 0.0 {
        write!(w, ", rotation = {:?}", p.rotation.0)?;
    }
    if let Some(d) = p.drill {
        write!(w, ", drill = {}", Num(d))?;
    }
    w.write_str(" },\n")
}

fn write_region(w: &mut impl fmt::Write, r: &Region) -> fmt::Result {
    writeln!(w, "\n[[region]]\nlayer = \"{}\"", r.layer)?;
    if r.side != Side::Front {
        writeln!(w, "side = \"{}\"", r.side)?;
    }
    write!(w, "label = {}\npoints = [", Str(&r.label))?;
    for (i, &p) in r.points.iter().enumerate() {
        let comma = if i == 0 { "" } else { ", " };
        write!(w, "{comma}{}", Pt(p))?;
    }
    w.write_str("]\n")
}

/// Checks region `index`, counted from 1
fn check_region(index: usize, region: &Region) -> Result<(), SnapshotError> {
    let fault = |fault| SnapshotError::Region { index, fault };
    if !is_line(&region.label) {
        return Err(fault(RegionFault::Label));
    }
    if region.points.len() < 3 {
        return Err(fault(RegionFault::Points));
    }
    if region.points.len() > POINTS_MAX {
        return Err(SnapshotError::TooMany {
            what: "points in a region",
            max: POINTS_MAX,
        });
    }
    if !region.points.iter().all(|p| p.is_sane()) {
        return Err(number(format!("region {index}")));
    }
    Ok(())
}

fn number(at: String) -> SnapshotError {
    SnapshotError::Number { at }
}

fn check_loop(l: &Loop, which: &str) -> Result<(), SnapshotError> {
    if l.edges.len() > POINTS_MAX {
        return Err(SnapshotError::TooMany {
            what: "edges in a loop",
            max: POINTS_MAX,
        });
    }
    let points = std::iter::once(l.start).chain(
        l.edges
            .iter()
            .flat_map(|e| std::iter::once(e.to).chain(e.mid)),
    );
    if !points.into_iter().all(Point::is_sane) {
        return Err(number(which.to_owned()));
    }
    let arc = l.edges.iter().any(|e| e.mid.is_some());
    let closed = l.edges.last().is_some_and(|e| e.to == l.start);
    if !closed || l.edges.len() < if arc { 2 } else { 3 } {
        return Err(SnapshotError::Loop {
            which: which.to_owned(),
        });
    }
    Ok(())
}

fn check_footprint(f: &Footprint) -> Result<(), SnapshotError> {
    let fault = |fault| SnapshotError::Footprint {
        reference: f.reference.clone(),
        fault,
    };
    if !is_name(&f.reference) {
        return Err(fault(FootprintFault::Reference));
    }
    let at = || number(format!("footprint {}", f.reference));
    if !f.at.is_sane() || !f.rotation.0.is_finite() {
        return Err(at());
    }
    if let Some(body) = f.body {
        if !body.min.is_sane() || !body.max.is_sane() {
            return Err(at());
        }
        if body.min.x >= body.max.x || body.min.y >= body.max.y {
            return Err(fault(FootprintFault::Body));
        }
    }
    if !f.pads.is_empty() && !f.connector {
        return Err(fault(FootprintFault::Pads));
    }
    if f.outline.len() > POINTS_MAX {
        return Err(SnapshotError::TooMany {
            what: "points of a footprint's outline",
            max: POINTS_MAX,
        });
    }
    if !f.outline.iter().copied().all(Point::is_sane) {
        return Err(at());
    }
    if (1..3).contains(&f.outline.len()) {
        return Err(fault(FootprintFault::Outline));
    }
    check_pads(f)
}

/// Checks the pads of footprint `f`
fn check_pads(f: &Footprint) -> Result<(), SnapshotError> {
    if f.pads.len() > PADS_MAX {
        return Err(SnapshotError::TooMany {
            what: "pads on a footprint",
            max: PADS_MAX,
        });
    }
    for pad in &f.pads {
        let sane = pad.at.is_sane()
            && pad.size.width.is_size()
            && pad.size.height.is_size()
            && pad.rotation.0.is_finite()
            && pad.drill.is_none_or(Mm::is_size);
        if !sane {
            return Err(number(format!(
                "footprint {} pad \"{}\"",
                f.reference, pad.number
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "format = 1\nboard = \"b.kicad_pcb\"\nsha256 = \"0000000000000000000000000000000000000000000000000000000000000000\"\n[outline]\nstart = [0.0, 0.0]\nedges = [{ to = [4.0, 0.0] }, { to = [4.0, 2.0] }, { to = [0.0, 0.0] }]\n";

    fn parse(rest: &str) -> Result<Snapshot, SnapshotError> {
        Snapshot::parse(&format!("{HEAD}{rest}"))
    }

    #[test]
    fn a_string_is_escaped_as_toml_takes_it() {
        assert_eq!(
            Str("a \"b\" \\ c\u{7f}").to_string(),
            "\"a \\\"b\\\" \\\\ c\\u007F\""
        );
        let mut s = parse("").unwrap();
        s.board = "tab\there \"quoted\" \u{1}".to_owned();
        assert_eq!(Snapshot::parse(&s.to_toml()).unwrap(), s);
    }

    #[test]
    fn a_bare_outline_reads() {
        let s = parse("later = 1\n").unwrap();
        assert_eq!(s.outline.edges.len(), 3);
        assert!(s.origin.is_zero());
        assert_eq!(s.footprints, []);
    }

    #[test]
    fn a_circle_is_two_arcs() {
        let circle = "[[cutout]]\nstart = [1.0, 1.0]\nedges = [{ to = [3.0, 1.0], mid = [2.0, 0.0] }, { to = [1.0, 1.0], mid = [2.0, 2.0] }]\n";
        assert_eq!(parse(circle).unwrap().cutouts.len(), 1);
        let one_arc =
            "[[cutout]]\nstart = [1.0, 1.0]\nedges = [{ to = [1.0, 1.0], mid = [2.0, 0.0] }]\n";
        assert!(matches!(
            parse(one_arc),
            Err(SnapshotError::Loop { which }) if which == "cutout 1"
        ));
    }

    #[test]
    fn malformed_snapshots_are_refused() {
        let fp = "[[footprint]]\nref = \"J1\"\nside = \"front\"\nat = [1.0, 1.0]\n";
        for (text, want) in [
            (HEAD.replace("format = 1", "format = 2"), "format 2"),
            (HEAD.replace("b.kicad_pcb", " "), "`board` is blank"),
            (HEAD.replace("0000\"", "000G\""), "no 64 lowercase hex"),
            (HEAD.replace("{ to = [4.0, 2.0] }, ", ""), "outline: a loop"),
            (
                HEAD.replace("[outline]", "origin = [nan, 0.0]\n[outline]"),
                "origin: a coordinate",
            ),
            (
                HEAD.replace("[0.0, 0.0] }]", "[0.0, 0.1] }]"),
                "outline: a loop",
            ),
            (
                HEAD.replace("4.0, 0.0", "nan, 0.0"),
                "outline: a coordinate",
            ),
            (format!("{HEAD}{fp}{fp}"), "two footprints"),
            (
                format!("{HEAD}{}", fp.replace("J1", "J 1")),
                "a reference is",
            ),
            (
                format!("{HEAD}{fp}body = [[1.0, -1.0], [-1.0, 1.0]]\n"),
                "body's min",
            ),
            (
                format!(
                    "{HEAD}{fp}pads = [{{ at = [0.0, 0.0], size = [1.0, 1.0], shape = \"rect\" }}]\n"
                ),
                "no connector",
            ),
            (
                format!(
                    "{HEAD}{fp}connector = true\npads = [{{ number = \"1\", at = [0.0, 0.0], size = [0.0, 1.0], shape = \"rect\" }}]\n"
                ),
                "footprint J1 pad \"1\": a coordinate",
            ),
            (
                format!("{HEAD}[[hole]]\nat = [1.0, 1.0]\ndiameter = -3.0\n"),
                "hole 1: a coordinate",
            ),
            (
                format!(
                    "{HEAD}[[region]]\nlayer = \"rooms\"\nside = \"back\"\nlabel = \"\"\npoints = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]\n"
                ),
                "region 1: its label",
            ),
            (
                format!(
                    "{HEAD}[[region]]\nlayer = \"blocks\"\nside = \"back\"\nlabel = \"A\"\npoints = [[0.0, 0.0], [1.0, 0.0]]\n"
                ),
                "region 1: a region has 3",
            ),
        ] {
            let e = Snapshot::parse(&text).unwrap_err().to_string();
            assert!(e.contains(want), "{text}\n{e}");
        }
    }

    #[test]
    fn too_many_footprints_are_refused() {
        let mut text = HEAD.to_owned();
        for i in 0..=FOOTPRINTS_MAX {
            text += "[[footprint]]\nside = \"back\"\nat = [1.0, 1.0]\nref = \"R";
            text += &i.to_string();
            text += "\"\n";
        }
        assert!(matches!(
            Snapshot::parse(&text),
            Err(SnapshotError::TooMany {
                what: "footprints",
                ..
            })
        ));
    }

    #[test]
    fn labels_are_distinct_per_layer() {
        let region = |layer: &str, label: &str| {
            format!(
                "[[region]]\nlayer = \"{layer}\"\nside = \"front\"\nlabel = \"{label}\"\npoints = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]\n"
            )
        };
        let s = parse(&format!(
            "{}{}{}",
            region("rooms", "Power"),
            region("rooms", "Power"),
            region("blocks", "MCU")
        ))
        .unwrap();
        assert_eq!(
            s.labels(Layer::Rooms).into_iter().collect::<Vec<_>>(),
            ["Power"]
        );
        assert_eq!(
            s.labels(Layer::Blocks).into_iter().collect::<Vec<_>>(),
            ["MCU"]
        );
    }
}
