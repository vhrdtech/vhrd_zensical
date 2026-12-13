//! Where everything goes: the scale, one panel per side, captions inside their regions, outside the board on the
//! side nearest their item or, when no short leader reaches it, beside their part, and the leaders to the items

use crate::RenderError;
use crate::clear::{Keep, LEADER_GAP, LEADER_MAX, leader_length};
use crate::geom::{
    Bx, P, area, box_inside, edges, ray_hit, segment_enters, segments_cross, segments_distance,
};
use crate::scene::{Kind, SideScene, Thing};
use crate::spread::spread;
use crate::text::{Block, Measured, Setting, measure};
use std::collections::{BTreeMap, BTreeSet};
use vz_core::board::diagram::Look;
use vz_core::board::{Mm, Side};
use vz_core::svg_geometry::{Anchor, TextMetrics};

/// The figure's width at most, in pixels: the kit's figure width
pub const WIDTH_MAX: f64 = 680.0;
/// Pixels per millimetre at most: a small board is not blown up
pub const SCALE_MAX: f64 = 12.0;
/// Pixels per millimetre at least: below it the board is too small to read
pub const SCALE_MIN: f64 = 1.0;
/// Room around the drawing
const MARGIN: f64 = 8.0;
/// Room between the panels of two sides
const PANEL_GAP: f64 = 24.0;
/// Room between the board and the captions beside it
const GAP: f64 = 8.0;
/// Room between two captions in a row or a column
const CAPTION_GAP: f64 = 10.0;
/// How far a column of captions reaches above and below the board at most
const COLUMN_SLACK: f64 = 6.0;
/// Room a caption inside a region keeps from the region's edge and from other shapes
const CROWDED: f64 = 3.0;
/// Step of the search for a place inside a region
const SEARCH_STEP: f64 = 2.0;
/// How far from a caption's ends its leader leaves it at least
const INSET: f64 = 4.0;
/// Room between a leader's end and its caption
const LEADER_OFF: f64 = 3.0;
/// How far, in px, a caption set beside its part on the board keeps from it: just past [`CROWDED`]
const BESIDE_GAP: f64 = CROWDED + 1.0;
/// How far a leader reaches into the region it names, to its dot
const DOT_IN: f64 = 5.0;
/// Room between a side's title and what is under it
const TITLE_GAP: f64 = 8.0;
/// The step, in px, at which slanted leaders are tried along the bottom of a caption
const SLANT_STEP: f64 = 4.0;
/// Two lines this close, in px, are one line to the book's near-miss rule (`vz_figures`: half its step)
const NEAR_MISS_AGREE: f64 = 0.25;
/// Two lines up to this far apart, in px, just miss each other (its largest near miss, and a margin)
const NEAR_MISS_OFF: f64 = 4.25;
/// Captions further apart than this, in px, are not compared for a near miss (its window)
const NEAR_MISS_WINDOW: f64 = 120.0;

/// A side of the board a caption sits beside
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    /// A point in the edge's own frame: `x` runs along the edge, `y` into the board from the captions
    fn local(self, p: P) -> P {
        match self {
            Self::Top => p,
            Self::Bottom => P::new(p.x, -p.y),
            Self::Left => P::new(p.y, p.x),
            Self::Right => P::new(p.y, -p.x),
        }
    }

    /// A point of the edge's frame on the figure
    fn global(self, q: P) -> P {
        match self {
            Self::Top => q,
            Self::Bottom => P::new(q.x, -q.y),
            Self::Left => P::new(q.y, q.x),
            Self::Right => P::new(-q.y, q.x),
        }
    }

    fn local_box(self, b: Bx) -> Bx {
        Bx::around(b.corners().map(|c| self.local(c))).unwrap_or(b)
    }

    fn global_box(self, b: Bx) -> Bx {
        Bx::around(b.corners().map(|c| self.global(c))).unwrap_or(b)
    }

    /// A caption's size along the edge and across it
    fn size(self, m: &Measured) -> (f64, f64) {
        match self {
            Self::Top | Self::Bottom => (m.width, m.height),
            Self::Left | Self::Right => (m.height, m.width),
        }
    }

    fn anchor(self) -> Anchor {
        match self {
            Self::Top | Self::Bottom => Anchor::Middle,
            Self::Left => Anchor::End,
            Self::Right => Anchor::Start,
        }
    }

    fn is_row(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// From millimetres of a side's scene to pixels of the figure
#[derive(Clone, Copy, Debug)]
pub(crate) struct Map {
    pub(crate) scale: f64,
    mm0: P,
    px0: P,
}

impl Map {
    /// A point on a half pixel, where a one-pixel line is sharp
    pub(crate) fn p(&self, p: P) -> P {
        P::new(
            half(self.px0.x + (p.x - self.mm0.x) * self.scale),
            half(self.px0.y + (p.y - self.mm0.y) * self.scale),
        )
    }

    pub(crate) fn bx(&self, b: Bx) -> Bx {
        Bx::around([self.p(P::new(b.x0, b.y0)), self.p(P::new(b.x1, b.y1))]).unwrap_or(b)
    }

    /// A length on the board in pixels
    pub(crate) fn len(&self, length: Mm) -> f64 {
        length.0 * self.scale
    }
}

/// The nearest half pixel
pub(crate) fn half(v: f64) -> f64 {
    v.floor() + 0.5
}

/// A caption beside the board and its leader
#[derive(Clone, Debug)]
pub(crate) struct Callout {
    pub(crate) block: Block,
    /// From the caption to the item, two or three points
    pub(crate) leader: Vec<P>,
    /// The dot a leader into a region ends on
    pub(crate) dot: Option<P>,
    /// The thing it names, in its panel
    pub(crate) thing: usize,
    /// How many parts and leaders its leader runs over, and how many more it passes nearer than they ask
    clash: Clash,
}

/// One side of the board laid out
#[derive(Clone, Debug)]
pub(crate) struct Panel {
    pub(crate) scene: SideScene,
    pub(crate) map: Map,
    /// Captions inside their regions, by thing
    pub(crate) inner: Vec<(usize, Block)>,
    pub(crate) outer: Vec<Callout>,
    /// The captions of unnamed regions that fit nowhere inside them, left out
    pub(crate) uncaptioned: Vec<String>,
    /// Its title, when the figure shows two sides
    pub(crate) title: Option<Block>,
}

impl Panel {
    /// The board and the items, in pixels
    pub(crate) fn content(&self) -> Bx {
        self.map.bx(self.scene.content())
    }

    /// Everything drawn, in pixels
    fn extent(&self) -> Bx {
        let mut out = self.content();
        for (_, b) in &self.inner {
            out = out.union(b.bx);
        }
        for c in &self.outer {
            out = out.union(c.block.bx);
            if let Some(b) = Bx::around(c.leader.iter().copied()) {
                out = out.union(b);
            }
        }
        if let Some(t) = &self.title {
            out = out.union(t.bx);
        }
        out
    }

    fn shift(&mut self, dy: f64) {
        let d = P::new(0.0, dy);
        self.map.px0.y += dy;
        for (_, b) in &mut self.inner {
            *b = b.shifted(d);
        }
        for c in &mut self.outer {
            c.block = c.block.shifted(d);
            for p in &mut c.leader {
                p.y += dy;
            }
            if let Some(p) = &mut c.dot {
                p.y += dy;
            }
        }
        if let Some(t) = &mut self.title {
            *t = t.shifted(d);
        }
    }
}

/// The whole figure laid out
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    pub(crate) panels: Vec<Panel>,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// A caption of a thing in a panel: (panel, thing)
type Key = (usize, usize);

/// What one attempt at a layout found
enum Attempt {
    Done(Layout),
    /// A region's caption does not fit inside it
    Outside(Key),
    /// A caption moves to another edge
    Move(Key, Edge),
    /// A caption's leader is not clear on a side: it tries the next one
    Graze(Key, Tried, Edge),
    /// A caption tried every side and settles on the clearest
    Settle(Key, Edge),
    /// A part's caption has no short leader on any side: it goes on the board beside the part
    Beside(Key),
}

/// What runs over a leader, and what passes too near
type Clash = (usize, usize);

/// One side a caption tried, how clear its leader was there and how long
#[derive(Clone, Copy)]
struct Tried {
    edge: Edge,
    clash: Clash,
    length: f64,
}

/// What the attempts so far decided
#[derive(Default)]
struct Decided {
    outside: BTreeSet<Key>,
    moved: BTreeMap<Key, Edge>,
    /// Captions whose leader was not clear, with the sides they tried
    grazed: BTreeMap<Key, Vec<Tried>>,
    /// Captions settled on the clearest side they tried
    stay: BTreeSet<Key>,
    /// Captions of parts set on the board beside them
    beside: BTreeSet<Key>,
}

/// Lays out the scenes, one panel each, side by side
pub(crate) fn lay_out(
    scenes: &[SideScene],
    metrics: &dyn TextMetrics,
    titles: &[&str],
) -> Result<Layout, RenderError> {
    let mut decided = Decided::default();
    // a side gets its title when there are two, or when it is the bottom: the reader must know it is mirrored
    let titled = scenes.len() > 1 || scenes.iter().any(|s| s.side == Side::Back);
    let titles: &[&str] = if titled { titles } else { &[] };
    let title_widths: Vec<f64> = if titled {
        titles
            .iter()
            .map(|t| measure(&title_caption(t), Setting::Title, metrics).width)
            .collect()
    } else {
        vec![0.0; scenes.len()]
    };
    let rounds = 4 + 6 * scenes.iter().map(|s| s.things.len()).sum::<usize>();
    for _ in 0..rounds {
        match attempt(scenes, metrics, &title_widths, &decided)? {
            Attempt::Done(mut layout) => {
                finish(&mut layout, metrics, titles);
                return Ok(layout);
            }
            Attempt::Outside(key) => {
                decided.outside.insert(key);
            }
            Attempt::Move(key, edge) => {
                decided.moved.insert(key, edge);
            }
            Attempt::Graze(key, tried, to) => {
                decided.moved.insert(key, to);
                decided.grazed.entry(key).or_default().push(tried);
            }
            Attempt::Settle(key, edge) => {
                decided.moved.insert(key, edge);
                decided.stay.insert(key);
                decided.beside.remove(&key);
            }
            Attempt::Beside(key) => {
                decided.beside.insert(key);
            }
        }
    }
    unreachable!(
        "each attempt decides one more caption, and there are fewer than `rounds` to decide"
    )
}

/// The edge of box `c` nearest to `p`; on a tie the first of [`Edge::ALL`]
fn nearest(c: Bx, p: P, among: &[Edge]) -> Edge {
    let distance = |e: Edge| match e {
        Edge::Top => p.y - c.y0,
        Edge::Bottom => c.y1 - p.y,
        Edge::Left => p.x - c.x0,
        Edge::Right => c.x1 - p.x,
    };
    among
        .iter()
        .copied()
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
        .unwrap_or(Edge::Top)
}

/// A caption to place beside the board
struct Outer {
    thing: usize,
    edge: Edge,
    measured: Measured,
}

/// The captions of one panel that go beside the board, each on its edge
fn outers(p: usize, scene: &SideScene, metrics: &dyn TextMetrics, decided: &Decided) -> Vec<Outer> {
    let content = scene.content();
    scene
        .things
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            let key = (p, *i);
            let region_outside = !t.is_region() || decided.outside.contains(&key);
            t.caption.is_some() && region_outside && !decided.beside.contains(&key)
        })
        .filter_map(|(i, t)| {
            let caption = t.caption.as_ref()?;
            let edge = decided
                .moved
                .get(&(p, i))
                .copied()
                .unwrap_or_else(|| nearest(content, t.bounds().centre(), &Edge::ALL));
            Some(Outer {
                thing: i,
                edge,
                measured: measure(caption, Setting::Outer, metrics),
            })
        })
        .collect()
}

/// The width a column of captions takes beside the board, its gap included
fn gutter(outers: &[Outer], edge: Edge) -> f64 {
    outers
        .iter()
        .filter(|o| o.edge == edge)
        .map(|o| o.measured.width + GAP)
        .fold(0.0, f64::max)
}

/// A side's title as a caption
fn title_caption(title: &str) -> crate::scene::Caption {
    crate::scene::Caption {
        text: title.to_owned(),
        note: None,
    }
}

/// How one panel spreads across the figure: its captions' columns, its board's width and its title's
struct Span {
    left: f64,
    right: f64,
    board: Mm,
    title: f64,
}

impl Span {
    /// Room added left and right so the title, centred over the board, stays inside the panel
    fn pads(&self, scale: f64) -> (f64, f64) {
        let half_board = self.board.0 * scale / 2.0;
        (
            (self.title / 2.0 - self.left - half_board).max(0.0),
            (self.title / 2.0 - self.right - half_board).max(0.0),
        )
    }

    fn width(&self, scale: f64) -> f64 {
        let (a, b) = self.pads(scale);
        a + self.left + self.board.0 * scale + self.right + b
    }
}

/// Halvings of the search for the scale
const SCALE_STEPS: usize = 48;

/// The largest scale up to [`SCALE_MAX`] at which the panels fit [`WIDTH_MAX`]; a figure's width grows with it
fn fit(spans: &[Span]) -> f64 {
    let fixed = 2.0 * MARGIN + PANEL_GAP * spans.len().saturating_sub(1) as f64;
    let width = |s: f64| fixed + spans.iter().map(|p| p.width(s)).sum::<f64>();
    if width(SCALE_MAX) <= WIDTH_MAX {
        return SCALE_MAX;
    }
    let (mut lo, mut hi) = (0.0, SCALE_MAX);
    for _ in 0..SCALE_STEPS {
        let mid = f64::midpoint(lo, hi);
        if width(mid) <= WIDTH_MAX {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn attempt(
    scenes: &[SideScene],
    metrics: &dyn TextMetrics,
    title_widths: &[f64],
    decided: &Decided,
) -> Result<Attempt, RenderError> {
    let outers: Vec<Vec<Outer>> = scenes
        .iter()
        .enumerate()
        .map(|(p, s)| outers(p, s, metrics, decided))
        .collect();
    let widths: Vec<Span> = outers
        .iter()
        .zip(scenes)
        .zip(title_widths)
        .map(|((o, s), t)| Span {
            left: gutter(o, Edge::Left),
            right: gutter(o, Edge::Right),
            board: Mm(s.content().width()),
            title: *t,
        })
        .collect();
    let scale = fit(&widths);
    if scale < SCALE_MIN {
        return widest_side_caption(&outers, decided).ok_or(RenderError::TooWide { scale });
    }
    let mut panels = Vec::new();
    let mut spans = Vec::new();
    let mut x = MARGIN;
    for (scene, span) in scenes.iter().zip(&widths) {
        let content = scene.content();
        let (pad, _) = span.pads(scale);
        let map = Map {
            scale,
            mm0: P::new(content.x0, content.y0),
            px0: P::new((x + pad + span.left).round(), 0.0),
        };
        let end = x + span.width(scale);
        spans.push((x - PANEL_GAP / 2.0, end + PANEL_GAP / 2.0));
        x = end + PANEL_GAP;
        panels.push(Panel {
            scene: scene.clone(),
            map,
            inner: Vec::new(),
            outer: Vec::new(),
            uncaptioned: Vec::new(),
            title: None,
        });
    }
    let width = (x - PANEL_GAP + MARGIN).ceil();
    if let Some(first) = spans.first_mut() {
        first.0 = MARGIN;
    }
    if let Some(last) = spans.last_mut() {
        last.1 = width - MARGIN;
    }
    for (p, panel) in panels.iter_mut().enumerate() {
        let lanes = lanes(panel, &outers[p]);
        if let Some(key) = place_inner(p, panel, metrics, decided, &lanes) {
            return Ok(Attempt::Outside(key));
        }
        if let Some(key) = place_beside(p, panel, metrics, decided, &lanes) {
            // no room beside the part: its caption settles outside on the clearest side it tried
            let edge = decided
                .grazed
                .get(&key)
                .and_then(|t| clearest(t))
                .map_or(Edge::Top, |t| t.edge);
            return Ok(Attempt::Settle(key, edge));
        }
        for edge in Edge::ALL {
            let group: Vec<&Outer> = outers[p].iter().filter(|o| o.edge == edge).collect();
            match place_edge(panel, edge, &group, spans[p]) {
                Ok(callouts) => {
                    if let Some(next) = graze(p, panel, edge, &callouts, decided) {
                        return Ok(next);
                    }
                    panel.outer.extend(callouts);
                }
                Err(thing) => return move_caption(p, panel, thing, edge, decided),
            }
        }
    }
    Ok(Attempt::Done(Layout {
        panels,
        width,
        height: 0.0,
    }))
}

/// The widest caption of a left or right column not yet moved, moved to the top or the bottom
fn widest_side_caption(outers: &[Vec<Outer>], decided: &Decided) -> Option<Attempt> {
    outers
        .iter()
        .enumerate()
        .flat_map(|(p, os)| os.iter().map(move |o| (p, o)))
        .filter(|(p, o)| !o.edge.is_row() && !decided.moved.contains_key(&(*p, o.thing)))
        .max_by(|a, b| a.1.measured.width.total_cmp(&b.1.measured.width))
        .map(|(p, o)| Attempt::Move((p, o.thing), Edge::Top))
}

/// The caption of `thing`, which does not fit on `edge`, moved to the nearest edge across from it
/// What a leader that is not clear asks of the next attempt: its caption tries the next side, or settles on the
/// clearest it tried, the shortest of those; a clear leader beats a short one
fn graze(
    p: usize,
    panel: &Panel,
    edge: Edge,
    callouts: &[Callout],
    decided: &Decided,
) -> Option<Attempt> {
    let (c, tried) = callouts.iter().find_map(|c| {
        let key = (p, c.thing);
        let moved_for_room = decided.moved.contains_key(&key) && !decided.grazed.contains_key(&key);
        let clear = c.clash == (0, 0);
        (!clear && !moved_for_room && !decided.stay.contains(&key))
            .then(|| (c, decided.grazed.get(&key).map_or(&[][..], Vec::as_slice)))
    })?;
    let key = (p, c.thing);
    let here = Tried {
        edge,
        clash: c.clash,
        length: leader_length(&c.leader),
    };
    let others: Vec<Edge> = Edge::ALL
        .into_iter()
        .filter(|e| *e != edge && !tried.iter().any(|t| t.edge == *e))
        .collect();
    if others.is_empty() {
        let all: Vec<Tried> = tried.iter().copied().chain([here]).collect();
        let best = clearest(&all)?;
        let part = !panel.scene.things[c.thing].is_region();
        if part && all.iter().all(|t| t.length > LEADER_MAX) {
            return Some(Attempt::Beside(key));
        }
        return Some(Attempt::Settle(key, best.edge));
    }
    let t = &panel.scene.things[c.thing];
    let to = nearest(panel.scene.content(), t.bounds().centre(), &others);
    Some(Attempt::Graze(key, here, to))
}

/// The side tried with the clearest leader, the shortest of those
fn clearest(tried: &[Tried]) -> Option<Tried> {
    tried
        .iter()
        .copied()
        .min_by(|a, b| a.clash.cmp(&b.clash).then(a.length.total_cmp(&b.length)))
}

fn move_caption(
    p: usize,
    panel: &Panel,
    thing: usize,
    edge: Edge,
    decided: &Decided,
) -> Result<Attempt, RenderError> {
    if let Some(tried) = decided
        .grazed
        .get(&(p, thing))
        .filter(|_| !decided.stay.contains(&(p, thing)))
    {
        // no room on a side it tried for a clear leader: it settles on the clearest where there was room
        let room: Vec<Tried> = tried.iter().copied().filter(|t| t.edge != edge).collect();
        if let Some(best) = clearest(&room) {
            return Ok(Attempt::Settle((p, thing), best.edge));
        }
    }
    if decided.moved.contains_key(&(p, thing)) {
        return Err(RenderError::Crowded {
            side: panel.scene.side,
            edge: edge.name(),
        });
    }
    let across: &[Edge] = if edge.is_row() {
        &[Edge::Left, Edge::Right]
    } else {
        &[Edge::Top, Edge::Bottom]
    };
    let t = &panel.scene.things[thing];
    let to = nearest(panel.scene.content(), t.bounds().centre(), across);
    Ok(Attempt::Move((p, thing), to))
}

/// The lanes the leaders of a panel's outer captions take: from each item straight out to the board's edge on its
/// caption's side, as wide as the item
fn lanes(panel: &Panel, outers: &[Outer]) -> Vec<Bx> {
    let content = panel.content();
    outers
        .iter()
        .filter(|o| !panel.scene.things[o.thing].is_region())
        .map(|o| {
            let b = panel.map.bx(panel.scene.things[o.thing].bounds());
            match o.edge {
                Edge::Top => Bx::new(b.x0, content.y0, b.x1, b.y0),
                Edge::Bottom => Bx::new(b.x0, b.y1, b.x1, content.y1),
                Edge::Left => Bx::new(content.x0, b.y0, b.x0, b.y1),
                Edge::Right => Bx::new(b.x1, b.y0, content.x1, b.y1),
            }
        })
        .collect()
}

/// Places the captions of a panel's regions inside them, clear of the leaders' `lanes`; the first that does not
/// fit is returned
fn place_inner(
    p: usize,
    panel: &mut Panel,
    metrics: &dyn TextMetrics,
    decided: &Decided,
    lanes: &[Bx],
) -> Option<Key> {
    let map = panel.map;
    let mut taken: Vec<Bx> = Vec::new();
    for (i, thing) in panel.scene.things.iter().enumerate() {
        let Some(caption) = &thing.caption else {
            continue;
        };
        if !thing.is_region() || decided.outside.contains(&(p, i)) {
            continue;
        }
        let (boxes, segments) = obstacles(&panel.scene, &map, i);
        let full = measure(caption, Setting::Inner, metrics);
        let tries = [Some(full.clone()), full.bare(metrics)];
        let polygons = region_polygons(thing, &map);
        let found = tries.iter().flatten().find_map(|m| {
            polygons.iter().find_map(|poly| {
                let all: Vec<Bx> = boxes.iter().chain(&taken).chain(lanes).copied().collect();
                spot(poly, m, &all, &segments, &taken)
                    .map(|bx| m.set(bx, Anchor::Middle, thing.look == Look::Highlight))
            })
        });
        let Some(block) = found else {
            if thing.named {
                return Some((p, i));
            }
            panel.uncaptioned.push(caption.text.clone());
            continue;
        };
        taken.push(block.bx);
        panel.inner.push((i, block));
    }
    None
}

/// Sets the captions of parts decided beside them on the board, under, over, right of or left of the part, clear
/// of everything as a caption inside a region is; the first that fits nowhere is returned
fn place_beside(
    p: usize,
    panel: &mut Panel,
    metrics: &dyn TextMetrics,
    decided: &Decided,
    lanes: &[Bx],
) -> Option<Key> {
    let map = panel.map;
    let board: Vec<P> = panel
        .scene
        .outline
        .points()
        .into_iter()
        .map(|q| map.p(q))
        .collect();
    for &(_, i) in decided.beside.range((p, 0)..(p + 1, 0)) {
        let thing = &panel.scene.things[i];
        let Some(caption) = thing.caption.as_ref() else {
            continue;
        };
        let m = measure(caption, Setting::Outer, metrics);
        let (mut boxes, segments) = obstacles(&panel.scene, &map, i);
        let part = map.bx(thing.bounds());
        boxes.push(part);
        boxes.extend(lanes);
        let placed: Vec<Bx> = panel.inner.iter().map(|(_, b)| b.bx).collect();
        boxes.extend(&placed);
        let fits = |bx: Bx| {
            let room = bx.grown(CROWDED);
            box_inside(room, &board)
                && !boxes.iter().any(|b| b.overlaps(room))
                && !segments.iter().any(|(a, b)| segment_enters(*a, *b, room))
                && !placed.iter().any(|t| near_miss(bx, *t))
        };
        let found = beside_spots(part, m.width, m.height).find(|(bx, _)| fits(*bx));
        let Some((bx, anchor)) = found else {
            return Some((p, i));
        };
        let block = m.set(bx, anchor, thing.look == Look::Highlight);
        panel.inner.push((i, block));
    }
    None
}

/// Where a caption `w` by `h` may sit beside a part's box, best first: under it, over it, right of it, left of
/// it, each slid along from centred as far as the part's middle stays within the caption's span
fn beside_spots(part: Bx, w: f64, h: f64) -> impl Iterator<Item = (Bx, Anchor)> {
    let c = part.centre();
    let slides = |len: f64| {
        let n = ((len / 2.0 - INSET).max(0.0) / SEARCH_STEP).floor() as i32;
        (0..=n)
            .flat_map(|k| [k, -k])
            .skip(1)
            .map(|k| f64::from(k) * SEARCH_STEP)
    };
    let under = slides(w).map(move |d| {
        let x0 = c.x - w / 2.0 + d;
        (
            Bx::new(x0, part.y1 + BESIDE_GAP, x0 + w, part.y1 + BESIDE_GAP + h),
            Anchor::Middle,
        )
    });
    let over = slides(w).map(move |d| {
        let x0 = c.x - w / 2.0 + d;
        (
            Bx::new(x0, part.y0 - BESIDE_GAP - h, x0 + w, part.y0 - BESIDE_GAP),
            Anchor::Middle,
        )
    });
    let right = slides(h).map(move |d| {
        let y0 = c.y - h / 2.0 + d;
        (
            Bx::new(part.x1 + BESIDE_GAP, y0, part.x1 + BESIDE_GAP + w, y0 + h),
            Anchor::Start,
        )
    });
    let left = slides(h).map(move |d| {
        let y0 = c.y - h / 2.0 + d;
        (
            Bx::new(part.x0 - BESIDE_GAP - w, y0, part.x0 - BESIDE_GAP, y0 + h),
            Anchor::End,
        )
    });
    under.chain(over).chain(right).chain(left)
}

/// A region's polygons in pixels, largest first
fn region_polygons(thing: &Thing, map: &Map) -> Vec<Vec<P>> {
    let mut polygons: Vec<Vec<P>> = match &thing.kind {
        Kind::Block { polygons, .. } | Kind::Room { polygons } => polygons
            .iter()
            .map(|poly| poly.iter().map(|q| map.p(*q)).collect())
            .collect(),
        Kind::Part { .. } => Vec::new(),
    };
    polygons.sort_by(|a, b| area(b).total_cmp(&area(a)));
    polygons
}

/// What a caption inside region `own` keeps clear of: the boxes of parts and holes, the edges of other regions and
/// the board's outline and cutouts, which a region reaching past the board crosses
fn obstacles(scene: &SideScene, map: &Map, own: usize) -> (Vec<Bx>, Vec<(P, P)>) {
    let mut boxes = Vec::new();
    let mut segments = Vec::new();
    for (i, t) in scene.things.iter().enumerate() {
        if i == own {
            continue;
        }
        match &t.kind {
            Kind::Block { polygons, .. } | Kind::Room { polygons } => {
                for poly in polygons {
                    let poly: Vec<P> = poly.iter().map(|q| map.p(*q)).collect();
                    segments.extend(edges(&poly));
                }
            }
            Kind::Part { body, .. } => boxes.push(map.bx(*body)),
        }
    }
    boxes.extend(
        scene
            .holes
            .iter()
            .map(|(at, r)| map.bx(Bx::new(at.x - r, at.y - r, at.x + r, at.y + r))),
    );
    for path in std::iter::once(&scene.outline).chain(&scene.cutouts) {
        let points: Vec<P> = path.points().into_iter().map(|q| map.p(q)).collect();
        segments.extend(edges(&points));
    }
    (boxes, segments)
}

/// The best box for a caption inside a polygon: clear of its edges and of the obstacles, nearest its middle, and
/// either on the row or column of a caption `placed` near it or clear of it by more than a near miss
fn spot(poly: &[P], m: &Measured, boxes: &[Bx], segments: &[(P, P)], placed: &[Bx]) -> Option<Bx> {
    let bounds = Bx::around(poly.iter().copied())?;
    let centre = bounds.centre();
    let (w, h) = (m.width, m.height);
    let fits = |bx: Bx| {
        let room = bx.grown(CROWDED);
        box_inside(room, poly)
            && !boxes.iter().any(|b| b.overlaps(room))
            && !segments.iter().any(|(a, b)| segment_enters(*a, *b, room))
            && !placed.iter().any(|t| near_miss(bx, *t))
    };
    let steps = |len: f64| ((len / SEARCH_STEP).floor() as usize).min(2_000);
    // the search grid, and the rows and columns of the captions placed
    let ys = (0..=steps(bounds.height() - h))
        .map(|j| bounds.y0 + j as f64 * SEARCH_STEP)
        .chain(placed.iter().map(|t| t.y0));
    let xs: Vec<f64> = (0..=steps(bounds.width() - w))
        .map(|i| bounds.x0 + i as f64 * SEARCH_STEP)
        .chain(placed.iter().map(|t| t.centre().x - w / 2.0))
        .collect();
    let mut best: Option<(f64, Bx)> = None;
    for y0 in ys {
        for &x0 in &xs {
            let bx = Bx::new(x0, y0, x0 + w, y0 + h);
            let d = bx.centre().distance(centre);
            if best.is_none_or(|(bd, _)| d < bd) && fits(bx) {
                best = Some((d, bx));
            }
        }
    }
    best.map(|(_, bx)| bx)
}

/// Whether two captions set alike just miss one row or one column: their tops or their middles a little apart,
/// as the book's near-miss rule sees it, when they are near enough to be compared
fn near_miss(a: Bx, b: Bx) -> bool {
    let off = |u: f64, v: f64| {
        let d = (u - v).abs();
        d > NEAR_MISS_AGREE && d <= NEAR_MISS_OFF
    };
    let gap = |a0: f64, a1: f64, b0: f64, b1: f64| (b0 - a1).max(a0 - b1);
    let row = gap(a.x0, a.x1, b.x0, b.x1) <= NEAR_MISS_WINDOW && off(a.y0, b.y0);
    let column = gap(a.y0, a.y1, b.y0, b.y1) <= NEAR_MISS_WINDOW && off(a.centre().x, b.centre().x);
    row || column
}

/// Places the captions of one edge, sorted along it, with leaders that never cross; a caption that does not fit is
/// returned by its thing
fn place_edge(
    panel: &Panel,
    edge: Edge,
    group: &[&Outer],
    span: (f64, f64),
) -> Result<Vec<Callout>, usize> {
    if group.is_empty() {
        return Ok(Vec::new());
    }
    let content = edge.local_box(panel.content());
    let (lo, hi) = if edge.is_row() {
        (span.0, span.1)
    } else {
        (content.x0 - COLUMN_SLACK, content.x1 + COLUMN_SLACK)
    };
    let items: Vec<Bx> = group
        .iter()
        .map(|o| edge.local_box(panel.map.bx(panel.scene.things[o.thing].bounds())))
        .collect();
    let mut order: Vec<usize> = (0..group.len()).collect();
    order.sort_by(|a, b| {
        items[*a]
            .centre()
            .x
            .total_cmp(&items[*b].centre().x)
            .then(group[*a].thing.cmp(&group[*b].thing))
    });
    let routes = |order: &[usize]| -> Result<Vec<Callout>, usize> {
        let sizes: Vec<f64> = order
            .iter()
            .map(|&k| edge.size(&group[k].measured).0)
            .collect();
        let wants: Vec<f64> = order.iter().map(|&k| items[k].centre().x).collect();
        let Some(at) = spread(&wants, &sizes, CAPTION_GAP, (lo, hi)) else {
            // the caption nearest an end of the row leaves first
            let mid = f64::midpoint(lo, hi);
            let k = order.iter().copied().max_by(|a, b| {
                (items[*a].centre().x - mid)
                    .abs()
                    .total_cmp(&(items[*b].centre().x - mid).abs())
            });
            return Err(k.map_or(group[0].thing, |k| group[k].thing));
        };
        let mut callouts: Vec<Callout> = order
            .iter()
            .zip(at)
            .map(|(&k, a)| callout(panel, edge, group[k], content, a))
            .collect();
        row_gaps(&mut callouts);
        Ok(callouts)
    };
    let mut best = routes(&order)?;
    for _ in 0..group.len() * group.len() {
        let Some((i, j)) = crossing(&best) else { break };
        let mut swapped = order.clone();
        swapped.swap(i, j);
        match routes(&swapped) {
            Ok(r) => {
                order = swapped;
                best = r;
            }
            Err(_) => break,
        }
    }
    // neighbours trade places while that takes leaders off items or away from them, crossing none
    let grazing = |c: &[Callout]| {
        c.iter()
            .fold((0, 0), |(o, n), c| (o + c.clash.0, n + c.clash.1))
    };
    for _ in 0..group.len() {
        let n = grazing(&best);
        let better = (1..order.len()).find_map(|i| {
            let mut swapped = order.clone();
            swapped.swap(i - 1, i);
            let r = routes(&swapped).ok()?;
            (crossing(&r).is_none() && grazing(&r) < n).then_some((swapped, r))
        });
        let Some((o, r)) = better else { break };
        order = o;
        best = r;
    }
    Ok(best)
}

/// The first pair of callouts, by their place in the row, whose leaders cross
fn crossing(callouts: &[Callout]) -> Option<(usize, usize)> {
    for i in 0..callouts.len() {
        for j in i + 1..callouts.len() {
            if leaders_cross(&callouts[i].leader, &callouts[j].leader) {
                return Some((i, j));
            }
        }
    }
    None
}

/// Counts each pair of leaders of one row that run nearer than [`LEADER_GAP`] without crossing, on both
fn row_gaps(callouts: &mut [Callout]) {
    for i in 0..callouts.len() {
        for j in i + 1..callouts.len() {
            let d = callouts[i]
                .leader
                .windows(2)
                .flat_map(|s| {
                    callouts[j]
                        .leader
                        .windows(2)
                        .map(move |t| segments_distance(s[0], s[1], t[0], t[1]))
                })
                .fold(f64::INFINITY, f64::min);
            if d > 0.0 && d < LEADER_GAP {
                callouts[i].clash.1 += 1;
                callouts[j].clash.1 += 1;
            }
        }
    }
}

/// Whether two leaders cross
pub(crate) fn leaders_cross(a: &[P], b: &[P]) -> bool {
    a.windows(2)
        .any(|s| b.windows(2).any(|t| segments_cross(s[0], s[1], t[0], t[1])))
}

/// One caption on `edge` centred at `along`, with its leader; each caption sits right against the row beside the
/// board, so its leader is as short as it can be
fn callout(panel: &Panel, edge: Edge, o: &Outer, content: Bx, along: f64) -> Callout {
    let (size, depth) = edge.size(&o.measured);
    let row = content.y0 - GAP;
    let top = row - depth;
    let local = Bx::new(along - size / 2.0, top, along + size / 2.0, top + depth);
    let global = edge.global_box(local);
    let block = o.measured.set(
        global,
        edge.anchor(),
        panel.scene.things[o.thing].look == Look::Highlight,
    );
    let thing = &panel.scene.things[o.thing];
    let outline: Vec<P> = thing
        .outline()
        .iter()
        .map(|q| edge.local(panel.map.p(*q)))
        .collect();
    let hard: Vec<Bx> = panel
        .inner
        .iter()
        .map(|(_, b)| edge.local_box(b.bx.grown(2.0)))
        .collect();
    let soft: Vec<Keep> = panel
        .scene
        .things
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != o.thing)
        .filter_map(|(_, t)| Keep::part(t, &panel.map))
        .chain(
            panel
                .outer
                .iter()
                .flat_map(|c| c.leader.windows(2).map(|s| Keep::Line(s[0], s[1]))),
        )
        .map(|k| k.moved(|p| edge.local(p)))
        .collect();
    let route = Route {
        label: local,
        floor: top + depth + LEADER_OFF,
        outline: &outline,
        hard: &hard,
        soft: &soft,
        dot: if thing.is_region() { DOT_IN } else { 0.0 },
    };
    let (best, clash) = route.best();
    let mut leader: Vec<P> = best
        .iter()
        .map(|q| edge.global(*q))
        .map(|q| P::new(half(q.x), half(q.y)))
        .collect();
    let dot = match leader.as_mut_slice() {
        [.., a, b] if thing.is_region() => {
            let d = a.distance(*b).max(1e-9);
            *b = P::new(
                half(b.x + (b.x - a.x) / d * DOT_IN),
                half(b.y + (b.y - a.y) / d * DOT_IN),
            );
            Some(*b)
        }
        _ => None,
    };
    Callout {
        block,
        leader,
        dot,
        thing: o.thing,
        clash,
    }
}

/// The search for a leader, in an edge's frame: one straight run from below the caption to the item's outline,
/// upright when the caption sits over the item
struct Route<'a> {
    label: Bx,
    /// Where a slanted leader leaves the row: under its deepest caption, so it runs through none of them
    floor: f64,
    outline: &'a [P],
    /// Captions a leader never runs through
    hard: &'a [Bx],
    /// Other items a leader keeps off where it can
    soft: &'a [Keep],
    /// How far the leader runs on past the outline, to its dot
    dot: f64,
}

/// How bad a leader is: captions it runs through, items it runs over, items it passes too close, whether it
/// is slanted, and its offset or length
type Score = (usize, usize, usize, bool, f64);

impl Route<'_> {
    /// Captions the path runs through, items it runs over, and items it passes too close
    /// Captions the path runs through, then the parts and leaders it runs over and passes too near; not a
    /// part its end lies in, which a leader to a region there must run over
    fn score(&self, path: &[P]) -> (usize, usize, usize) {
        let hard = self
            .hard
            .iter()
            .filter(|b| path.windows(2).any(|s| segment_enters(s[0], s[1], **b)))
            .count();
        let end = path.last().copied();
        let soft: Vec<Keep> = self
            .soft
            .iter()
            .copied()
            .filter(|k| !end.is_some_and(|e| k.holds(e)))
            .collect();
        let count = |hit: fn(Keep, P, P) -> bool| {
            soft.iter()
                .filter(|k| path.windows(2).any(|s| hit(**k, s[0], s[1])))
                .count()
        };
        (hard, count(Keep::over), count(Keep::near))
    }

    /// The best leader, from the caption to the item, with what it runs over and passes too near
    fn best(&self) -> (Vec<P>, Clash) {
        let item = Bx::around(self.outline.iter().copied()).unwrap_or(self.label);
        let mut found = self.upright(item);
        found.extend(self.slanted(item));
        found
            .into_iter()
            .min_by(|(a, _), (b, _)| {
                (a.0, a.1, a.2, a.3)
                    .cmp(&(b.0, b.1, b.2, b.3))
                    .then(a.4.total_cmp(&b.4))
            })
            .map_or_else(
                || {
                    let c = item.centre();
                    let from_y = self.label.y1 + LEADER_OFF;
                    (vec![P::new(c.x, from_y), P::new(c.x, item.y0)], (0, 0))
                },
                |(score, p)| (p, (score.1, score.2)),
            )
    }

    fn scored(&self, path: Vec<P>, slanted: bool, off: f64) -> (Score, Vec<P>) {
        let (hard, over, mut near) = self.score(&path);
        // a long leader is as bad as passing a part too near: its caption tries another side
        near += usize::from(leader_length(&path) + self.dot > LEADER_MAX);
        ((hard, over, near, slanted, off), path)
    }

    /// Upright leaders straight down from under the caption, where it sits over the item
    fn upright(&self, item: Bx) -> Vec<(Score, Vec<P>)> {
        let from_y = self.label.y1 + LEADER_OFF;
        let lo = (self.label.x0 + INSET).max(item.x0 + 1.0);
        let hi = (self.label.x1 - INSET).min(item.x1 - 1.0);
        if lo > hi {
            return Vec::new();
        }
        candidates(lo, hi, item.centre().x, self.hard, self.soft, |b| {
            (b.x0, b.x1)
        })
        .into_iter()
        .filter_map(|t| {
            let from = P::new(t, from_y);
            let end = ray_hit(from, P::new(0.0, 1.0), self.outline)?;
            Some(self.scored(vec![from, end], false, (t - item.centre().x).abs()))
        })
        .collect()
    }

    /// Slanted leaders from under the caption towards the item's middle, each one straight run; a stub first
    /// down to the row's floor when a deeper caption hangs beside this one
    fn slanted(&self, item: Bx) -> Vec<(Score, Vec<P>)> {
        let from_y = self.label.y1 + LEADER_OFF;
        let c = item.centre();
        let lo = self.label.x0 + INSET;
        let hi = (self.label.x1 - INSET).max(lo);
        let mut ts = candidates(lo, hi, c.x.clamp(lo, hi), self.hard, self.soft, |b| {
            (b.x0, b.x1)
        });
        let steps = ((hi - lo) / SLANT_STEP).floor() as usize;
        ts.extend((0..=steps).map(|k| half(lo + k as f64 * SLANT_STEP)));
        ts.into_iter()
            .filter_map(|t| {
                let from = P::new(t, self.floor.max(from_y));
                let (dx, dy) = (c.x - from.x, c.y - from.y);
                let d = dx.hypot(dy).max(1e-9);
                let end = ray_hit(from, P::new(dx / d, dy / d), self.outline)?;
                let path = if from.y > from_y + 0.5 {
                    vec![P::new(t, from_y), from, end]
                } else {
                    vec![from, end]
                };
                let length = from.distance(end);
                Some(self.scored(path, true, length))
            })
            .collect()
    }
}

/// Where along `lo..=hi` a leader may run: the ends, the point nearest `want`, and beside each obstacle
fn candidates(
    lo: f64,
    hi: f64,
    want: f64,
    hard: &[Bx],
    soft: &[Keep],
    span: impl Fn(&Bx) -> (f64, f64),
) -> Vec<f64> {
    let mut out = vec![want.clamp(lo, hi), lo, hi];
    let soft: Vec<Bx> = soft.iter().map(|k| k.bx()).collect();
    for b in hard.iter().chain(&soft) {
        let (a, z) = span(b);
        out.extend([a - 2.0, z + 2.0]);
    }
    out.retain(|t| (lo..=hi).contains(t));
    out.iter()
        .map(|t| half(*t))
        .filter(|t| (lo - 0.5..=hi + 0.5).contains(t))
        .collect()
}

/// The panels' titles, when they have any, then the drawing moved into a viewBox of its own size
fn finish(layout: &mut Layout, metrics: &dyn TextMetrics, titles: &[&str]) {
    if !titles.is_empty() {
        let top = layout
            .panels
            .iter()
            .map(|p| p.extent().y0)
            .fold(f64::INFINITY, f64::min);
        for (panel, title) in layout.panels.iter_mut().zip(titles) {
            let m = measure(&title_caption(title), Setting::Title, metrics);
            let c = panel.content();
            let x = f64::midpoint(c.x0, c.x1);
            let bx = Bx::new(
                x - m.width / 2.0,
                top - TITLE_GAP - m.height,
                x + m.width / 2.0,
                top - TITLE_GAP,
            );
            panel.title = Some(m.set(bx, Anchor::Middle, false));
        }
    }
    let extent = layout
        .panels
        .iter()
        .map(Panel::extent)
        .reduce(Bx::union)
        .unwrap_or(Bx::new(0.0, 0.0, 0.0, 0.0));
    let dy = (MARGIN - extent.y0).round();
    for panel in &mut layout.panels {
        panel.shift(dy);
    }
    layout.height = (extent.y1 + dy + MARGIN).ceil();
}

/// The titles of the sides a figure shows
pub(crate) fn title(side: Side) -> &'static str {
    match side {
        Side::Front => "Top",
        Side::Back => "Bottom, seen from below",
    }
}
