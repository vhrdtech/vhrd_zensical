//! Board diagrams drawn as figures.
//!
//! [`render`] takes a board snapshot, its diagram file and a selection made from a view (which items show, which
//! are dim, which highlighted) and draws a stylized SVG of the kit's figure classes: the board's outline faint and
//! thin with its holes, Blocks-layer regions as tints with their names inside when they fit, and each part as a
//! clean shape at its body's true size and place: a connector's real outline, a header's pads inside its body, an
//! LED's body filled in its colour, a part named a button as a circle, any other part as its outline or a rounded
//! box. Every other caption sits just outside the board on the side nearest its item, with one straight leader
//! that keeps clear of other parts and leaders, where it can on another side; no two leaders cross and none runs
//! over 64 px: a part farther from every edge has its caption on the board right beside it. Text is measured
//! with the book font's tables, so the layout is the one the reader sees. Two sides sit side by side, the bottom
//! seen from below; a side with nothing selected is left out. The same input gives the same SVG on every platform.
//!
//! [`page`] draws the `/// board` blocks of a book's pages.

mod check;
mod clear;
mod geom;
mod layout;
pub mod page;
mod scene;
mod spread;
mod svg;
mod text;

pub use check::Fault;
pub use layout::{SCALE_MAX, SCALE_MIN, WIDTH_MAX};

use std::collections::BTreeSet;
use std::fmt;
use vz_core::board::Side;
use vz_core::board::diagram::{Diagram, Selection};
use vz_core::board::snapshot::Snapshot;
use vz_core::svg_geometry::TextMetrics;

/// A board view drawn
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    /// The SVG document
    pub svg: String,
    /// Its width in pixels, at most [`WIDTH_MAX`]
    pub width: f64,
    /// Its height in pixels
    pub height: f64,
    /// What the figure's own check found; empty for a good figure
    pub faults: Vec<Fault>,
    /// The selected footprints on no side the view draws, by reference
    pub off_side: BTreeSet<String>,
    /// The regions the diagram does not name whose captions fit nowhere inside them, left out, by caption
    pub uncaptioned: BTreeSet<String>,
}

/// Why a view cannot be drawn
#[derive(Clone, Debug, PartialEq)]
pub enum RenderError {
    /// The view draws no side
    NoSide,
    /// The board and its captions do not fit [`WIDTH_MAX`] above [`SCALE_MIN`]
    TooWide {
        /// The scale they would need, in pixels per millimetre
        scale: f64,
    },
    /// The captions beside one edge of a side do not fit, not even after moving
    Crowded {
        /// The side
        side: Side,
        /// The edge: top, bottom, left or right
        edge: &'static str,
    },
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSide => f.write_str("the view draws no side of the board"),
            Self::TooWide { scale } => write!(
                f,
                "the board and its captions need {scale:.2} px/mm to fit {WIDTH_MAX} px, less than {SCALE_MIN}"
            ),
            Self::Crowded { side, edge } => write!(
                f,
                "the captions at the {edge} of the {side} side do not fit; label fewer items or hide some"
            ),
        }
    }
}

impl std::error::Error for RenderError {}

/// Draws the items of `selection`, made by [`Diagram::select`] from `diagram` on `snapshot`, as a figure titled
/// `title`, text measured with `metrics`
///
/// # Errors
///
/// [`RenderError`] when the view draws no side, or its board and captions do not fit the figure's width.
pub fn render(
    snapshot: &Snapshot,
    diagram: &Diagram,
    selection: &Selection,
    metrics: &dyn TextMetrics,
    title: &str,
) -> Result<Figure, RenderError> {
    if selection.sides.is_empty() {
        return Err(RenderError::NoSide);
    }
    let mut scenes = scene::scenes(snapshot, diagram, selection);
    // a side with nothing selected is left out, while another side has something
    if scenes.iter().any(|s| !s.things.is_empty()) {
        scenes.retain(|s| !s.things.is_empty());
    }
    let titles: Vec<&str> = scenes.iter().map(|s| layout::title(s.side)).collect();
    let laid = layout::lay_out(&scenes, metrics, &titles)?;
    let svg = svg::write(&laid, title, &describe(&laid));
    Ok(Figure {
        svg,
        width: laid.width,
        height: laid.height,
        faults: check::check(&laid),
        off_side: scene::off_side(snapshot, selection),
        uncaptioned: laid
            .panels
            .iter()
            .flat_map(|p| p.uncaptioned.iter().cloned())
            .collect(),
    })
}

/// The figure's `<desc>`: what each side shows, by caption
fn describe(laid: &layout::Layout) -> String {
    let sides: Vec<String> = laid
        .panels
        .iter()
        .map(|p| {
            let names: Vec<&str> = p
                .scene
                .things
                .iter()
                .filter_map(|t| t.caption.as_ref().map(|c| c.text.as_str()))
                .collect();
            let side = layout::title(p.scene.side);
            if names.is_empty() {
                format!("{side}: the board.")
            } else {
                format!("{side}: {}.", names.join(", "))
            }
        })
        .collect();
    sides.join(" ")
}
