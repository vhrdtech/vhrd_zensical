//! The layout rules over one figure's geometry

mod leaders;
mod near_miss;
mod placement;

pub use leaders::{LEADER_GAP_MIN, LEADER_MAX, LEADER_REACH_MAX, PART_CLEAR_MIN};

use draw_check::{Axis, Pt, Rect, Shape, sweep};
use std::collections::BTreeMap;
use std::fmt;
use vz_core::svg_geometry::{self, Geometry, Item};

/// Items a figure holds at most for the rules to run: every pair of items is compared
pub const ITEMS_MAX: usize = 4096;
/// The room two texts side by side keep at least, in px of the `viewBox`; stacked texts need only not overlap, as a
/// text's box already spans its ascent and descent
pub const TEXT_GAP_MIN: f64 = 1.0;
/// The room a text keeps at least from the left and right edges of the box it sits in, in px
pub const CROWDED_GAP_MIN: f64 = 3.0;
/// The room a text keeps at least from the top and bottom edges of the box it sits in, in px
///
/// Its box already spans its ascent and descent, which leave room above capitals and below letters without a
/// descender.
pub const CROWDED_STACK_MIN: f64 = 1.0;
/// The grain lines are compared at, in px: lines closer than half of it are one line
pub const STEP: f64 = 0.5;
/// The smallest offset between two lines that counts as a near miss, in px
pub const NEAR_MISS_MIN: f64 = 1.0;
/// The largest offset between two lines that counts as a near miss, in px
pub const NEAR_MISS_MAX: f64 = 4.0;
/// How far apart across a row or column two items may be and still be compared, in px
pub const NEAR_MISS_WINDOW: f64 = 120.0;
/// How close a text may sit beside a mark (a shape without a text) and take its place from it, in px
pub const MARK_GAP_MAX: f64 = 8.0;
/// The room a text keeps at least from the outline of a shape it is beside, in px
pub const SHAPE_GAP_MIN: f64 = 3.0;
/// How far off the centre of its room a text may sit, in px: less is no finding
pub const CENTRE_OFF_MIN: f64 = 1.0;
/// How far a caption sits from its part at most, in px: a text farther away names no part
pub const CAPTION_GAP_MAX: f64 = 24.0;
/// Characters of a text a finding quotes at most
pub const QUOTE_CHARS_MAX: usize = 40;

/// Thousandths of a px: the integer unit the rules measure in
const MILLI: f64 = 1000.0;

/// A layout rule
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// Two texts side by side closer than [`TEXT_GAP_MIN`], or over each other
    TextOverlap,
    /// A shape's edge or a line runs through a text
    TextCrossing,
    /// An item reaches outside the `viewBox`
    OffCanvas,
    /// Edges, centres, anchors or baselines of two items in one row or column, [`NEAR_MISS_MIN`] to
    /// [`NEAR_MISS_MAX`] apart
    NearMiss,
    /// A text inside a box closer than [`CROWDED_GAP_MIN`] to its side, or [`CROWDED_STACK_MIN`] to its top or bottom
    Crowded,
    /// A text outside a shape closer than [`SHAPE_GAP_MIN`] to its outline
    TextNearShape,
    /// A text [`CENTRE_OFF_MIN`] or more off the centre of its box or of the slot it sits in
    OffCentre,
    /// Captions of parts in one row whose baselines differ by [`NEAR_MISS_MIN`] or more
    CaptionRow,
    /// A caption's leader longer than [`LEADER_MAX`]
    LeaderLong,
    /// Two leaders nearer than [`LEADER_GAP_MIN`] that do not cross
    LeaderNear,
    /// A leader over a part it does not end on, or nearer to it than [`PART_CLEAR_MIN`]
    LeaderOnPart,
}

impl Rule {
    /// Every rule
    pub const ALL: [Self; 11] = [
        Self::TextOverlap,
        Self::TextCrossing,
        Self::OffCanvas,
        Self::NearMiss,
        Self::Crowded,
        Self::TextNearShape,
        Self::OffCentre,
        Self::CaptionRow,
        Self::LeaderLong,
        Self::LeaderNear,
        Self::LeaderOnPart,
    ];

    /// Its name in findings and waivers
    pub fn name(self) -> &'static str {
        match self {
            Self::TextOverlap => "text-overlap",
            Self::TextCrossing => "text-crossing",
            Self::OffCanvas => "off-canvas",
            Self::NearMiss => "near-miss",
            Self::Crowded => "crowded",
            Self::TextNearShape => "text-near-shape",
            Self::OffCentre => "off-centre",
            Self::CaptionRow => "caption-row",
            Self::LeaderLong => "leader-long",
            Self::LeaderNear => "leader-near",
            Self::LeaderOnPart => "leader-on-part",
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What a rule found in one figure
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// The rule
    pub rule: Rule,
    /// The items involved, by index into [`Geometry::items`], in document order
    pub items: Vec<usize>,
    /// How each item is named: a text by its words in quotes, a shape by its element and corner
    pub names: Vec<String>,
    /// What was measured
    pub detail: String,
}

impl Finding {
    /// The line of its first item's start tag
    pub fn line(&self, geometry: &Geometry) -> usize {
        self.items
            .first()
            .and_then(|i| geometry.items.get(*i))
            .map_or(0, |item| item.line)
    }

    /// The rule and the names, without lines or measures: what a waiver keys on after the figure's path
    pub fn key(&self) -> String {
        format!("{} {}", self.rule, self.names.join(" / "))
    }
}

/// Why the rules cannot run on a figure
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyItems {
    /// The items the figure holds
    pub count: usize,
}

impl fmt::Display for TooManyItems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} items, more than the {ITEMS_MAX} the layout rules compare",
            self.count
        )
    }
}

impl std::error::Error for TooManyItems {}

/// Every finding of every rule in a figure's geometry, by the line of its first item, then by rule
///
/// # Errors
///
/// The geometry holds more than [`ITEMS_MAX`] items.
pub fn check(geometry: &Geometry) -> Result<Vec<Finding>, TooManyItems> {
    let count = geometry.items.len();
    if count > ITEMS_MAX {
        return Err(TooManyItems { count });
    }
    let figure = Figure::new(geometry);
    let mut findings = figure.text_overlap();
    findings.extend(figure.text_crossing());
    findings.extend(figure.off_canvas());
    let rows = placement::caption_row(&figure);
    findings.extend(
        near_miss::find(&figure)
            .into_iter()
            .filter(|n| !rows.iter().any(|r| r.items == n.items)),
    );
    findings.extend(figure.crowded());
    findings.extend(placement::near_shape(&figure));
    findings.extend(placement::off_centre(&figure));
    findings.extend(rows);
    findings.extend(leaders::find(&figure));
    findings.sort_by_key(|f| (f.line(geometry), f.rule, f.items.clone()));
    Ok(findings)
}

/// A length in px as the integer unit the rules measure in
fn milli(v: f64) -> i64 {
    (v * MILLI).round() as i64
}

/// A length in the integer unit as px, for a finding
fn px(v: i64) -> String {
    let v = v as f64 / MILLI;
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0} px")
    } else {
        format!("{v:.1} px")
    }
}

/// A box in the integer unit
fn rect(r: &svg_geometry::Rect) -> Rect {
    Rect::of(
        Pt::new(milli(r.x0), milli(r.y0)),
        Pt::new(milli(r.x1), milli(r.y1)),
    )
}

/// The box an item draws in the integer unit: over its outline where it has one, as a curve's control points may
/// reach far past the curve
fn drawn(item: &Item) -> Rect {
    let mut points = item.outline.iter().flat_map(|o| &o.points);
    let Some(&(x, y)) = points.next() else {
        return rect(&item.bounds);
    };
    let first = Rect::of(Pt::new(milli(x), milli(y)), Pt::new(milli(x), milli(y)));
    points.fold(first, |r, &(x, y)| {
        let p = Pt::new(milli(x), milli(y));
        r.union(Rect::of(p, p))
    })
}

/// The geometry the rules look at
pub(crate) struct Figure<'g> {
    pub(crate) geometry: &'g Geometry,
    /// Each item's drawn box in the integer unit
    pub(crate) boxes: Vec<Rect>,
    /// The texts, by index
    pub(crate) texts: Vec<usize>,
    /// Each item's name in findings: a name an earlier item has gets its count, `'run' (2)`
    names: Vec<String>,
}

impl<'g> Figure<'g> {
    fn new(geometry: &'g Geometry) -> Self {
        let boxes = geometry.items.iter().map(drawn).collect();
        let texts = (0..geometry.items.len())
            .filter(|i| geometry.items[*i].text.is_some())
            .collect();
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let names = geometry
            .items
            .iter()
            .map(|item| {
                let name = base_name(item);
                let count = seen.entry(name.clone()).or_default();
                *count += 1;
                if *count == 1 {
                    name
                } else {
                    format!("{name} ({count})")
                }
            })
            .collect();
        Self {
            geometry,
            boxes,
            texts,
            names,
        }
    }

    pub(crate) fn item(&self, i: usize) -> &'g Item {
        &self.geometry.items[i]
    }

    /// How an item is named in a finding
    pub(crate) fn name(&self, i: usize) -> String {
        self.names[i].clone()
    }

    /// A finding of two items, the first in document order first
    pub(crate) fn pair(&self, rule: Rule, a: usize, b: usize, detail: String) -> Finding {
        let (a, b) = (a.min(b), a.max(b));
        Finding {
            rule,
            items: vec![a, b],
            names: vec![self.name(a), self.name(b)],
            detail,
        }
    }

    /// Texts over each other, or side by side closer than [`TEXT_GAP_MIN`]
    fn text_overlap(&self) -> Vec<Finding> {
        let min = milli(TEXT_GAP_MIN);
        let boxes: Vec<Rect> = self.texts.iter().map(|i| self.boxes[*i]).collect();
        let short = |a: Rect, b: Rect| {
            let across = Axis::X.apart(a, b);
            if across >= 0 {
                return None;
            }
            let apart = a.separation(b);
            (apart < min).then_some(min - apart)
        };
        let hits = sweep(
            boxes.len(),
            |i| i,
            |_, _| false,
            |a, b| short(boxes[a], boxes[b]),
        );
        hits.into_iter()
            .map(|h| {
                let apart = boxes[h.a].separation(boxes[h.b]);
                let detail = if apart < 0 {
                    match boxes[h.a].intersection(boxes[h.b]) {
                        Some(i) => {
                            format!("over each other by {} by {}", px(i.width()), px(i.height()))
                        }
                        None => "over each other".to_owned(),
                    }
                } else {
                    format!("{} apart, {} at least", px(apart), px(min))
                };
                self.pair(Rule::TextOverlap, self.texts[h.a], self.texts[h.b], detail)
            })
            .collect()
    }

    /// Texts a shape's edge or a line runs through
    fn text_crossing(&self) -> Vec<Finding> {
        let mut out = Vec::new();
        for &t in &self.texts {
            let text_box = Shape::Box(self.boxes[t]);
            for (s, item) in self.geometry.items.iter().enumerate() {
                if item.text.is_some()
                    || !self.boxes[s].overlaps(self.boxes[t])
                    || !self.shows_edges(s)
                    || self.segment_under(s, t)
                {
                    continue;
                }
                let crosses = item.outline.iter().flat_map(|o| o.pieces()).any(|(a, b)| {
                    let line = Shape::Line {
                        a: Pt::new(milli(a.0), milli(a.1)),
                        b: Pt::new(milli(b.0), milli(b.1)),
                    };
                    text_box.separation(&line) < 0
                });
                if crosses {
                    let what = match item.shape {
                        svg_geometry::Shape::Line
                        | svg_geometry::Shape::Polyline
                        | svg_geometry::Shape::Path => "the line runs through the text",
                        _ => "the shape's edge runs through the text",
                    };
                    out.push(self.pair(Rule::TextCrossing, t, s, what.to_owned()));
                }
            }
        }
        out
    }

    /// Items that reach outside the `viewBox`
    fn off_canvas(&self) -> Vec<Finding> {
        let Some(view) = self.geometry.view_box.as_ref().map(rect) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, b) in self.boxes.iter().enumerate() {
            let past = [
                (view.min.x - b.min.x, "left"),
                (view.min.y - b.min.y, "top"),
                (b.max.x - view.max.x, "right"),
                (b.max.y - view.max.y, "bottom"),
            ];
            let Some((by, edge)) = past.into_iter().filter(|(by, _)| *by > 0).max() else {
                continue;
            };
            out.push(Finding {
                rule: Rule::OffCanvas,
                items: vec![i],
                names: vec![self.name(i)],
                detail: format!("{} past the {edge} edge of the viewBox", px(by)),
            });
        }
        out
    }

    /// Texts inside a box closer than [`CROWDED_GAP_MIN`] to its sides or [`CROWDED_STACK_MIN`] to its top or bottom:
    /// the innermost box around each text
    fn crowded(&self) -> Vec<Finding> {
        let side = milli(CROWDED_GAP_MIN);
        let stack = milli(CROWDED_STACK_MIN);
        let mut out = Vec::new();
        for &t in &self.texts {
            let tb = self.boxes[t];
            let Some(s) = self.box_around(t) else {
                continue;
            };
            let b = self.boxes[s];
            let room = [
                (tb.min.x - b.min.x, side, "left"),
                (tb.min.y - b.min.y, stack, "top"),
                (b.max.x - tb.max.x, side, "right"),
                (b.max.y - tb.max.y, stack, "bottom"),
            ];
            let (room, min, edge) = room
                .into_iter()
                .max_by_key(|(room, min, _)| min - room)
                .expect("four sides");
            if room < min {
                let detail = format!(
                    "{} from the box's {edge} edge, {} at least",
                    px(room),
                    px(min)
                );
                out.push(self.pair(Rule::Crowded, t, s, detail));
            }
        }
        out
    }

    /// The innermost box an item lies in, edges included
    pub(crate) fn box_around(&self, i: usize) -> Option<usize> {
        (0..self.boxes.len())
            .filter(|s| *s != i && self.is_box(*s) && inside(self.boxes[*s], self.boxes[i]))
            .min_by_key(|s| self.boxes[*s].width() * self.boxes[*s].height())
    }

    /// The texts a shape's box holds
    fn held(&self, i: usize) -> Vec<usize> {
        self.texts
            .iter()
            .copied()
            .filter(|t| *t != i && inside(self.boxes[i], self.boxes[*t]))
            .collect()
    }

    /// Whether a shape's box holds a text
    pub(crate) fn holds_text(&self, i: usize) -> bool {
        !self.held(i).is_empty()
    }

    /// Whether a shape is a diagram's node: it holds a text, and no box around it holds the same texts, as a frame
    /// around a plot's segments does
    pub(crate) fn is_node(&self, i: usize) -> bool {
        let held = self.held(i);
        !held.is_empty()
            && !(0..self.boxes.len()).any(|j| {
                j != i
                    && self.item(j).text.is_none()
                    && inside(self.boxes[j], self.boxes[i])
                    && self.boxes[j] != self.boxes[i]
                    && self.held(j) == held
            })
    }

    /// Whether an item's edges show: it strokes them, or it is closed and filled
    pub(crate) fn shows_edges(&self, i: usize) -> bool {
        let item = self.item(i);
        item.stroked || item.outline.iter().any(|o| o.closed)
    }

    /// Whether a shape is a fill without a stroke inside a stroked box that holds the text too: a plot's segment, whose
    /// edge is a change of colour under the text, not a line through it
    fn segment_under(&self, s: usize, t: usize) -> bool {
        !self.item(s).stroked
            && (0..self.boxes.len()).any(|f| {
                f != s
                    && self.item(f).stroked
                    && self.is_box(f)
                    && inside(self.boxes[f], self.boxes[s])
                    && inside(self.boxes[f], self.boxes[t])
            })
    }

    /// Whether a text lies within [`MARK_GAP_MAX`] of a mark
    pub(crate) fn follows_mark(&self, t: usize) -> bool {
        let gap = milli(MARK_GAP_MAX);
        let tb = self.boxes[t];
        (0..self.boxes.len()).any(|m| self.is_mark(m) && tb.separation(self.boxes[m]) <= gap)
    }

    /// Whether two texts are set alike: one anchor, size, weight and font, in the same box or both in none
    pub(crate) fn alike(&self, a: usize, b: usize) -> bool {
        let (Some(ta), Some(tb)) = (&self.item(a).text, &self.item(b).text) else {
            return false;
        };
        ta.anchor == tb.anchor
            && milli(ta.font_px) == milli(tb.font_px)
            && ta.bold == tb.bold
            && ta.mono == tb.mono
            && self.box_around(a) == self.box_around(b)
    }

    /// Whether an item is a mark: a filled shape that holds no text, a dot or bar of a plot
    pub(crate) fn is_mark(&self, i: usize) -> bool {
        use svg_geometry::Shape as S;
        matches!(
            self.item(i).shape,
            S::Rect | S::Circle | S::Ellipse | S::Polygon
        ) && !self.holds_text(i)
    }

    /// Whether an item is a line: a `line`, `polyline` or `path` that does not close
    pub(crate) fn is_line(&self, i: usize) -> bool {
        use svg_geometry::Shape as S;
        let item = self.item(i);
        match item.shape {
            S::Line | S::Polyline => true,
            S::Path => item.outline.iter().all(|o| !o.closed),
            _ => false,
        }
    }

    /// Whether an item is a box a text can sit in: a `rect` whose outline is its box, not turned
    pub(crate) fn is_box(&self, i: usize) -> bool {
        let item = self.item(i);
        item.shape == svg_geometry::Shape::Rect
            && item.outline.iter().flat_map(|o| &o.points).all(|(x, y)| {
                let b = item.bounds;
                (*x == b.x0 || *x == b.x1) && (*y == b.y0 || *y == b.y1)
            })
    }
}

/// Whether box `inner` lies in box `outer`, edges included
pub(crate) fn inside(outer: Rect, inner: Rect) -> bool {
    outer.min.x <= inner.min.x
        && outer.min.y <= inner.min.y
        && inner.max.x <= outer.max.x
        && inner.max.y <= outer.max.y
}

/// How an item is named: a text by its words in quotes, a shape by its element and the corner of its box
fn base_name(item: &Item) -> String {
    match &item.text {
        Some(text) => quote(&text.content),
        None => format!(
            "{} at {:.0},{:.0}",
            shape_name(item.shape),
            item.bounds.x0,
            item.bounds.y0
        ),
    }
}

/// A text's words in quotes, cut at [`QUOTE_CHARS_MAX`] characters
fn quote(text: &str) -> String {
    if text.chars().count() > QUOTE_CHARS_MAX {
        let cut: String = text.chars().take(QUOTE_CHARS_MAX).collect();
        format!("'{}...'", cut.trim_end())
    } else {
        format!("'{text}'")
    }
}

/// The element a shape is
fn shape_name(shape: svg_geometry::Shape) -> &'static str {
    use svg_geometry::Shape as S;
    match shape {
        S::Rect => "rect",
        S::Circle => "circle",
        S::Ellipse => "ellipse",
        S::Line => "line",
        S::Polyline => "polyline",
        S::Polygon => "polygon",
        S::Path => "path",
        S::Text => "text",
    }
}

#[cfg(test)]
mod tests;
