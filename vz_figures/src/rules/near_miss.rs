//! The near-miss rule: lines of two items in one row or column that just miss each other.
//!
//! An item offers lines on each axis, compared like with like:
//!
//! - a text: its anchor and its baseline;
//! - a `rect`, `circle` or `ellipse` that holds a text, a diagram's node: its two edges and its centre. Of two
//!   boxes one inside the other that hold the same texts, only the outer one is a node: the inner one is a segment.
//!
//! Lines are not compared: a connector takes its place from the boxes it joins, and a plot's rules are data. Centres
//! that agree line two boxes up, but centres that just miss are no finding: on the books the rule was tuned on,
//! boxes of different sizes whose centres missed were never meant to line up.
//!
//! A shape without a text is a mark (a dot or bar of a plot, a pad of a board) whose place is data, not layout; so is
//! the place of a text within [`MARK_GAP_MAX`] of a mark, such as a bar's value.
//!
//! Texts are compared with texts of the same anchor, size, weight and font that sit alike, both inside a box or both
//! outside any: a box's title and the label over an arrow beside it are set apart on purpose, and so are an axis's
//! end-anchored tick label and a note beside it. Texts in two boxes are set from their boxes, so they are compared
//! only where the boxes share both edges: top and bottom in a row, left and right in a column. Boxes are compared
//! with boxes of the same element, edge with edge; a box inside another is padding, not alignment.
//!
//! Only neighbours are compared: two items at most [`NEAR_MISS_WINDOW`] apart, with nothing between them but lines.
//! A pair any of whose lines agree within half a [`STEP`] is lined up and says nothing, and so is one whose closest
//! lines are less than [`NEAR_MISS_MIN`] apart: the eye cannot tell them.

use super::{
    Figure, Finding, MARK_GAP_MAX, NEAR_MISS_MAX, NEAR_MISS_MIN, NEAR_MISS_WINDOW, Rule, STEP,
    inside, milli,
};
use draw_check::{Axis, Mark, Pt, Rect, sweep};
use vz_core::svg_geometry::{Anchor, Shape};

/// The kind of line a box's centre gives
const CENTRE: u8 = 1;

/// What may line up with what
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A text, by its anchor, font size in steps (`font`), weight and font, and whether it sits in a box
    Text {
        anchor: Anchor,
        font: i64,
        bold: bool,
        mono: bool,
        boxed: bool,
    },
    /// A box, by its element
    Box(Shape),
}

/// An item with the lines it offers on an axis, in [`STEP`]s
struct Liner {
    item: usize,
    class: Class,
    /// A text's box: its two edges on the axis, in steps
    frame: Option<(i64, i64)>,
    lines: Vec<Mark>,
}

/// A coordinate in [`STEP`]s: lines closer than half a step agree
fn step(v: f64) -> i64 {
    (v / STEP).round() as i64
}

/// A point in steps
fn at(x: f64, y: f64) -> Pt {
    Pt::new(step(x), step(y))
}

/// The lines each item offers on `axis`
fn liners(figure: &Figure<'_>, axis: Axis) -> Vec<Liner> {
    let mut out = Vec::new();
    for (i, item) in figure.geometry.items.iter().enumerate() {
        let b = item.bounds;
        let (class, frame, lines) = match (&item.text, item.shape) {
            (Some(_), _) if follows_mark(figure, i) => continue,
            (Some(text), _) => {
                let kind = match text.anchor {
                    Anchor::Start => 0,
                    Anchor::Middle => 1,
                    Anchor::End => 2,
                };
                let (x, y) = text.at;
                let kind = if axis == Axis::X { kind } else { 0 };
                let frame = figure.box_around(i).map(|s| {
                    let f = figure.geometry.items[s].bounds;
                    match axis {
                        Axis::X => (step(f.x0), step(f.x1)),
                        Axis::Y => (step(f.y0), step(f.y1)),
                    }
                });
                let class = Class::Text {
                    anchor: text.anchor,
                    font: step(text.font_px),
                    bold: text.bold,
                    mono: text.mono,
                    boxed: frame.is_some(),
                };
                (class, frame, vec![(kind, at(x, y))])
            }
            (None, shape @ (Shape::Rect | Shape::Circle | Shape::Ellipse)) if figure.is_node(i) => {
                let (cx, cy) = (f64::midpoint(b.x0, b.x1), f64::midpoint(b.y0, b.y1));
                let lines = vec![
                    (0, at(b.x0, b.y0)),
                    (CENTRE, at(cx, cy)),
                    (2, at(b.x1, b.y1)),
                ];
                (Class::Box(shape), None, lines)
            }
            (None, _) => continue,
        };
        out.push(Liner {
            item: i,
            class,
            frame,
            lines,
        });
    }
    out
}

/// Whether one box holds the other, edges included
fn holds(a: Rect, b: Rect) -> bool {
    inside(a, b) || inside(b, a)
}

/// Whether a text lies within [`MARK_GAP_MAX`] of a mark
fn follows_mark(figure: &Figure<'_>, t: usize) -> bool {
    let gap = milli(MARK_GAP_MAX);
    let tb = figure.boxes[t];
    (0..figure.boxes.len()).any(|m| figure.is_mark(m) && tb.separation(figure.boxes[m]) <= gap)
}

/// Whether an item other than a line lies between two items of one row or column
fn blocked(figure: &Figure<'_>, a: usize, b: usize, axis: Axis) -> bool {
    let (ab, bb) = (figure.boxes[a], figure.boxes[b]);
    if axis.apart(ab, bb) <= 0 {
        return false;
    }
    let (lo, hi) = (ab.union(bb).min, ab.union(bb).max);
    let strip = match axis {
        Axis::X => Rect::of(
            Pt::new(lo.x, ab.max.y.min(bb.max.y)),
            Pt::new(hi.x, ab.min.y.max(bb.min.y)),
        ),
        Axis::Y => Rect::of(
            Pt::new(ab.max.x.min(bb.max.x), lo.y),
            Pt::new(ab.min.x.max(bb.min.x), hi.y),
        ),
    };
    (0..figure.boxes.len()).any(|k| {
        let kb = figure.boxes[k];
        k != a
            && k != b
            && !figure.is_line(k)
            && !inside(kb, ab)
            && !inside(kb, bb)
            && strip.separation(kb) < 0
    })
}

/// Every pair of items whose lines just miss each other, on both axes
pub(super) fn find(figure: &Figure<'_>) -> Vec<Finding> {
    let snap = step(NEAR_MISS_MAX) + 1;
    let least = step(NEAR_MISS_MIN);
    let window = milli(NEAR_MISS_WINDOW);
    let mut out = Vec::new();
    for axis in [Axis::X, Axis::Y] {
        let liners = liners(figure, axis);
        let boxes: Vec<Rect> = liners.iter().map(|l| figure.boxes[l.item]).collect();
        let miss = |a: &Liner, b: &Liner| {
            let centre_counts = !matches!(a.class, Class::Box(_));
            axis.miss(&a.lines, &b.lines, snap, |k| k != CENTRE || centre_counts)
                .filter(|m| m.off >= least)
        };
        let hits = sweep(
            liners.len(),
            |i| i,
            |a, b| {
                liners[a].class != liners[b].class
                    || liners[a].frame != liners[b].frame
                    || axis.apart(boxes[a], boxes[b]) > window
                    || (matches!(liners[a].class, Class::Box(_)) && holds(boxes[a], boxes[b]))
            },
            |a, b| {
                miss(&liners[a], &liners[b])
                    .filter(|_| !blocked(figure, liners[a].item, liners[b].item, axis))
                    .map(|m| m.off)
            },
        );
        for hit in hits {
            let (a, b) = (&liners[hit.a], &liners[hit.b]);
            let Some(m) = miss(a, b) else { continue };
            let half = |v: i64| v as f64 * STEP;
            let detail = format!(
                "{} px off one {} ({} {} and {})",
                half(m.off),
                axis.line(),
                axis.name(),
                half(m.a),
                half(m.b)
            );
            out.push(figure.pair(Rule::NearMiss, a.item, b.item, detail));
        }
    }
    out
}
