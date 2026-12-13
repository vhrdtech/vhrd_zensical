//! The footprints: reference, place, body box and outline and a connector's pads, in each footprint's own
//! coordinates; and the board's holes.

use crate::{Note, mm, placed, point};
use erc_model::layout::{self as kicad, Geom, Layout, Pt};
use std::collections::BTreeSet;
use vz_core::board::Point;
use vz_core::board::snapshot::{Footprint, Hole, Pad, PadShape, Rect, Size};
use vz_core::board::{Deg, Side, is_name};

/// The footprints whose reference is a name, each reference once, and the holes, all in file order
pub(crate) fn footprints(
    layout: &Layout,
    origin: Pt,
    notes: &mut Vec<Note>,
) -> (Vec<Footprint>, Vec<Hole>) {
    let body_layers: Vec<&str> = layout
        .layers
        .iter()
        .filter(|l| {
            l.user_name
                .as_deref()
                .is_some_and(|n| BODY_LAYERS.contains(&n))
        })
        .map(|l| l.name.as_str())
        .collect();
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    let mut holes = Vec::new();
    for part in &layout.footprints {
        let pads: Vec<&kicad::Pad> = part.pads.iter().map(|&id| layout.pad(id)).collect();
        let connector = is_connector(part);
        holes.extend(
            pads.iter()
                .filter(|p| is_hole(part, connector, p))
                .filter_map(|p| hole(p, origin)),
        );
        if !is_name(&part.reference) {
            notes.push(Note::Reference {
                reference: part.reference.clone(),
            });
            continue;
        }
        if !taken.insert(part.reference.as_str()) {
            notes.push(Note::Twice {
                reference: part.reference.clone(),
            });
            continue;
        }
        let frame = Frame::of(part);
        let drawing = [
            Drawing::Layers(&body_layers),
            Drawing::Suffix(".Fab"),
            Drawing::Suffix(".CrtYd"),
        ]
        .into_iter()
        .find_map(|d| body(part, &frame, d));
        let (body, outline) = drawing.map_or((None, Vec::new()), |(b, o)| (Some(b), o));
        out.push(Footprint {
            reference: part.reference.clone(),
            value: part.value.clone(),
            library: part.lib_id.clone(),
            side: match part.side {
                kicad::Side::Front => Side::Front,
                kicad::Side::Back => Side::Back,
            },
            at: placed(part.at, origin),
            rotation: Deg(part.rotation),
            body,
            outline,
            connector,
            pads: if connector {
                pads.iter().map(|p| pad(p, &frame, part.rotation)).collect()
            } else {
                Vec::new()
            },
        });
    }
    (out, holes)
}

/// A connector: its library's nickname holds `Connector`, or its reference's letters are `J` or `P`
fn is_connector(f: &kicad::Footprint) -> bool {
    let nickname = f.lib_id.split_once(':').map_or("", |(lib, _)| lib);
    let letters: String = f
        .reference
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    nickname.contains("Connector") || matches!(letters.as_str(), "J" | "P")
}

/// A pad that is a hole of the board: a mounting hole's drilled pad, or an unplated pad of a part that is no
/// connector
fn is_hole(f: &kicad::Footprint, connector: bool, p: &kicad::Pad) -> bool {
    let name = f
        .lib_id
        .split_once(':')
        .map_or(f.lib_id.as_str(), |(_, n)| n);
    p.drill.is_some() && (name.contains("MountingHole") || !connector && p.kind == "np_thru_hole")
}

/// The hole of a drilled pad, from the place origin `origin`
fn hole(p: &kicad::Pad, origin: Pt) -> Option<Hole> {
    let d = p.drill?;
    let diameter = d.x.min(d.y);
    (diameter > 0).then(|| Hole {
        at: placed(p.at, origin),
        diameter: mm(diameter),
    })
}

/// A footprint's place: board points into its own coordinates
struct Frame {
    at: Pt,
    sin: f64,
    cos: f64,
}

impl Frame {
    fn of(f: &kicad::Footprint) -> Self {
        let (sin, cos) = f.rotation.to_radians().sin_cos();
        Self { at: f.at, sin, cos }
    }

    /// A board point in the footprint's coordinates, as nanometres (unrounded)
    fn local(&self, p: Pt) -> (f64, f64) {
        let (dx, dy) = ((p.x - self.at.x) as f64, (p.y - self.at.y) as f64);
        (dx * self.cos - dy * self.sin, dx * self.sin + dy * self.cos)
    }

    fn local_pt(&self, p: Pt) -> Pt {
        let (x, y) = self.local(p);
        Pt::new(x.round() as i64, y.round() as i64)
    }
}

/// The user names of the layers a library draws a part's body on, front and back
const BODY_LAYERS: [&str; 2] = ["Body.F", "Body.B"];

/// Points this close, in nanometres, are one
const SAME: f64 = 1_000.0;

/// The depth, in nanometres, of the deepest notch or tooth an outline drops: pins drawn on the body go
const DETAIL_MIN: f64 = 500_000.0;

/// The most points a notch or tooth an outline drops has
const NOTCH_POINTS_MAX: usize = 8;

/// The sine of the angle under which two segments run on as one straight edge
const STRAIGHT: f64 = 0.005;

/// The shortest side, in nanometres, of a body whose outline is kept: a smaller part shows as its box in a figure
const OUTLINE_SIDE_MIN: f64 = 3_000_000.0;

/// The layers a footprint's body is drawn on
#[derive(Clone, Copy)]
enum Drawing<'a> {
    /// Those whose name ends so: `.Fab`, `.CrtYd`
    Suffix(&'static str),
    /// These by name
    Layers(&'a [&'a str]),
}

impl Drawing<'_> {
    fn holds(self, layer: &str) -> bool {
        match self {
            Self::Suffix(s) => layer.ends_with(s),
            Self::Layers(names) => names.contains(&layer),
        }
    }
}

/// The box of the footprint's drawing on `layers`, and its outline when that is not the box and the box is at
/// least [`OUTLINE_SIDE_MIN`] on each side, in its own coordinates; none when it draws nothing there or its box has
/// no area. The outline is the largest loop without notches under [`DETAIL_MIN`], and the box is that outline's,
/// with whatever the drawing has outside it.
fn body(f: &kicad::Footprint, frame: &Frame, layers: Drawing<'_>) -> Option<(Rect, Vec<Point>)> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut pieces: Vec<Vec<(f64, f64)>> = Vec::new();
    for g in f.graphics.iter().filter(|g| layers.holds(&g.layer)) {
        match &g.geom {
            Geom::Line(a, b) => pieces.push(vec![frame.local(*a), frame.local(*b)]),
            Geom::Rect(a, b) => {
                let corners =
                    [*a, Pt::new(b.x, a.y), *b, Pt::new(a.x, b.y)].map(|p| frame.local(p));
                points.extend(corners);
                pieces.push(vec![
                    corners[0], corners[1], corners[2], corners[3], corners[0],
                ]);
            }
            Geom::Circle { center, radius } => {
                let (x, y) = frame.local(*center);
                let r = *radius as f64;
                points.extend([(x - r, y - r), (x + r, y + r)]);
            }
            Geom::Arc { start, mid, end } => {
                let (s, m, e) = (frame.local(*start), frame.local(*mid), frame.local(*end));
                points.extend(arc_box(s, m, e));
                pieces.push(vec![s, m, e]);
            }
            Geom::Poly(p) => {
                let mut ring: Vec<(f64, f64)> = p.iter().map(|p| frame.local(*p)).collect();
                if let Some(&first) = ring.first() {
                    ring.push(first);
                }
                pieces.push(ring);
            }
            Geom::Bezier(c) => {
                points.extend(c.iter().map(|p| frame.local(*p)));
                pieces.push(vec![frame.local(c[0]), frame.local(c[3])]);
            }
        }
    }
    points.extend(pieces.iter().flatten().copied());
    let largest = loops(pieces)
        .into_iter()
        .filter(|l| area(l) > 0.0)
        .max_by(|a, b| area(a).total_cmp(&area(b)));
    // the largest loop without its small notches; the box keeps what lies outside that loop
    let (shape, outer) = match largest {
        Some(l) => {
            let (lo, hi) = bounds(l.iter().copied())?;
            let shape = Some(simplify(&l, DETAIL_MIN))
                .filter(|s| area(s) > 0.0)
                .unwrap_or(l);
            let outer: Vec<(f64, f64)> = points
                .into_iter()
                .filter(|p| {
                    !(lo.0 - SAME..=hi.0 + SAME).contains(&p.0)
                        || !(lo.1 - SAME..=hi.1 + SAME).contains(&p.1)
                })
                .collect();
            (shape, outer)
        }
        None => (Vec::new(), points),
    };
    let (min, max) = bounds(shape.iter().chain(&outer).copied())?;
    let nm = |v: f64| mm(v.round() as i64);
    let at = |(x, y): (f64, f64)| Point { x: nm(x), y: nm(y) };
    let rect = Rect {
        min: at(min),
        max: at(max),
    };
    if !(rect.min.x < rect.max.x && rect.min.y < rect.max.y) {
        return None;
    }
    let outline = Some(shape)
        .filter(|l| l.len() >= 3 && !is_box(l, min, max))
        .filter(|_| (max.0 - min.0).min(max.1 - min.1) >= OUTLINE_SIDE_MIN)
        .map(|l| l.into_iter().map(at).collect())
        .unwrap_or_default();
    Some((rect, outline))
}

/// The least and greatest corner of points; none without points
fn bounds(points: impl Iterator<Item = (f64, f64)>) -> Option<((f64, f64), (f64, f64))> {
    points.fold(None, |b, (x, y)| {
        let ((x0, y0), (x1, y1)) = b.unwrap_or(((x, y), (x, y)));
        Some(((x0.min(x), y0.min(y)), (x1.max(x), y1.max(y))))
    })
}

/// A closed loop without its notches and teeth: a run of at most [`NOTCH_POINTS_MAX`] points that leaves a straight
/// edge, stays within `depth` of it and comes back to it within twice `depth`; then without points in the middle of a straight edge. A step, which
/// does not come back to its edge, stays.
fn simplify(ring: &[(f64, f64)], depth: f64) -> Vec<(f64, f64)> {
    let mut l = ring.to_vec();
    'again: loop {
        let n = l.len();
        for i in 0..n {
            for k in 1..=NOTCH_POINTS_MAX.min(n.saturating_sub(3)) {
                let at = |j: usize| l[(i + j) % n];
                let (before, a, d, after) = (l[(i + n - 1) % n], at(0), at(k + 1), at(k + 2));
                let narrow = (a.0 - d.0).hypot(a.1 - d.1) <= 2.0 * depth;
                let shallow = (1..=k).all(|j| line_distance(a, d, at(j)) <= depth);
                if narrow && shallow && (along(before, a, a, d) || along(a, d, d, after)) {
                    let gone: Vec<usize> = (1..=k).map(|j| (i + j) % n).collect();
                    l = (0..n).filter(|j| !gone.contains(j)).map(|j| l[j]).collect();
                    continue 'again;
                }
            }
        }
        break;
    }
    let n = l.len();
    (0..n)
        .filter(|&i| !along(l[(i + n - 1) % n], l[i], l[i], l[(i + 1) % n]))
        .map(|i| l[i])
        .collect()
}

/// Whether segment `c`-`d` runs on in the direction of segment `a`-`b`
fn along(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let (u, v) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1));
    if lu <= SAME || lv <= SAME {
        return false;
    }
    let cross = (u.0 * v.1 - u.1 * v.0) / (lu * lv);
    let dot = u.0 * v.0 + u.1 * v.1;
    cross.abs() <= STRAIGHT && dot > 0.0
}

/// How far point `p` lies from the segment `a`-`b`
fn line_distance(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (ux, uy) = (b.0 - a.0, b.1 - a.1);
    let len = ux * ux + uy * uy;
    let t = if len > 0.0 {
        (((p.0 - a.0) * ux + (p.1 - a.1) * uy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a.0 + t * ux - p.0).hypot(a.1 + t * uy - p.1)
}

fn same(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= SAME && (a.1 - b.1).abs() <= SAME
}

/// The closed loops the pieces make end to end, each without its closing point; pieces that close no loop are
/// left out
fn loops(mut pieces: Vec<Vec<(f64, f64)>>) -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    while let Some(mut path) = pieces.pop() {
        while let (Some(&start), Some(&end)) = (path.first(), path.last()) {
            if path.len() > 3 && same(start, end) {
                path.pop();
                out.push(path);
                break;
            }
            let Some(i) = pieces.iter().position(|p| {
                p.first().is_some_and(|&a| same(a, end)) || p.last().is_some_and(|&b| same(b, end))
            }) else {
                break;
            };
            let mut next = pieces.swap_remove(i);
            if !next.first().is_some_and(|&a| same(a, end)) {
                next.reverse();
            }
            path.extend(next.into_iter().skip(1));
        }
    }
    out
}

/// The area a loop encloses
fn area(l: &[(f64, f64)]) -> f64 {
    let n = l.len();
    (0..n)
        .map(|i| {
            let (a, b) = (l[i], l[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Whether a loop is the box from `min` to `max`, a corner cut or not: five points at most, each on its edges
fn is_box(l: &[(f64, f64)], min: (f64, f64), max: (f64, f64)) -> bool {
    let on = |v: f64, a: f64, b: f64| (v - a).abs() <= SAME || (v - b).abs() <= SAME;
    l.len() <= 5
        && l.iter()
            .all(|&(x, y)| on(x, min.0, max.0) || on(y, min.1, max.1))
}

/// The points that bound an arc: its ends, and each point of its circle due left, right, up or down that the arc
/// passes
fn arc_box(s: (f64, f64), m: (f64, f64), e: (f64, f64)) -> Vec<(f64, f64)> {
    let mut out = vec![s, e];
    let d = 2.0 * (s.0 * (m.1 - e.1) + m.0 * (e.1 - s.1) + e.0 * (s.1 - m.1));
    if d.abs() < f64::EPSILON {
        // three points on a line: the arc is that line
        out.push(m);
        return out;
    }
    let sq = |p: (f64, f64)| p.0 * p.0 + p.1 * p.1;
    let cx = (sq(s) * (m.1 - e.1) + sq(m) * (e.1 - s.1) + sq(e) * (s.1 - m.1)) / d;
    let cy = (sq(s) * (e.0 - m.0) + sq(m) * (s.0 - e.0) + sq(e) * (m.0 - s.0)) / d;
    let r = (s.0 - cx).hypot(s.1 - cy);
    let angle = |p: (f64, f64)| (p.1 - cy).atan2(p.0 - cx);
    let (a0, am, a1) = (angle(s), angle(m), angle(e));
    let tau = std::f64::consts::TAU;
    // the sweep from the start through the middle, as a turn of this sign
    let ccw = (am - a0).rem_euclid(tau) < (a1 - a0).rem_euclid(tau);
    let sweep = if ccw {
        (a1 - a0).rem_euclid(tau)
    } else {
        (a0 - a1).rem_euclid(tau)
    };
    for k in 0..4 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_2;
        let from_start = if ccw {
            (a - a0).rem_euclid(tau)
        } else {
            (a0 - a).rem_euclid(tau)
        };
        if from_start <= sweep {
            out.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    out
}

/// A connector's pad in its footprint's coordinates; `rotation` is the footprint's
fn pad(p: &kicad::Pad, frame: &Frame, rotation: f64) -> Pad {
    Pad {
        number: p.number.clone(),
        at: point(frame.local_pt(p.at)),
        size: Size {
            width: mm(p.size.x),
            height: mm(p.size.y),
        },
        shape: match p.shape.as_str() {
            "circle" => PadShape::Circle,
            "rect" => PadShape::Rect,
            "oval" => PadShape::Oval,
            "roundrect" => PadShape::RoundRect,
            _ => PadShape::Custom,
        },
        rotation: Deg((p.rotation - rotation).rem_euclid(360.0)),
        drill: p.drill.map(|d| d.x.min(d.y)).filter(|&d| d > 0).map(mm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_undoes_the_placement() {
        let frame = Frame {
            at: Pt::new(10, 20),
            sin: 1.0,
            cos: 0.0,
        };
        // KiCad's placement at 90 degrees maps (1, 0) to (0, -1)
        assert_eq!(frame.local_pt(Pt::new(10, 19)), Pt::new(1, 0));
    }

    #[test]
    fn an_arc_box_takes_the_extremes_it_passes() {
        // the top half of the unit circle, y down: from the left over the top to the right
        let b = arc_box((-1.0, 0.0), (0.0, -1.0), (1.0, 0.0));
        let min_y = b.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let max_y = b.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        assert!((min_y + 1.0).abs() < 1e-9, "{b:?}");
        assert!(max_y.abs() < 1e-9, "{b:?}");
    }

    #[test]
    fn an_outline_drops_its_pin_teeth_and_keeps_its_steps_and_wide_edges() {
        let mm = |x: f64, y: f64| (x * 1e6, y * 1e6);
        // a 9 x 8 mm body: two 0.38 mm pin teeth along its top, a 0.55 mm step on its left, a 0.25 mm wide shelf
        // along its bottom
        let ring = [
            (4.5, -4.0),
            (1.2, -4.0),
            (1.2, -4.38),
            (1.0, -4.38),
            (1.0, -4.0),
            (0.6, -4.0),
            (0.6, -4.38),
            (0.4, -4.38),
            (0.4, -4.0),
            (-4.5, -4.0),
            (-4.5, 0.0),
            (-3.95, 0.0),
            (-3.95, 4.0),
            (-2.0, 4.0),
            (-2.0, 4.25),
            (2.0, 4.25),
            (2.0, 4.0),
            (4.5, 4.0),
        ]
        .map(|(x, y)| mm(x, y));
        let kept = simplify(&ring, DETAIL_MIN);
        let expected = [
            (4.5, -4.0),
            (-4.5, -4.0),
            (-4.5, 0.0),
            (-3.95, 0.0),
            (-3.95, 4.0),
            (-2.0, 4.0),
            (-2.0, 4.25),
            (2.0, 4.25),
            (2.0, 4.0),
            (4.5, 4.0),
        ]
        .map(|(x, y)| mm(x, y));
        assert_eq!(kept, expected);
    }
}
