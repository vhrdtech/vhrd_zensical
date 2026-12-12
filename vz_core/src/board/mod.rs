//! Board diagrams: a circuit board drawn in a page as a stylized figure, from three files.
//!
//! | File | Written by | Holds |
//! |---|---|---|
//! | `NAME.board.toml`, the [`snapshot`] | `vz board pull`, from the `.kicad_pcb`; kept in git | the board's outline, holes, footprints, connector pads, and the labelled polygons of its Rooms and Blocks layers |
//! | `NAME.diagram.toml`, the [`diagram`] file | the author | the snapshot it draws, a book label and note per element, groups, sides and named views |
//! | a `/// board \| NAME` [`block`] in a page | the author | the diagram and view a figure shows, what it shows, hides, dims and highlights, its caption and label |
//!
//! A book build never reads the board file: the snapshot is the board as far as the book knows. Lengths are
//! millimetres from the board's place origin: x to the right, y down, as `KiCad` shows the board from its top.
//! Types and parsers only; the caller reads the files, bounded by [`crate::FILE_BYTES_MAX`].

pub mod block;
pub mod diagram;
pub mod snapshot;

use serde::{Deserialize, Serialize};
use std::fmt;

/// The end of a snapshot's file name
pub const SNAPSHOT_SUFFIX: &str = ".board.toml";

/// The end of a diagram file's name
pub const DIAGRAM_SUFFIX: &str = ".diagram.toml";

/// Built-in names a diagram's views and a page's blocks may use beside its own: every connector, every room,
/// every block region. Elements and groups never take them.
pub const SETS: [&str; 3] = ["connectors", "rooms", "blocks"];

/// A coordinate's or length's size in millimetres at most: a board is never ten metres across
pub const MM_MAX: Mm = Mm(10_000.0);

/// Characters of a name at most: a footprint reference, an element, a group, a view or a diagram
pub const NAME_CHARS_MAX: usize = 64;

/// A length or a coordinate in millimetres
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Mm(pub f64);

impl Mm {
    /// Whether it is a finite number within [`MM_MAX`] of zero
    pub fn is_sane(self) -> bool {
        self.0.is_finite() && self.0.abs() <= MM_MAX.0
    }

    /// Whether it is sane and above zero: a size
    pub fn is_size(self) -> bool {
        self.is_sane() && self.0 > 0.0
    }
}

/// An angle in degrees, counterclockwise as the board is seen from its top
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Deg(pub f64);

/// A point, written `[x, y]`
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[Mm; 2]", into = "[Mm; 2]")]
pub struct Point {
    /// To the right
    pub x: Mm,
    /// Down
    pub y: Mm,
}

impl From<[Mm; 2]> for Point {
    fn from([x, y]: [Mm; 2]) -> Self {
        Self { x, y }
    }
}

impl From<Point> for [Mm; 2] {
    fn from(p: Point) -> Self {
        [p.x, p.y]
    }
}

impl Point {
    /// Whether both coordinates are sane
    pub fn is_sane(self) -> bool {
        self.x.is_sane() && self.y.is_sane()
    }

    /// `[0, 0]`
    pub const fn zero() -> Self {
        Self {
            x: Mm(0.0),
            y: Mm(0.0),
        }
    }

    /// Whether it is `[0, 0]`; by reference, as serde's `skip_serializing_if` passes it
    pub fn is_zero(&self) -> bool {
        self.x.0 == 0.0 && self.y.0 == 0.0
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", self.x.0, self.y.0)
    }
}

/// A side of the board; the front unless written
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The top, the `F.` layers
    #[default]
    Front,
    /// The bottom, the `B.` layers
    Back,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Front => "front",
            Self::Back => "back",
        })
    }
}

/// The user layer a region was drawn on
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    /// `Rooms.F` and `Rooms.B`: one region per schematic sheet
    Rooms,
    /// `Blocks.F` and `Blocks.B`: one region per functional block
    Blocks,
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Rooms => "rooms",
            Self::Blocks => "blocks",
        })
    }
}

/// Whether `name` is a name: 1 to [`NAME_CHARS_MAX`] ASCII letters, digits and `_.-`
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_CHARS_MAX
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// Whether `text` is one line of text: not blank, no line break
pub(crate) fn is_line(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['\n', '\r'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_short_and_plain() {
        assert!(is_name("J401"));
        assert!(is_name("usb-hub_2.a"));
        assert!(!is_name(""));
        assert!(!is_name("USB Hub"));
        assert!(!is_name("a,b"));
        assert!(!is_name(&"a".repeat(NAME_CHARS_MAX + 1)));
    }

    #[test]
    fn a_length_is_finite_and_bounded() {
        assert!(Mm(-12.5).is_sane());
        assert!(!Mm(f64::NAN).is_sane());
        assert!(!Mm(f64::INFINITY).is_sane());
        assert!(!Mm(MM_MAX.0 + 1.0).is_sane());
        assert!(Mm(0.1).is_size());
        assert!(!Mm(0.0).is_size());
    }
}
