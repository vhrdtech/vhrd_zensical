//! What a leader keeps clear of: the parts it does not name and the other leaders

use crate::geom::{Bx, P, edges, segment_distance, segment_enters, segments_distance};
use crate::layout::Map;
use crate::scene::{Kind, Thing};
use crate::svg::led_box;
use vz_core::board::diagram::Shape;

/// How near, in px, a leader passes a part it does not name, where the layout can keep it farther
pub(crate) const PART_CLEAR: f64 = 5.0;
/// How near, in px, two leaders run, where the layout can keep them farther
pub(crate) const LEADER_GAP: f64 = 8.0;
/// The longest, in px, a slanted run of a leader may be: a longer one reads as a line across the board
pub(crate) const SLANT_MAX: f64 = 120.0;

/// Whether segment `a`-`b` is slanted and longer than [`SLANT_MAX`]
pub(crate) fn long_slant(a: P, b: P) -> bool {
    let slanted = (a.x - b.x).abs() > 0.5 && (a.y - b.y).abs() > 0.5;
    slanted && a.distance(b) > SLANT_MAX
}
/// Nearer than this, in px, a line runs over a shape
const OVER: f64 = 0.5;

/// A shape a leader keeps clear of
#[derive(Clone, Copy, Debug)]
pub(crate) enum Keep {
    /// A part drawn as a box
    Box(Bx),
    /// A round part: its centre and drawn radius
    Round(P, f64),
    /// Another leader's straight run
    Line(P, P),
}

impl Keep {
    /// The drawn shape of thing `t` on the figure; none for a region
    pub(crate) fn part(t: &Thing, map: &Map) -> Option<Self> {
        let Kind::Part { body, shape, .. } = &t.kind else {
            return None;
        };
        let b = map.bx(*body);
        Some(match shape {
            Shape::Button => Self::Round(b.centre(), b.width().min(b.height()) / 2.0),
            Shape::Led => Self::Box(led_box(b)),
            Shape::Box | Shape::Shell | Shape::Pads => Self::Box(b),
        })
    }

    /// The same shape with each point moved by `f`
    pub(crate) fn moved(self, f: impl Fn(P) -> P) -> Self {
        match self {
            Self::Box(b) => Self::Box(Bx::around(b.corners().map(&f)).unwrap_or(b)),
            Self::Round(c, r) => Self::Round(f(c), r),
            Self::Line(a, b) => Self::Line(f(a), f(b)),
        }
    }

    /// How far segment `a`-`b` passes from the shape: none when it runs over it
    pub(crate) fn distance(self, a: P, b: P) -> f64 {
        match self {
            Self::Box(bx) if segment_enters(a, b, bx) => 0.0,
            Self::Box(bx) => {
                let corners = bx.corners();
                edges(&corners)
                    .map(|(c, d)| segments_distance(a, b, c, d))
                    .fold(f64::INFINITY, f64::min)
            }
            Self::Round(c, r) => {
                let d = segment_distance(a, b, c);
                if d < r { 0.0 } else { d - r }
            }
            Self::Line(c, d) => segments_distance(a, b, c, d),
        }
    }

    /// Whether segment `a`-`b` runs over the shape
    pub(crate) fn over(self, a: P, b: P) -> bool {
        self.distance(a, b) < OVER
    }

    /// Whether segment `a`-`b` passes nearer than the shape asks, without running over it
    pub(crate) fn near(self, a: P, b: P) -> bool {
        let d = self.distance(a, b);
        (OVER..self.clear()).contains(&d)
    }

    /// How far a leader keeps off it, where it can
    pub(crate) fn clear(self) -> f64 {
        match self {
            Self::Line(..) => LEADER_GAP,
            Self::Box(_) | Self::Round(..) => PART_CLEAR,
        }
    }

    /// Whether point `p` lies in the shape: a leader to a region inside a part must run over it
    pub(crate) fn holds(self, p: P) -> bool {
        match self {
            Self::Box(b) => (b.x0..=b.x1).contains(&p.x) && (b.y0..=b.y1).contains(&p.y),
            Self::Round(c, r) => c.distance(p) <= r,
            Self::Line(..) => false,
        }
    }

    /// The box a leader keeps out of, its clearance around it
    pub(crate) fn bx(self) -> Bx {
        let d = self.clear();
        match self {
            Self::Box(b) => b.grown(d),
            Self::Round(c, r) => Bx::new(c.x - r - d, c.y - r - d, c.x + r + d, c.y + r + d),
            Self::Line(a, b) => Bx::around([a, b])
                .unwrap_or(Bx::new(a.x, a.y, a.x, a.y))
                .grown(d),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_runs_over_passes_near_or_keeps_clear() {
        let dot = Keep::Round(P::new(0.0, 0.0), 2.0);
        assert!(dot.over(P::new(-5.0, 1.0), P::new(5.0, 1.0)));
        assert!(dot.near(P::new(-5.0, 4.0), P::new(5.0, 4.0)));
        assert!(!dot.near(P::new(-5.0, 8.0), P::new(5.0, 8.0)));
        let part = Keep::Box(Bx::new(0.0, 0.0, 4.0, 4.0));
        assert!(part.over(P::new(-1.0, 2.0), P::new(5.0, 2.0)));
        assert!(part.near(P::new(6.0, -2.0), P::new(6.0, 6.0)));
        let leader = Keep::Line(P::new(0.0, 0.0), P::new(0.0, 10.0));
        assert!(leader.over(P::new(-1.0, 5.0), P::new(1.0, 5.0)));
        assert!(leader.near(P::new(7.0, 0.0), P::new(7.0, 10.0)));
        assert!(!leader.near(P::new(9.0, 0.0), P::new(9.0, 10.0)));
    }
}
