//! The board's edge: the shapes of `Edge.Cuts` joined end to end into closed loops.

use crate::{EDGES_MAX, PullError, placed, point};
use erc_model::layout::{Geom, Layout, Pt};
use vz_core::board::snapshot::{Edge, Loop};

/// Ends closer than this many nanometres meet: a footprint's rotated edge lands within a few of the board's
const MEET_NM: i64 = 1_000;

/// Straight pieces a curve's loop is drawn with
const CURVE_PIECES: usize = 16;

/// The layer of the board's edge
const EDGE_CUTS: &str = "Edge.Cuts";

/// One edge, in nanometres: from `from` to `to`, through `mid` when it is an arc
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    from: Pt,
    to: Pt,
    mid: Option<Pt>,
}

impl Piece {
    fn line(from: Pt, to: Pt) -> Self {
        Self {
            from,
            to,
            mid: None,
        }
    }

    fn reversed(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            mid: self.mid,
        }
    }
}

/// The outline (the loop with the largest box) and the cutouts, in file order
pub(crate) fn loops(layout: &Layout, origin: Pt) -> Result<(Loop, Vec<Loop>), PullError> {
    let shapes = layout
        .graphics
        .iter()
        .chain(layout.footprints.iter().flat_map(|f| &f.graphics))
        .filter(|s| s.layer == EDGE_CUTS);
    let mut closed: Vec<Vec<Piece>> = Vec::new();
    let mut open: Vec<Piece> = Vec::new();
    for (i, shape) in shapes.enumerate() {
        if i >= EDGES_MAX {
            return Err(PullError::TooManyEdges);
        }
        match &shape.geom {
            Geom::Line(a, b) => open.push(Piece::line(*a, *b)),
            Geom::Arc { start, mid, end } => open.push(Piece {
                from: *start,
                to: *end,
                mid: Some(*mid),
            }),
            Geom::Bezier(c) => open.extend(curve(c)),
            Geom::Rect(a, b) => closed.push(ring(&[*a, Pt::new(b.x, a.y), *b, Pt::new(a.x, b.y)])),
            Geom::Poly(p) if p.len() >= 3 => closed.push(ring(p)),
            Geom::Poly(_) => {}
            Geom::Circle { center, radius } => closed.push(circle(*center, *radius)),
        }
    }
    closed.extend(join(open)?);
    let mut loops: Vec<(i128, Loop)> = closed
        .iter()
        .map(|p| (area(p), to_loop(p, origin)))
        .collect();
    let outline = loops
        .iter()
        .enumerate()
        .max_by_key(|(i, (a, _))| (*a, std::cmp::Reverse(*i)))
        .map(|(i, _)| i)
        .ok_or(PullError::NoOutline)?;
    let (_, outline) = loops.remove(outline);
    Ok((outline, loops.into_iter().map(|(_, l)| l).collect()))
}

/// The closed polygon through `points`
fn ring(points: &[Pt]) -> Vec<Piece> {
    let next = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(next)
        .map(|(a, b)| Piece::line(*a, *b))
        .collect()
}

/// A circle as two arcs, from its leftmost point over its top
fn circle(c: Pt, r: i64) -> Vec<Piece> {
    let (left, right) = (Pt::new(c.x - r, c.y), Pt::new(c.x + r, c.y));
    vec![
        Piece {
            from: left,
            to: right,
            mid: Some(Pt::new(c.x, c.y - r)),
        },
        Piece {
            from: right,
            to: left,
            mid: Some(Pt::new(c.x, c.y + r)),
        },
    ]
}

/// A cubic Bézier curve as [`CURVE_PIECES`] lines
fn curve(c: &[Pt; 4]) -> Vec<Piece> {
    let at = |t: f64| {
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let sum = |f: fn(&Pt) -> i64| {
            c.iter()
                .zip(w)
                .map(|(p, w)| f(p) as f64 * w)
                .sum::<f64>()
                .round() as i64
        };
        Pt::new(sum(|p| p.x), sum(|p| p.y))
    };
    let mut points: Vec<Pt> = (0..=CURVE_PIECES)
        .map(|i| at(i as f64 / CURVE_PIECES as f64))
        .collect();
    // the ends exactly as written, so they meet their neighbours
    points[0] = c[0];
    points[CURVE_PIECES] = c[3];
    points.windows(2).map(|w| Piece::line(w[0], w[1])).collect()
}

fn meets(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() <= MEET_NM && (a.y - b.y).abs() <= MEET_NM
}

/// Joins lines and arcs into closed loops, each started at the first piece not yet used, in file order
fn join(mut pieces: Vec<Piece>) -> Result<Vec<Vec<Piece>>, PullError> {
    let mut loops = Vec::new();
    while !pieces.is_empty() {
        let first = pieces.remove(0);
        let mut chain = vec![first];
        let mut end = first.to;
        while !meets(end, first.from) {
            let next = pieces
                .iter()
                .position(|p| meets(p.from, end) || meets(p.to, end));
            let Some(i) = next else {
                return Err(PullError::Open { at: point(end) });
            };
            let p = pieces.remove(i);
            let p = if meets(p.from, end) { p } else { p.reversed() };
            // each piece starts exactly where the one before it ends
            let p = Piece { from: end, ..p };
            end = p.to;
            chain.push(p);
        }
        let last = chain.len() - 1;
        chain[last].to = first.from;
        loops.push(chain);
    }
    Ok(loops)
}

/// The area of a loop's box, in square nanometres
fn area(pieces: &[Piece]) -> i128 {
    let points = pieces
        .iter()
        .flat_map(|p| std::iter::once(p.from).chain(p.mid));
    let (mut min, mut max) = (Pt::new(i64::MAX, i64::MAX), Pt::new(i64::MIN, i64::MIN));
    for p in points {
        min = Pt::new(min.x.min(p.x), min.y.min(p.y));
        max = Pt::new(max.x.max(p.x), max.y.max(p.y));
    }
    i128::from(max.x - min.x) * i128::from(max.y - min.y)
}

/// A loop's pieces from the place origin `origin`
fn to_loop(pieces: &[Piece], origin: Pt) -> Loop {
    Loop {
        start: placed(pieces[0].from, origin),
        edges: pieces
            .iter()
            .map(|p| Edge {
                to: placed(p.to, origin),
                mid: p.mid.map(|m| placed(m, origin)),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(x: i64, y: i64) -> Pt {
        Pt::new(x * 1_000_000, y * 1_000_000)
    }

    #[test]
    fn lines_in_any_order_and_direction_close() {
        let pieces = vec![
            Piece::line(mm(0, 0), mm(10, 0)),
            Piece::line(mm(0, 5), mm(10, 5)),
            Piece::line(mm(0, 5), Pt::new(0, 400)),
            Piece::line(mm(10, 0), mm(10, 5)),
        ];
        let loops = join(pieces).unwrap();
        assert_eq!(loops.len(), 1);
        let l = to_loop(&loops[0], Pt::new(0, 0));
        assert_eq!(l.edges.len(), 4);
        assert_eq!(l.edges[3].to, l.start);
    }

    #[test]
    fn an_open_end_is_named() {
        let pieces = vec![
            Piece::line(mm(0, 0), mm(10, 0)),
            Piece::line(mm(10, 0), mm(10, 5)),
        ];
        let e = join(pieces).unwrap_err();
        assert_eq!(
            e.to_string(),
            "the outline on Edge.Cuts is open at [10, 5] mm (board file): an edge ends there and meets no other"
        );
    }

    #[test]
    fn a_circle_is_a_loop_of_two_arcs() {
        let c = circle(mm(5, 5), 2_000_000);
        let l = to_loop(&c, mm(5, 5));
        assert_eq!(l.start.x.0, -2.0);
        assert_eq!(l.edges.len(), 2);
        assert_eq!(l.edges[1].to, l.start);
        assert_eq!(area(&c), 4_000_000i128 * 4_000_000);
    }

    #[test]
    fn a_curve_keeps_its_ends() {
        let p = curve(&[mm(0, 0), mm(0, 4), mm(4, 4), mm(4, 0)]);
        assert_eq!(p.len(), CURVE_PIECES);
        assert_eq!(p[0].from, mm(0, 0));
        assert_eq!(p[CURVE_PIECES - 1].to, mm(4, 0));
    }
}
