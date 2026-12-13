//! A board diagram's snapshot ([`vz_core::board::snapshot`]) pulled from a `KiCad` board.
//!
//! [`pull`] reads a `.kicad_pcb` of `KiCad` 8, 9 or 10 through `better_erc`'s reader (`erc_kicad`) and takes from it
//! what a board diagram draws:
//!
//! - the outline and cutouts: the lines, arcs, rectangles, circles, polygons and curves of `Edge.Cuts`, the
//!   footprints' included, joined end to end into closed loops; the loop with the largest box is the outline;
//! - every footprint whose reference is a name: its body from its drawing on a layer named `Body.F` or `Body.B`,
//!   else its fab drawing, else its courtyard, in its own coordinates: its largest closed loop as the outline,
//!   without notches and pin teeth under 0.5 mm, unless that is the box, a corner cut or not, or the box's shorter
//!   side is under 3 mm; the box is that loop's, with whatever the drawing has outside it;
//! - the pads of connectors: footprints of a library whose nickname holds `Connector`, or whose reference starts
//!   with the letters `J` or `P` alone;
//! - holes: the drilled pads of mounting holes (a footprint whose name holds `MountingHole`), and the unplated
//!   pads of other footprints that are no connectors;
//! - regions: the polygons of the layers named `Rooms.F`, `Rooms.B`, `Blocks.F` and `Blocks.B`, each labelled by
//!   the one text of its layer that lies inside it.
//!
//! What it leaves out on the way (a footprint without a usable reference, a polygon without a label) comes back
//! as [`Note`]s. [`check`] compares a snapshot's hash with its board file, when that file is there.

mod footprints;
mod outline;
mod regions;

use erc_model::layout::{Nm, Pt};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use vz_core::board::snapshot::{Snapshot, SnapshotError};
use vz_core::board::{Layer, Mm, Point, Side};

/// A board file's size in bytes at most: a large board is about 10 MB
// spirit-level: allow(exact-units-quantity) a byte count passed to take(), next to std's u64 sizes
pub const BOARD_BYTES_MAX: u64 = 64 << 20;

/// Shapes on `Edge.Cuts` at most, the footprints' included
pub const EDGES_MAX: usize = 10_000;

/// A board read into a snapshot, and what was left out on the way
#[derive(Debug)]
pub struct Pulled {
    /// The snapshot
    pub snapshot: Snapshot,
    /// What the snapshot leaves out, and why
    pub notes: Vec<Note>,
}

/// Something of the board the snapshot leaves out
#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    /// A footprint whose reference is no name (`REF**`, blank)
    Reference {
        /// The reference as the board writes it
        reference: String,
    },
    /// A second footprint with a reference already taken
    Twice {
        /// The reference
        reference: String,
    },
    /// A polygon of a region layer with no label inside it
    Unlabelled {
        /// Its layer
        layer: Layer,
        /// Its side
        side: Side,
        /// Its first corner, in the board file's coordinates
        at: Point,
    },
    /// A polygon of a region layer with more than one label inside it
    Labels {
        /// Its layer
        layer: Layer,
        /// Its side
        side: Side,
        /// The labels, in file order
        labels: Vec<String>,
    },
    /// A label of a region layer inside no polygon
    Stray {
        /// Its layer
        layer: Layer,
        /// Its side
        side: Side,
        /// The label
        label: String,
    },
    /// A shape of a region layer that is no polygon: a line, an arc, a circle
    Shape {
        /// Its layer
        layer: Layer,
        /// Its side
        side: Side,
    },
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reference { reference } => {
                write!(
                    f,
                    "footprint \"{reference}\" left out: its reference is no name"
                )
            }
            Self::Twice { reference } => write!(
                f,
                "footprint \"{reference}\" left out: another footprint has this reference"
            ),
            Self::Unlabelled { layer, side, at } => {
                write!(
                    f,
                    "{layer} {side}: the polygon at {at} mm (board file) has no label inside it"
                )
            }
            Self::Labels {
                layer,
                side,
                labels,
            } => write!(
                f,
                "{layer} {side}: a polygon has {} labels inside it ({}): left out",
                labels.len(),
                labels.join(", ")
            ),
            Self::Stray { layer, side, label } => {
                write!(
                    f,
                    "{layer} {side}: the label \"{label}\" is inside no polygon"
                )
            }
            Self::Shape { layer, side } => {
                write!(f, "{layer} {side}: a shape that is no polygon left out")
            }
        }
    }
}

/// Why a board cannot be pulled, or a snapshot checked
#[derive(Debug)]
pub enum PullError {
    /// The board or the snapshot cannot be read
    Read {
        /// The file
        path: PathBuf,
        /// Why
        source: std::io::Error,
    },
    /// The board file is larger than [`BOARD_BYTES_MAX`]
    TooLarge {
        /// The file
        path: PathBuf,
    },
    /// The board file is no UTF-8 text
    Text {
        /// The file
        path: PathBuf,
        /// Why
        source: std::str::Utf8Error,
    },
    /// `erc_kicad` reads no board from the file
    Board(erc_model::ImportError),
    /// The board has no closed loop on `Edge.Cuts`
    NoOutline,
    /// A line or arc of `Edge.Cuts` whose end meets no other
    Open {
        /// The open end, in the board file's coordinates
        at: Point,
    },
    /// More shapes on `Edge.Cuts` than [`EDGES_MAX`]
    TooManyEdges,
    /// The snapshot as pulled, or as read for a check, is refused by its format
    Snapshot {
        /// The snapshot file
        path: PathBuf,
        /// Why
        source: SnapshotError,
    },
}

impl fmt::Display for PullError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, .. } => write!(f, "cannot read {}", path.display()),
            Self::TooLarge { path } => write!(
                f,
                "{}: a board file is {BOARD_BYTES_MAX} bytes at most",
                path.display()
            ),
            Self::Text { path, .. } => write!(f, "{}: no UTF-8 text", path.display()),
            Self::Board(e) => write!(f, "{e}"),
            Self::NoOutline => write!(f, "the board has no closed outline on Edge.Cuts"),
            Self::Open { at } => write!(
                f,
                "the outline on Edge.Cuts is open at {at} mm (board file): an edge ends there and meets no other"
            ),
            Self::TooManyEdges => write!(f, "more than {EDGES_MAX} shapes on Edge.Cuts"),
            Self::Snapshot { path, .. } => write!(f, "{}: no board snapshot", path.display()),
        }
    }
}

impl std::error::Error for PullError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Text { source, .. } => Some(source),
            Self::Board(e) => Some(e),
            Self::Snapshot { source, .. } => Some(source),
            Self::TooLarge { .. } | Self::NoOutline | Self::Open { .. } | Self::TooManyEdges => {
                None
            }
        }
    }
}

/// Reads `board` into a snapshot that names it relative to `snapshot`'s directory
///
/// # Errors
///
/// The board cannot be read, is too large, no text or no `KiCad` board, or its outline is missing or open.
pub fn pull(board: &Path, snapshot: &Path) -> Result<Pulled, PullError> {
    let bytes = read_board(board)?;
    let text = std::str::from_utf8(&bytes).map_err(|source| PullError::Text {
        path: board.to_owned(),
        source,
    })?;
    let name = board_name(board, snapshot);
    let (layout, _) = erc_kicad::pcb::read(text, &name).map_err(PullError::Board)?;
    let mut notes = Vec::new();
    let origin = place_origin(&layout);
    let (outline, cutouts) = outline::loops(&layout, origin)?;
    let (footprints, holes) = footprints::footprints(&layout, origin, &mut notes);
    let regions = regions::regions(&layout, origin, &mut notes);
    Ok(Pulled {
        snapshot: Snapshot {
            board: name,
            sha256: sha256(&bytes),
            origin: point(origin),
            outline,
            cutouts,
            holes,
            footprints,
            regions,
        },
        notes,
    })
}

/// The snapshot as its file holds it, checked against its format; `path` names it in an error
///
/// # Errors
///
/// The text is refused by the format: larger than its limit, more parts of a kind than it takes, a label or
/// reference it does not take.
pub fn to_toml(snapshot: &Snapshot, path: &Path) -> Result<String, PullError> {
    let text = snapshot.to_toml();
    Snapshot::parse(&text).map_err(|source| PullError::Snapshot {
        path: path.to_owned(),
        source,
    })?;
    Ok(text)
}

/// Whether a snapshot still holds its board
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    /// The board file has the snapshot's hash
    Fresh {
        /// The board file
        board: PathBuf,
    },
    /// The board file changed since the snapshot was pulled
    Stale {
        /// The board file
        board: PathBuf,
    },
    /// The board file is not there: nothing to compare with
    Unreachable {
        /// Where it was looked for
        board: PathBuf,
    },
}

/// Compares the snapshot at `snapshot` with its board: `board` when given, else the file its `board` key names,
/// relative to the snapshot's directory
///
/// # Errors
///
/// The snapshot cannot be read or is no snapshot; the board file is there but cannot be read.
pub fn check(snapshot: &Path, board: Option<&Path>) -> Result<Freshness, PullError> {
    let read = |source| PullError::Read {
        path: snapshot.to_owned(),
        source,
    };
    let file = std::fs::File::open(snapshot).map_err(read)?;
    let mut text = String::new();
    file.take(vz_core::FILE_BYTES_MAX as u64 + 1)
        .read_to_string(&mut text)
        .map_err(read)?;
    let s = Snapshot::parse(&text).map_err(|source| PullError::Snapshot {
        path: snapshot.to_owned(),
        source,
    })?;
    let board = match board {
        Some(b) => b.to_owned(),
        None => dir_of(snapshot).join(&s.board),
    };
    if !board.is_file() {
        return Ok(Freshness::Unreachable { board });
    }
    let bytes = read_board(&board)?;
    Ok(if sha256(&bytes) == s.sha256 {
        Freshness::Fresh { board }
    } else {
        Freshness::Stale { board }
    })
}

/// The board file's bytes, at most [`BOARD_BYTES_MAX`]
fn read_board(path: &Path) -> Result<Vec<u8>, PullError> {
    let read = |source| PullError::Read {
        path: path.to_owned(),
        source,
    };
    let file = std::fs::File::open(path).map_err(read)?;
    let mut bytes = Vec::new();
    file.take(BOARD_BYTES_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(read)?;
    if bytes.len() as u64 > BOARD_BYTES_MAX {
        return Err(PullError::TooLarge {
            path: path.to_owned(),
        });
    }
    Ok(bytes)
}

/// The SHA-256 of `data`, 64 lowercase hex digits
fn sha256(data: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(data)
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            write!(s, "{b:02x}").expect("writing to a String cannot fail");
            s
        })
}

/// The directory a file lies in; `.` for a bare file name
fn dir_of(file: &Path) -> &Path {
    match file.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// The board's path as the snapshot names it: relative to the snapshot's directory with `/` between its parts
/// when both resolve, else as given
fn board_name(board: &Path, snapshot: &Path) -> String {
    let resolved = board
        .canonicalize()
        .ok()
        .zip(dir_of(snapshot).canonicalize().ok());
    let path = match resolved {
        Some((b, d)) => relative(&d, &b),
        None => board.to_owned(),
    };
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// `to` relative to the directory `from`, both absolute
fn relative(from: &Path, to: &Path) -> PathBuf {
    let from: Vec<Component<'_>> = from.components().collect();
    let to: Vec<Component<'_>> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..from.len() {
        out.push("..");
    }
    for c in &to[common..] {
        out.push(c);
    }
    out
}

/// The board's place origin (`KiCad`'s drill and place file origin, `aux_axis_origin`); the file's own origin when
/// the board sets none
fn place_origin(layout: &erc_model::layout::Layout) -> Pt {
    layout
        .setup
        .iter()
        .find(|(k, _)| k == "aux_axis_origin")
        .and_then(|(_, v)| {
            let (x, y) = v.split_once(' ')?;
            Some(Pt::new(Nm::parse(x)?, Nm::parse(y)?))
        })
        .unwrap_or_default()
}

/// A board point in nanometres, from the place origin `origin`, in millimetres
fn placed(p: Pt, origin: Pt) -> Point {
    point(Pt::new(p.x - origin.x, p.y - origin.y))
}

/// Nanometres to millimetres
fn mm(nm: i64) -> Mm {
    Mm(nm as f64 / 1e6)
}

/// A point in nanometres as a point in millimetres
fn point(p: Pt) -> Point {
    Point {
        x: mm(p.x),
        y: mm(p.y),
    }
}

/// Layer and side of a region layer's user name
fn region_layer(user_name: &str) -> Option<(Layer, Side)> {
    Some(match user_name {
        "Rooms.F" => (Layer::Rooms, Side::Front),
        "Rooms.B" => (Layer::Rooms, Side::Back),
        "Blocks.F" => (Layer::Blocks, Side::Front),
        "Blocks.B" => (Layer::Blocks, Side::Back),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_relative_to_a_directory() {
        assert_eq!(
            relative(
                Path::new("/a/b/docs/figures"),
                Path::new("/a/hw/x.kicad_pcb")
            ),
            Path::new("../../../hw/x.kicad_pcb")
        );
        assert_eq!(
            relative(Path::new("/a"), Path::new("/a/x.kicad_pcb")),
            Path::new("x.kicad_pcb")
        );
    }

    #[test]
    fn the_hash_is_lowercase_hex() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn nanometres_print_as_millimetres() {
        assert_eq!(mm(129_017_500).0.to_string(), "129.0175");
        assert_eq!(mm(-2_540_000).0.to_string(), "-2.54");
    }
}
