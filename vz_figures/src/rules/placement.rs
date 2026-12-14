//! Where a text sits against the shapes around it: clear of a shape it is beside (`text-near-shape`), centred in its
//! box or in the slot between two shapes (`off-centre`), and on one baseline with the captions of the other parts of
//! its row (`caption-row`).
//!
//! A text within [`MARK_GAP_MAX`](super::MARK_GAP_MAX) of a mark, such as a pad's name or a bar's value, takes its
//! place from the mark and is left out of `off-centre` and `caption-row`.

use super::{
    CAPTION_GAP_MAX, CENTRE_OFF_MIN, CROWDED_STACK_MIN, Figure, Finding, NEAR_MISS_MAX,
    NEAR_MISS_MIN, NEAR_MISS_WINDOW, Rule, SHAPE_GAP_MIN, inside, milli, px,
};
use draw_check::{Axis, Pt, Rect, Shape};
use vz_core::svg_geometry::{Anchor, Shape as ShapeKind};

/// Texts outside a shape closer to its outline than [`SHAPE_GAP_MIN`] side by side or [`CROWDED_STACK_MIN`] above or
/// below it: a shape whose box holds the text is the `crowded` rule's, a line the text sits beside a connector's
/// label, neither of them here
pub(super) fn near_shape(figure: &Figure<'_>) -> Vec<Finding> {
    let mut out = Vec::new();
    for &t in &figure.texts {
        let tb = figure.boxes[t];
        let text_box = Shape::Box(tb);
        for (s, item) in figure.geometry.items.iter().enumerate() {
            let sb = figure.boxes[s];
            let min = if Axis::X.apart(sb, tb) < 0 {
                milli(SHAPE_GAP_MIN)
            } else {
                milli(CROWDED_STACK_MIN)
            };
            if item.text.is_some()
                || figure.is_line(s)
                || inside(sb, tb)
                || sb.separation(tb) >= min
            {
                continue;
            }
            let room = item
                .outline
                .iter()
                .flat_map(|o| o.pieces())
                .map(|(a, b)| {
                    text_box.separation(&Shape::Line {
                        a: Pt::new(milli(a.0), milli(a.1)),
                        b: Pt::new(milli(b.0), milli(b.1)),
                    })
                })
                .min();
            if let Some(room) = room.filter(|r| (0..min).contains(r)) {
                let detail = format!("{} from the shape's edge, {} at least", px(room), px(min));
                out.push(figure.pair(Rule::TextNearShape, t, s, detail));
            }
        }
    }
    out
}

/// Where a text sits in its row
enum Room {
    /// In a box, with nothing else beside it in the box: the room to the box's sides
    Box(i64, i64),
    /// In no box, between two shapes: the room to each
    Slot(i64, i64),
}

/// The room on the left and right of a text in its row: to the sides of the box it sits in when nothing else in the
/// box is beside it and the box holds only texts, else to the two boxes or circles nearest beside it when it sits in
/// no box and on no column of alike texts
fn room(figure: &Figure<'_>, t: usize) -> Option<Room> {
    let tb = figure.boxes[t];
    let frame = figure.box_around(t);
    match (frame, neighbours(figure, t, frame)?) {
        (Some(f), (None, None)) if holds_only_texts(figure, f) => {
            let fb = figure.boxes[f];
            Some(Room::Box(tb.min.x - fb.min.x, fb.max.x - tb.max.x))
        }
        (None, (Some(l), Some(r))) => {
            let node = |k: usize| {
                matches!(
                    figure.item(k).shape,
                    ShapeKind::Rect | ShapeKind::Circle | ShapeKind::Ellipse
                )
            };
            (node(l) && node(r) && !in_column(figure, t)).then(|| {
                Room::Slot(
                    tb.min.x - figure.boxes[l].max.x,
                    figure.boxes[r].min.x - tb.max.x,
                )
            })
        }
        _ => None,
    }
}

/// The nearest items on the left and on the right of a text in its row, within its frame when it has one; `None`
/// when something in the frame shares the text's columns, so the text is not alone in its row
fn neighbours(
    figure: &Figure<'_>,
    t: usize,
    frame: Option<usize>,
) -> Option<(Option<usize>, Option<usize>)> {
    let tb = figure.boxes[t];
    let beside = (0..figure.boxes.len()).filter(|k| {
        let kb = figure.boxes[*k];
        *k != t
            && Some(*k) != frame
            && Axis::X.apart(kb, tb) < 0
            && frame.is_none_or(|f| inside(figure.boxes[f], kb))
    });
    let (mut left, mut right): (Option<usize>, Option<usize>) = (None, None);
    for k in beside {
        let kb = figure.boxes[k];
        if kb.max.x <= tb.min.x {
            if left.is_none_or(|l| kb.max.x > figure.boxes[l].max.x) {
                left = Some(k);
            }
        } else if kb.min.x >= tb.max.x {
            if right.is_none_or(|r| kb.min.x < figure.boxes[r].min.x) {
                right = Some(k);
            }
        } else if frame.is_some() {
            return None;
        }
    }
    Some((left, right))
}

/// Whether a box holds nothing but texts: a label's box, whose text is centred in it, not a frame around parts
fn holds_only_texts(figure: &Figure<'_>, f: usize) -> bool {
    (0..figure.boxes.len()).all(|k| {
        k == f || figure.item(k).text.is_some() || !inside(figure.boxes[f], figure.boxes[k])
    })
}

/// Whether a text's anchor lines up with an alike text's: it is set to that column, not to the slot it sits in
fn in_column(figure: &Figure<'_>, t: usize) -> bool {
    let x = |i: usize| figure.item(i).text.as_ref().map(|text| milli(text.at.0));
    figure
        .texts
        .iter()
        .any(|&o| o != t && figure.alike(o, t) && x(o) == x(t))
}

/// Texts off the centre of the room they sit in by [`CENTRE_OFF_MIN`] or more: a text centred on its anchor alone in
/// its row of a box, up to [`NEAR_MISS_MAX`] off, past which it is set off on purpose; or a text in no box that fills
/// at least half the slot between two shapes
pub(super) fn off_centre(figure: &Figure<'_>) -> Vec<Finding> {
    let mut out = Vec::new();
    for &t in &figure.texts {
        let Some(text) = &figure.item(t).text else {
            continue;
        };
        if figure.follows_mark(t) {
            continue;
        }
        let width = figure.boxes[t].width();
        let (left, right, off_max) = match room(figure, t) {
            Some(Room::Box(l, r)) if text.anchor == Anchor::Middle => (l, r, milli(NEAR_MISS_MAX)),
            Some(Room::Slot(l, r)) if l + r <= width => (l, r, i64::MAX),
            _ => continue,
        };
        let off = (left - right).abs() / 2;
        if (milli(CENTRE_OFF_MIN)..=off_max).contains(&off) {
            let side = if left > right { "right" } else { "left" };
            let detail = format!(
                "{} {side} of the centre ({} on its left, {} on its right)",
                px(off),
                px(left),
                px(right)
            );
            out.push(Finding {
                rule: Rule::OffCentre,
                items: vec![t],
                names: vec![figure.name(t)],
                detail,
            });
        }
    }
    out
}

/// A caption and the part it names: the nearest item straight above or below it, a part at most [`CAPTION_GAP_MAX`]
/// away
struct Caption {
    text: usize,
    part: usize,
    /// Whether it sits below its part
    below: bool,
    baseline: i64,
}

/// The part a text is the caption of, on one side
fn part_of(figure: &Figure<'_>, t: usize, below: bool) -> Option<usize> {
    let tb = figure.boxes[t];
    let cx = tb.center().x;
    let gap = |kb: Rect| {
        if below {
            tb.min.y - kb.max.y
        } else {
            kb.min.y - tb.max.y
        }
    };
    let nearest = (0..figure.boxes.len())
        .filter(|k| {
            let kb = figure.boxes[*k];
            *k != t && kb.min.x <= cx && cx <= kb.max.x && gap(kb) >= 0
        })
        .min_by_key(|k| gap(figure.boxes[*k]))?;
    let near = is_part(figure, nearest) && gap(figure.boxes[nearest]) <= milli(CAPTION_GAP_MAX);
    near.then_some(nearest)
}

/// Whether an item is a part a caption can name: a shape, or a straight stroke that is not level, as a switch's
/// blade; a level line is a wire and a curve an arc, whose labels sit on them
fn is_part(figure: &Figure<'_>, k: usize) -> bool {
    let item = figure.item(k);
    if item.text.is_some() {
        return false;
    }
    if !figure.is_line(k) {
        return true;
    }
    let straight = matches!(item.outline.as_slice(), [one] if one.points.len() == 2);
    straight && figure.boxes[k].height() > 0
}

/// Every caption of a figure, below its part first
fn captions(figure: &Figure<'_>) -> Vec<Caption> {
    let mut out = Vec::new();
    for &t in &figure.texts {
        let Some(text) = &figure.item(t).text else {
            continue;
        };
        if figure.follows_mark(t) {
            continue;
        }
        for below in [true, false] {
            if let Some(part) = part_of(figure, t, below) {
                out.push(Caption {
                    text: t,
                    part,
                    below,
                    baseline: milli(text.at.1),
                });
                break;
            }
        }
    }
    out
}

/// Captions on one side of two parts in one row whose baselines differ by [`NEAR_MISS_MIN`] or more, but less than
/// [`CAPTION_GAP_MAX`], past which they are two rows: texts alike (size, weight, font, anchor) in the same box, at most
/// [`NEAR_MISS_WINDOW`] apart
pub(super) fn caption_row(figure: &Figure<'_>) -> Vec<Finding> {
    let captions = captions(figure);
    let mut out = Vec::new();
    for (i, a) in captions.iter().enumerate() {
        for b in &captions[i + 1..] {
            let (pa, pb) = (figure.boxes[a.part], figure.boxes[b.part]);
            let off = (a.baseline - b.baseline).abs();
            if a.part == b.part
                || a.below != b.below
                || Axis::X.apart(pa, pb) > 0
                || !figure.alike(a.text, b.text)
                || Axis::Y.apart(figure.boxes[a.text], figure.boxes[b.text])
                    > milli(NEAR_MISS_WINDOW)
                || off < milli(NEAR_MISS_MIN)
                || off >= milli(CAPTION_GAP_MAX)
            {
                continue;
            }
            let detail = format!(
                "captions of parts in one row, baselines {} apart (y {} and {})",
                px(off),
                px(a.baseline).trim_end_matches(" px"),
                px(b.baseline).trim_end_matches(" px")
            );
            out.push(figure.pair(Rule::CaptionRow, a.text, b.text, detail));
        }
    }
    out
}
