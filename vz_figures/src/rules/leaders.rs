//! The leader rules: a caption's leader that runs long, runs near another leader, or runs over or near a part it
//! does not end on.
//!
//! A leader is a stroked line that does not close, straight or with one bend, with one end within
//! [`LEADER_REACH_MAX`] of a caption (a text in no box) that it leaves, and the other on a shape and near no text: a
//! line from a node to a node, a curve, or an axis under its label is none.

use super::{Figure, Finding, Rule, inside, milli, px};
use draw_check::{Pt, Rect, Segment};

/// How near, in px, a leader's end comes to its caption at most
pub const LEADER_REACH_MAX: f64 = 6.0;
/// How long, in px, a leader runs at most: a longer one leaves its caption far from what it names
pub const LEADER_MAX: f64 = 64.0;
/// How near, in px, two leaders run at least, unless they cross
pub const LEADER_GAP_MIN: f64 = 8.0;
/// How near, in px, a leader passes a part it does not end on at least
pub const PART_CLEAR_MIN: f64 = 5.0;
/// How far, in px, a leader's end may lie off the box of the shape it ends on: its outline rounded to the half
/// pixel
const ON_MAX: f64 = 1.0;
/// The points of a leader at most: one bend
const LEADER_POINTS_MAX: usize = 3;
/// How much farther, in px, from its caption a leader is twice [`LEADER_REACH_MAX`] along it than at its start at
/// least: it leaves the caption, it does not run beside it
const LEAVES_MIN: f64 = 3.0;

/// A leader of a figure
struct Leader {
    /// The line, by index
    item: usize,
    /// The caption it starts at, by index
    caption: usize,
    /// Its points from the caption to its end, in the integer unit
    points: Vec<Pt>,
    /// The shapes its end lies on or in
    ends_on: Vec<usize>,
}

impl Leader {
    fn segments(&self) -> impl Iterator<Item = Segment> + '_ {
        self.points.windows(2).map(|s| Segment::new(s[0], s[1]))
    }

    /// How it is named in a finding: by its caption
    fn name(&self, figure: &Figure<'_>) -> String {
        format!("the leader of {}", figure.name(self.caption))
    }
}

/// Every finding of the leader rules
pub(crate) fn find(figure: &Figure<'_>) -> Vec<Finding> {
    let leaders = leaders(figure);
    let mut out = long(figure, &leaders);
    out.extend(near(figure, &leaders));
    out.extend(on_parts(figure, &leaders));
    out
}

/// How far point `p` lies from box `r`, in the integer unit: 0 inside it
fn gap(r: Rect, p: Pt) -> f64 {
    let dx = (r.min.x - p.x).max(p.x - r.max.x).max(0);
    let dy = (r.min.y - p.y).max(p.y - r.max.y).max(0);
    (dx as f64).hypot(dy as f64)
}

/// The leaders of a figure
fn leaders(figure: &Figure<'_>) -> Vec<Leader> {
    let reach = milli(LEADER_REACH_MAX) as f64;
    let near_text = |p: Pt| {
        figure
            .texts
            .iter()
            .any(|t| gap(figure.boxes[*t], p) <= reach)
    };
    let caption = |p: Pt| {
        figure
            .texts
            .iter()
            .copied()
            .filter(|t| figure.box_around(*t).is_none() && gap(figure.boxes[*t], p) <= reach)
            .min_by(|a, b| gap(figure.boxes[*a], p).total_cmp(&gap(figure.boxes[*b], p)))
    };
    let shapes: Vec<usize> = (0..figure.boxes.len())
        .filter(|s| figure.item(*s).text.is_none() && !figure.is_line(*s))
        .collect();
    (0..figure.boxes.len())
        .filter(|i| figure.is_line(*i) && figure.item(*i).stroked)
        .filter_map(|item| {
            let [outline] = figure.item(item).outline.as_slice() else {
                return None;
            };
            if outline.points.len() > LEADER_POINTS_MAX {
                return None;
            }
            let mut points: Vec<Pt> = outline
                .points
                .iter()
                .map(|&(x, y)| Pt::new(milli(x), milli(y)))
                .collect();
            let (first, last) = (*points.first()?, *points.last()?);
            let caption = match (caption(first), caption(last)) {
                (Some(c), None) if !near_text(last) => c,
                (None, Some(c)) if !near_text(first) => {
                    points.reverse();
                    c
                }
                _ => return None,
            };
            let (start, end) = (points[0], *points.last()?);
            if !leaves(figure.boxes[caption], start, points[1]) {
                return None;
            }
            let on = milli(ON_MAX);
            let ends_on: Vec<usize> = shapes
                .iter()
                .copied()
                .filter(|s| {
                    let b = figure.boxes[*s];
                    b.grown(on).contains(end) && !b.contains(start)
                })
                .collect();
            (!ends_on.is_empty()).then_some(Leader {
                item,
                caption,
                points,
                ends_on,
            })
        })
        .collect()
}

/// Whether a leader from `start` towards `next` leaves the caption box `c`: twice [`LEADER_REACH_MAX`] along, it
/// is [`LEAVES_MIN`] farther from it
fn leaves(c: Rect, start: Pt, next: Pt) -> bool {
    let (dx, dy) = ((next.x - start.x) as f64, (next.y - start.y) as f64);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return false;
    }
    let t = (milli(2.0 * LEADER_REACH_MAX) as f64 / length).min(1.0);
    let along = Pt::new(
        start.x + (dx * t).round() as i64,
        start.y + (dy * t).round() as i64,
    );
    gap(c, along) >= gap(c, start) + milli(LEAVES_MIN) as f64
}

/// A finding of a leader and another item
fn finding(
    figure: &Figure<'_>,
    rule: Rule,
    leader: &Leader,
    other: (usize, String),
    detail: String,
) -> Finding {
    Finding {
        rule,
        items: vec![leader.item, other.0],
        names: vec![leader.name(figure), other.1],
        detail,
    }
}

/// Leaders longer than [`LEADER_MAX`]
fn long(figure: &Figure<'_>, leaders: &[Leader]) -> Vec<Finding> {
    leaders
        .iter()
        .filter_map(|l| {
            let length: f64 = l
                .segments()
                .map(|s| Segment::new(s.a, s.a).distance_to(s.b))
                .sum();
            (length > milli(LEADER_MAX) as f64).then(|| Finding {
                rule: Rule::LeaderLong,
                items: vec![l.item],
                names: vec![l.name(figure)],
                detail: format!(
                    "{} long, {} at most",
                    px(length.round() as i64),
                    px(milli(LEADER_MAX))
                ),
            })
        })
        .collect()
}

/// Two leaders nearer than [`LEADER_GAP_MIN`] that do not cross: they read as one
fn near(figure: &Figure<'_>, leaders: &[Leader]) -> Vec<Finding> {
    let min = milli(LEADER_GAP_MIN) as f64;
    let mut out = Vec::new();
    for (i, a) in leaders.iter().enumerate() {
        for b in &leaders[i + 1..] {
            let d = a
                .segments()
                .flat_map(|s| b.segments().map(move |t| s.distance(t)))
                .fold(f64::INFINITY, f64::min);
            if d > 0.0 && d < min {
                let detail = format!(
                    "{} apart, {} at least",
                    px(d.round() as i64),
                    px(milli(LEADER_GAP_MIN))
                );
                out.push(finding(
                    figure,
                    Rule::LeaderNear,
                    a,
                    (b.item, b.name(figure)),
                    detail,
                ));
            }
        }
    }
    out
}

/// Leaders that run over a part they do not end on, or nearer to it than [`PART_CLEAR_MIN`]: a part is a mark, a
/// filled shape that holds no text; not one inside a shape the leader ends on, as a header's pads are, nor one
/// nearer to that shape than [`PART_CLEAR_MIN`], as a plot's next cell is, which no leader keeps clear of
fn on_parts(figure: &Figure<'_>, leaders: &[Leader]) -> Vec<Finding> {
    let min = milli(PART_CLEAR_MIN) as f64;
    let mut out = Vec::new();
    for l in leaders {
        let start = l.points[0];
        let parts = (0..figure.boxes.len()).filter(|p| {
            figure.is_mark(*p)
                && !figure.boxes[*p].contains(start)
                && !l.ends_on.iter().any(|s| {
                    let (b, q) = (figure.boxes[*s], figure.boxes[*p]);
                    inside(b, q) || b.separation(q) < milli(PART_CLEAR_MIN)
                })
        });
        for p in parts {
            let edges: Vec<Segment> = figure
                .item(p)
                .outline
                .iter()
                .flat_map(|o| o.pieces())
                .map(|(a, b)| {
                    Segment::new(
                        Pt::new(milli(a.0), milli(a.1)),
                        Pt::new(milli(b.0), milli(b.1)),
                    )
                })
                .collect();
            let over = l.points.iter().any(|q| figure.boxes[p].contains(*q));
            let d = l
                .segments()
                .flat_map(|s| edges.iter().map(move |e| s.distance(*e)))
                .fold(f64::INFINITY, f64::min);
            if over || d < min {
                let detail = if over || d == 0.0 {
                    "the leader runs over it".to_owned()
                } else {
                    format!(
                        "{} from it, {} at least",
                        px(d.round() as i64),
                        px(milli(PART_CLEAR_MIN))
                    )
                };
                out.push(finding(
                    figure,
                    Rule::LeaderOnPart,
                    l,
                    (p, figure.name(p)),
                    detail,
                ));
            }
        }
    }
    out
}
