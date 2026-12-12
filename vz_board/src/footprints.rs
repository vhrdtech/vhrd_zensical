//! The footprints: reference, place, body box and a connector's pads, in each footprint's own coordinates; and the
//! board's holes.

use crate::{Note, mm, placed, point};
use erc_model::layout::{self as kicad, Geom, Layout, Pt};
use std::collections::BTreeSet;
use vz_core::board::snapshot::{Footprint, Hole, Pad, PadShape, Rect, Size};
use vz_core::board::{Deg, Side, is_name};

/// The footprints whose reference is a name, each reference once, and the holes, all in file order
pub(crate) fn footprints(
    layout: &Layout,
    origin: Pt,
    notes: &mut Vec<Note>,
) -> (Vec<Footprint>, Vec<Hole>) {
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
            body: body(part, &frame, ".Fab").or_else(|| body(part, &frame, ".CrtYd")),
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

/// The box of the footprint's drawing on its layer ending in `suffix` (`.Fab`, `.CrtYd`), in its own coordinates;
/// none when it draws nothing there or its box has no area
fn body(f: &kicad::Footprint, frame: &Frame, suffix: &str) -> Option<Rect> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    for g in f.graphics.iter().filter(|g| g.layer.ends_with(suffix)) {
        match &g.geom {
            Geom::Line(a, b) | Geom::Rect(a, b) => {
                points.extend([frame.local(*a), frame.local(*b)]);
                if matches!(g.geom, Geom::Rect(..)) {
                    points.extend([
                        frame.local(Pt::new(a.x, b.y)),
                        frame.local(Pt::new(b.x, a.y)),
                    ]);
                }
            }
            Geom::Circle { center, radius } => {
                let (x, y) = frame.local(*center);
                let r = *radius as f64;
                points.extend([(x - r, y - r), (x + r, y + r)]);
            }
            Geom::Arc { start, mid, end } => {
                points.extend(arc_box(
                    frame.local(*start),
                    frame.local(*mid),
                    frame.local(*end),
                ));
            }
            Geom::Poly(p) => points.extend(p.iter().map(|p| frame.local(*p))),
            Geom::Bezier(c) => points.extend(c.iter().map(|p| frame.local(*p))),
        }
    }
    let (mut min, mut max) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (x, y) in points {
        min = (min.0.min(x), min.1.min(y));
        max = (max.0.max(x), max.1.max(y));
    }
    let nm = |v: f64| mm(v.round() as i64);
    let rect = Rect {
        min: vz_core::board::Point {
            x: nm(min.0),
            y: nm(min.1),
        },
        max: vz_core::board::Point {
            x: nm(max.0),
            y: nm(max.1),
        },
    };
    (rect.min.x < rect.max.x && rect.min.y < rect.max.y).then_some(rect)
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
}
