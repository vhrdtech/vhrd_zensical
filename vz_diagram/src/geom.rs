//! Plane geometry in floating point: points, boxes, polygons, rays and arcs, in millimetres or pixels alike

/// A point; y grows downwards
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct P {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl P {
    pub(crate) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn minus(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }

    pub(crate) fn distance(self, o: Self) -> f64 {
        libm::hypot(self.x - o.x, self.y - o.y)
    }
}

/// An axis-aligned box
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bx {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
}

impl Bx {
    pub(crate) const fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// The box around points; `None` without any
    pub(crate) fn around(points: impl IntoIterator<Item = P>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        Some(
            points.fold(Self::new(first.x, first.y, first.x, first.y), |b, p| {
                Self::new(b.x0.min(p.x), b.y0.min(p.y), b.x1.max(p.x), b.y1.max(p.y))
            }),
        )
    }

    pub(crate) fn union(self, o: Self) -> Self {
        Self::new(
            self.x0.min(o.x0),
            self.y0.min(o.y0),
            self.x1.max(o.x1),
            self.y1.max(o.y1),
        )
    }

    pub(crate) fn grown(self, d: f64) -> Self {
        Self::new(self.x0 - d, self.y0 - d, self.x1 + d, self.y1 + d)
    }

    pub(crate) fn width(self) -> f64 {
        self.x1 - self.x0
    }

    pub(crate) fn height(self) -> f64 {
        self.y1 - self.y0
    }

    pub(crate) fn centre(self) -> P {
        P::new(
            f64::midpoint(self.x0, self.x1),
            f64::midpoint(self.y0, self.y1),
        )
    }

    /// Whether the two share area; boxes that only touch do not
    pub(crate) fn overlaps(self, o: Self) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }

    /// Whether `o` lies inside, edges included
    pub(crate) fn holds(self, o: Self) -> bool {
        self.x0 <= o.x0 && o.x1 <= self.x1 && self.y0 <= o.y0 && o.y1 <= self.y1
    }

    /// The corners, clockwise on screen from the top left
    pub(crate) fn corners(self) -> [P; 4] {
        [
            P::new(self.x0, self.y0),
            P::new(self.x1, self.y0),
            P::new(self.x1, self.y1),
            P::new(self.x0, self.y1),
        ]
    }
}

/// Twice the signed area of the triangle `a`, `b`, `c`: above zero when it turns clockwise on screen
fn turn(a: P, b: P, c: P) -> f64 {
    let (u, v) = (b.minus(a), c.minus(a));
    u.x * v.y - u.y * v.x
}

/// Whether segments `a`-`b` and `c`-`d` cross at a point inside both
pub(crate) fn segments_cross(a: P, b: P, c: P, d: P) -> bool {
    let (t1, t2) = (turn(a, b, c), turn(a, b, d));
    let (t3, t4) = (turn(c, d, a), turn(c, d, b));
    t1 * t2 < 0.0 && t3 * t4 < 0.0
}

/// Whether segment `a`-`b` reaches into the inside of box `bx`
pub(crate) fn segment_enters(a: P, b: P, bx: Bx) -> bool {
    // Liang-Barsky clipping against the open box
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a.x - bx.x0),
        (dx, bx.x1 - a.x),
        (-dy, a.y - bx.y0),
        (dy, bx.y1 - a.y),
    ] {
        if p == 0.0 {
            if q <= 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                lo = lo.max(r);
            } else {
                hi = hi.min(r);
            }
        }
    }
    lo < hi
}

/// Whether `p` lies inside the polygon, by the even-odd rule
pub(crate) fn inside(p: P, polygon: &[P]) -> bool {
    let mut odd = false;
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            odd = !odd;
        }
    }
    odd
}

/// The edges of a closed polygon
pub(crate) fn edges(polygon: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    polygon
        .iter()
        .enumerate()
        .map(|(i, a)| (*a, polygon[(i + 1) % polygon.len()]))
}

/// Whether box `bx` lies wholly inside the polygon, clear of its edges
pub(crate) fn box_inside(bx: Bx, polygon: &[P]) -> bool {
    bx.corners().iter().all(|c| inside(*c, polygon))
        && !edges(polygon).any(|(a, b)| segment_enters(a, b, bx))
}

/// The area a polygon encloses
pub(crate) fn area(polygon: &[P]) -> f64 {
    edges(polygon)
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Where a ray from `from` along `dir` first meets the polygon's outline; `None` when it misses
pub(crate) fn ray_hit(from: P, dir: P, polygon: &[P]) -> Option<P> {
    let mut best: Option<f64> = None;
    for (a, b) in edges(polygon) {
        let e = b.minus(a);
        let den = dir.x * e.y - dir.y * e.x;
        if den == 0.0 {
            continue;
        }
        let w = a.minus(from);
        let t = (w.x * e.y - w.y * e.x) / den;
        let u = (w.x * dir.y - w.y * dir.x) / den;
        if t >= 0.0 && (0.0..=1.0).contains(&u) && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    }
    best.map(|t| P::new(from.x + t * dir.x, from.y + t * dir.y))
}

/// The circle through three points: its centre and radius; `None` when they lie on a line
pub(crate) fn circle(a: P, m: P, b: P) -> Option<(P, f64)> {
    let d = 2.0 * (a.x * (m.y - b.y) + m.x * (b.y - a.y) + b.x * (a.y - m.y));
    if d.abs() < 1e-12 {
        return None;
    }
    let sq = |p: P| p.x * p.x + p.y * p.y;
    let x = (sq(a) * (m.y - b.y) + sq(m) * (b.y - a.y) + sq(b) * (a.y - m.y)) / d;
    let y = (sq(a) * (b.x - m.x) + sq(m) * (a.x - b.x) + sq(b) * (m.x - a.x)) / d;
    let c = P::new(x, y);
    Some((c, c.distance(a)))
}

/// How an arc from `a` through `m` to `b` is written in SVG: its large-arc and sweep flags
pub(crate) fn arc_flags(a: P, m: P, b: P, centre: P) -> (bool, bool) {
    let sweep = turn(a, m, b) > 0.0;
    let large = (turn(a, b, m) > 0.0) == (turn(a, b, centre) > 0.0);
    (large, sweep)
}

/// Points along an arc from `a` through `m` to `b`, ends included: enough to bound it
pub(crate) fn arc_points(a: P, m: P, b: P) -> Vec<P> {
    const STEPS: usize = 16;
    let Some((c, r)) = circle(a, m, b) else {
        return vec![a, m, b];
    };
    let angle = |p: P| libm::atan2(p.y - c.y, p.x - c.x);
    let (start, mid, end) = (angle(a), angle(m), angle(b));
    let tau = std::f64::consts::TAU;
    let span = |from: f64, to: f64| (to - from).rem_euclid(tau);
    // the way round that passes the middle
    let sweep = if span(start, mid) <= span(start, end) {
        span(start, end)
    } else {
        span(start, end) - tau
    };
    (0..=STEPS)
        .map(|i| {
            let t = start + sweep * i as f64 / STEPS as f64;
            P::new(c.x + r * libm::cos(t), c.y + r * libm::sin(t))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_through_a_box_enters_it_and_one_along_its_edge_does_not() {
        let bx = Bx::new(0.0, 0.0, 10.0, 10.0);
        assert!(segment_enters(P::new(-5.0, 5.0), P::new(15.0, 5.0), bx));
        assert!(!segment_enters(P::new(-5.0, 0.0), P::new(15.0, 0.0), bx));
        assert!(!segment_enters(P::new(-5.0, -1.0), P::new(-1.0, 20.0), bx));
    }

    #[test]
    fn crossings_need_a_point_inside_both() {
        let (a, b) = (P::new(0.0, 0.0), P::new(10.0, 10.0));
        assert!(segments_cross(a, b, P::new(0.0, 10.0), P::new(10.0, 0.0)));
        assert!(!segments_cross(a, b, P::new(10.0, 10.0), P::new(20.0, 0.0)));
    }

    #[test]
    fn a_ray_meets_the_nearest_edge() {
        let square = Bx::new(0.0, 0.0, 10.0, 10.0).corners();
        let hit = ray_hit(P::new(5.0, -20.0), P::new(0.0, 1.0), &square).unwrap();
        assert_eq!(hit, P::new(5.0, 0.0));
        assert!(ray_hit(P::new(15.0, -20.0), P::new(0.0, 1.0), &square).is_none());
    }

    #[test]
    fn a_half_circle_is_bounded_by_its_points() {
        let pts = arc_points(P::new(0.0, 0.0), P::new(1.0, -1.0), P::new(2.0, 0.0));
        let bx = Bx::around(pts).unwrap();
        assert!((bx.y0 + 1.0).abs() < 1e-9, "{bx:?}");
        assert!(bx.y1.abs() < 1e-9, "{bx:?}");
        let (large, sweep) = arc_flags(
            P::new(1.0, 0.0),
            P::new(
                std::f64::consts::FRAC_1_SQRT_2,
                -std::f64::consts::FRAC_1_SQRT_2,
            ),
            P::new(0.0, -1.0),
            P::new(0.0, 0.0),
        );
        assert!(
            !sweep,
            "from the right of a circle up to its top is anticlockwise on screen"
        );
        assert!(!large, "a quarter circle is the small arc");
    }

    #[test]
    fn a_box_inside_a_polygon_is_clear_of_its_edges() {
        let ell = [
            P::new(0.0, 0.0),
            P::new(10.0, 0.0),
            P::new(10.0, 4.0),
            P::new(4.0, 4.0),
            P::new(4.0, 10.0),
            P::new(0.0, 10.0),
        ];
        assert!(box_inside(Bx::new(1.0, 1.0, 9.0, 3.0), &ell));
        assert!(!box_inside(Bx::new(1.0, 1.0, 9.0, 6.0), &ell));
        assert_eq!(area(&ell), 64.0);
    }
}
