//! The geometry of a figure: a box for each element an SVG draws, in the units of its `viewBox`.
//!
//! [`read`] measures `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path` (the box over its points
//! and control points) and `text` (a chunk per `<text>` and per `<tspan>` that sets `x`), under the `translate`,
//! `scale` and `matrix` transforms of the `g` elements around them. A box is the shape's own extent: a stroke's
//! width is not added.
//!
//! Text takes its size and weight from the kit's classes, as `vz-figures.css` gives them: `text` is
//! [`TEXT_PX`], `text.small` [`TEXT_SMALL_PX`], `text.strong` weight 600 and any element with `mono` the code
//! font. `font-size` and `font-weight` attributes win. The width of a text comes from the caller's [`TextMetrics`],
//! its height from [`ASCENT`] and [`DESCENT`] of the size.
//!
//! Each shape also has its [`Outline`]: the straight pieces it draws, a curve flattened into
//! [`CURVE_STEPS`] pieces and a circle or ellipse into a polygon of [`ROUND_CORNERS`] corners, for checks that
//! need its edges rather than its box. Whether it strokes that outline comes from the kit's classes too: `line`,
//! `thin`, `accent-line`, `hatch`, `hollow` and a colour class on a `path` stroke; `head`, `faint` and a colour class
//! on another shape do not; a `stroke` attribute wins; an element without any of them strokes as its parent does.
//!
//! An element it cannot measure (an arc, a `rotate`, a unit other than `px`, a `use`, an `image`) is listed in
//! [`Geometry::unmeasured`] with its line and why, never guessed. Elements in `defs`, `clipPath`, `mask`,
//! `symbol`, `marker` and `pattern` are not drawn and are skipped. Types and a parser over a text the caller reads;
//! no I/O.

use crate::figures::{DEPTH_MAX, LineIndex, SvgError, Tag, parse_tag};

/// Items an SVG holds at most
pub const ITEMS_MAX: usize = 100_000;
/// Points a path or point list holds at most
pub const POINTS_MAX: usize = 100_000;
/// Transform functions in one `transform` attribute at most
pub const TRANSFORMS_MAX: usize = 16;
/// The largest coordinate or length read, in user units
pub const COORDINATE_MAX: f64 = 1.0e9;
/// Characters in one text chunk at most
pub const TEXT_CHARS_MAX: usize = 4096;
/// The straight pieces one curve of a path is drawn as in its outline
pub const CURVE_STEPS: usize = 8;
/// The corners of the polygon a circle or an ellipse is drawn as in its outline
pub const ROUND_CORNERS: usize = 16;

/// The font size of a `text`, in user units (`.vz-svg text` in `vz-figures.css`)
pub const TEXT_PX: f64 = 13.0;
/// The font size of a `text.small`
pub const TEXT_SMALL_PX: f64 = 11.5;
/// The weight of a `text.strong`
pub const WEIGHT_STRONG: u32 = 600;
/// The height of a text above its baseline, in sizes
pub const ASCENT: f64 = 0.8;
/// The height of a text below its baseline, in sizes
pub const DESCENT: f64 = 0.2;

/// Elements that are not drawn, and whose content is skipped
const HIDDEN: [&str; 6] = ["defs", "clipPath", "mask", "symbol", "marker", "pattern"];
/// Elements that draw but that this reader cannot measure
const UNMEASURABLE: [(&str, &str); 5] = [
    ("use", "a use is not followed"),
    ("image", "an image has no known size"),
    ("foreignObject", "a foreignObject holds HTML"),
    ("svg", "a nested svg has its own coordinates"),
    ("switch", "a switch picks its child at render time"),
];

/// A box, in user units
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// The left edge
    pub x0: f64,
    /// The top edge
    pub y0: f64,
    /// The right edge
    pub x1: f64,
    /// The bottom edge
    pub y1: f64,
}

impl Rect {
    /// The box over some points; `None` without any
    fn over(points: impl IntoIterator<Item = (f64, f64)>) -> Option<Self> {
        let mut points = points.into_iter();
        let (x, y) = points.next()?;
        let mut rect = Self {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
        };
        for (x, y) in points {
            rect.x0 = rect.x0.min(x);
            rect.y0 = rect.y0.min(y);
            rect.x1 = rect.x1.max(x);
            rect.y1 = rect.y1.max(y);
        }
        Some(rect)
    }

    /// The width
    #[must_use]
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    /// The height
    #[must_use]
    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }
}

/// What an item is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A `rect`
    Rect,
    /// A `circle`
    Circle,
    /// An `ellipse`
    Ellipse,
    /// A `line`
    Line,
    /// A `polyline`
    Polyline,
    /// A `polygon`
    Polygon,
    /// A `path`
    Path,
    /// A chunk of a `text`
    Text,
}

/// Where a text sits on its `x`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// It starts at `x`
    Start,
    /// It is centred on `x`
    Middle,
    /// It ends at `x`
    End,
}

/// What a text item says and how it is set
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// The words, whitespace collapsed
    pub content: String,
    /// Where it is set: `x` on its anchor, `y` on its baseline, in user units of the root
    pub at: (f64, f64),
    /// The font size, in user units of the root
    pub font_px: f64,
    /// Whether the weight is 600 or more
    pub bold: bool,
    /// Whether it is set in the code font
    pub mono: bool,
    /// Its anchor
    pub anchor: Anchor,
}

/// An element with its box
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The line of its start tag, counted from 1
    pub line: usize,
    /// What it is
    pub shape: Shape,
    /// Its box, in user units of the root
    pub bounds: Rect,
    /// The text of a [`Shape::Text`]
    pub text: Option<Text>,
    /// The straight pieces it draws; none for a text
    pub outline: Vec<Outline>,
    /// Whether it strokes its outline; false for a text
    pub stroked: bool,
}

/// A run of straight pieces through points, in user units of the root
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// The points in drawing order
    pub points: Vec<(f64, f64)>,
    /// Whether a piece joins the last point back to the first
    pub closed: bool,
}

impl Outline {
    /// The straight pieces, each from one point to the next
    pub fn pieces(&self) -> impl Iterator<Item = ((f64, f64), (f64, f64))> + '_ {
        let back = self
            .points
            .last()
            .zip(self.points.first())
            .filter(|_| self.closed && self.points.len() > 2)
            .map(|(a, b)| (*a, *b));
        self.points.windows(2).map(|w| (w[0], w[1])).chain(back)
    }
}

/// An element the reader cannot measure
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmeasured {
    /// The line of its start tag, counted from 1
    pub line: usize,
    /// Its name
    pub element: String,
    /// Why it has no box
    pub why: &'static str,
}

/// The measured and the unmeasured elements of an SVG, in document order
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Geometry {
    /// The `viewBox` of the root `<svg>`; `None` without one
    pub view_box: Option<Rect>,
    /// What it measured
    pub items: Vec<Item>,
    /// What it could not
    pub unmeasured: Vec<Unmeasured>,
}

/// The advance widths of text in the fonts of a figure
pub trait TextMetrics {
    /// The width of `text` set at `font_px` user units, in the page's font or, with `mono`, the code font
    fn advance(&self, text: &str, font_px: f64, bold: bool, mono: bool) -> f64;
}

/// A transform: `x' = a x + c y + e`, `y' = b x + d y + f`
#[derive(Debug, Clone, Copy)]
struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Affine {
    const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// This transform applied after `inner`
    fn after(self, inner: Self) -> Self {
        Self {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    fn apply(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// Whether it only scales and moves: a box stays a box
    fn axis_aligned(&self) -> bool {
        self.b == 0.0 && self.c == 0.0
    }

    /// The box over a box's corners
    fn rect(&self, r: Rect) -> Rect {
        Rect::over([
            self.apply((r.x0, r.y0)),
            self.apply((r.x1, r.y0)),
            self.apply((r.x1, r.y1)),
            self.apply((r.x0, r.y1)),
        ])
        .unwrap_or(r)
    }
}

/// What text inherits down the tree
#[derive(Debug, Clone, Copy)]
struct Style {
    font_px: f64,
    bold: bool,
    mono: bool,
    anchor: Anchor,
    stroke: bool,
}

/// An open element
struct Frame<'a> {
    name: &'a str,
    /// Its transform to the root, or why it has none
    ctm: Result<Affine, &'static str>,
    hidden: bool,
    style: Style,
}

/// A run of one style inside a chunk
struct Run {
    text: String,
    style: Style,
}

/// Text from one position: a `<text>`, or a `<tspan>` with an `x`
struct Chunk {
    line: usize,
    at: (f64, f64),
    anchor: Anchor,
    runs: Vec<Run>,
}

/// A `<text>` being read
struct TextState {
    ctm: Result<Affine, &'static str>,
    chunks: Vec<Chunk>,
    /// Why the text cannot be measured
    lost: Option<(usize, &'static str)>,
    /// The depth of its frame
    depth: usize,
}

/// The kit's classes that stroke an element's outline
const STROKE_CLASSES: [&str; 5] = ["line", "thin", "accent-line", "hatch", "hollow"];
/// The kit's colour classes: they fill a shape, and stroke a `path`
const COLOUR_CLASSES: [&str; 8] = [
    "blue", "green", "purple", "amber", "teal", "red", "accent", "ink",
];

/// Whether the kit's classes stroke an element, if they decide it
fn class_stroke(local: &str, classes: &[&str]) -> Option<bool> {
    let has = |set: &[&str]| classes.iter().any(|c| set.contains(c));
    if classes.contains(&"head") {
        Some(false)
    } else if has(&STROKE_CLASSES) || (local == "path" && has(&COLOUR_CLASSES)) {
        Some(true)
    } else if classes.contains(&"faint") || has(&COLOUR_CLASSES) {
        Some(false)
    } else {
        None
    }
}

/// The style of an element: what it sets over its parent's, and why it cannot be read if it cannot
fn element_style(tag: &Tag<'_>, local: &str, parent: Style) -> (Style, Option<&'static str>) {
    let is_text = local == "text";
    let mut style = parent;
    let classes: Vec<&str> = attribute(tag, "class")
        .map(|c| c.split_whitespace().collect())
        .unwrap_or_default();
    style.mono |= classes.contains(&"mono");
    if let Some(stroke) = class_stroke(local, &classes) {
        style.stroke = stroke;
    }
    if let Some(value) = attribute(tag, "stroke") {
        style.stroke = value.trim() != "none";
    }
    if is_text {
        if classes.contains(&"small") {
            style.font_px = TEXT_SMALL_PX;
        }
        style.bold |= classes.contains(&"strong");
    }
    let mut lost = None;
    if let Some(value) = attribute(tag, "text-anchor") {
        match value.trim() {
            "start" => style.anchor = Anchor::Start,
            "middle" => style.anchor = Anchor::Middle,
            "end" => style.anchor = Anchor::End,
            _ => lost = Some("a text-anchor other than start, middle or end"),
        }
    }
    if let Some(value) = attribute(tag, "font-size") {
        match length(value) {
            Some(px) if px > 0.0 => style.font_px = px,
            _ => lost = Some("a font-size that is no number of px"),
        }
    }
    if let Some(value) = attribute(tag, "font-weight") {
        match value.trim() {
            "bold" | "bolder" => style.bold = true,
            "normal" | "lighter" => style.bold = false,
            w => match w.parse::<u32>() {
                Ok(w) => style.bold = w >= WEIGHT_STRONG,
                Err(_) => lost = Some("a font-weight that is no number"),
            },
        }
    }
    (style, lost)
}

/// Reads the boxes of an SVG's elements (see the module)
///
/// # Errors
///
/// A comment, tag or attribute is not closed, the first element is no `<svg>`, elements nest deeper than
/// [`DEPTH_MAX`], or the SVG holds more than [`ITEMS_MAX`] items.
pub fn read(text: &str, metrics: &dyn TextMetrics) -> Result<Geometry, SvgError> {
    let mut reader = Reader {
        lines: LineIndex::new(text),
        metrics,
        geometry: Geometry::default(),
        stack: Vec::new(),
        root_seen: false,
        text: None,
    };
    let mut at = 0;
    while at < text.len() {
        at += reader.step(&text[at..], at)?;
    }
    if !reader.root_seen {
        return Err(SvgError {
            line: 1,
            what: "no <svg> element",
        });
    }
    Ok(reader.geometry)
}

struct Reader<'a, 'm> {
    lines: LineIndex,
    metrics: &'m dyn TextMetrics,
    geometry: Geometry,
    stack: Vec<Frame<'a>>,
    root_seen: bool,
    text: Option<TextState>,
}

impl<'a> Reader<'a, '_> {
    fn step(&mut self, rest: &'a str, at: usize) -> Result<usize, SvgError> {
        let line = self.lines.line(at);
        let err = |what| SvgError { line, what };
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            self.characters(&rest[..end]);
            return Ok(end);
        }
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let end = body
                .find("]]>")
                .ok_or_else(|| err("a CDATA section is not closed"))?;
            self.add_text(&body[..end]);
            return Ok(9 + end + 3);
        }
        let skip = [("<!--", "-->"), ("<?", "?>"), ("<!", ">")]
            .into_iter()
            .find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = skip {
            let end = rest[open.len()..]
                .find(close)
                .ok_or_else(|| err("a comment or declaration is not closed"))?;
            return Ok(open.len() + end + close.len());
        }
        let (tag, len) =
            parse_tag(rest, at, &self.lines).ok_or_else(|| err("a tag is not closed"))?;
        if tag.closes {
            self.close();
        } else {
            self.open(&tag, line).map_err(err)?;
            if tag.empty {
                self.close();
            }
        }
        Ok(len)
    }

    fn unmeasured(&mut self, line: usize, element: &str, why: &'static str) {
        self.geometry.unmeasured.push(Unmeasured {
            line,
            element: element.to_owned(),
            why,
        });
    }

    fn push(&mut self, item: Item) -> Result<(), &'static str> {
        if self.geometry.items.len() >= ITEMS_MAX {
            return Err("too many elements");
        }
        self.geometry.items.push(item);
        Ok(())
    }

    fn open(&mut self, tag: &Tag<'a>, line: usize) -> Result<(), &'static str> {
        let local = tag.name.rsplit(':').next().unwrap_or(tag.name);
        if self.stack.len() >= DEPTH_MAX {
            return Err("elements nest too deep");
        }
        let parent = self.stack.last();
        let style = parent.map_or(
            Style {
                font_px: TEXT_PX,
                bold: false,
                mono: false,
                anchor: Anchor::Start,
                stroke: false,
            },
            |p| p.style,
        );
        let hidden = parent.is_some_and(|p| p.hidden) || HIDDEN.contains(&local);
        let parent_ctm = parent.map_or(Ok(Affine::IDENTITY), |p| p.ctm);
        let ctm = match (parent_ctm, attribute(tag, "transform")) {
            (Ok(parent), Some(value)) => transform(value).map(|own| parent.after(own)),
            (parent, _) => parent,
        };
        let is_text = local == "text";
        let (style, lost) = element_style(tag, local, style);
        if !hidden && self.text.is_none() && !self.stack.is_empty() {
            self.draw(tag, local, line, &ctm, style.stroke)?;
        } else if !hidden && self.text.is_some() {
            self.inside_text(tag, local, line, &ctm, style, lost);
        }
        self.stack.push(Frame {
            name: local,
            ctm,
            hidden,
            style,
        });
        if !self.root_seen {
            if local != "svg" {
                return Err("the first element is no <svg>");
            }
            self.root_seen = true;
            self.root(tag, line);
        }
        if is_text && !hidden && self.text.is_none() {
            self.text = Some(TextState {
                ctm,
                chunks: Vec::new(),
                lost: None,
                depth: self.stack.len(),
            });
            self.begin_text(tag, line, style, lost);
        }
        Ok(())
    }

    /// The root `<svg>`: its `viewBox`
    fn root(&mut self, tag: &Tag<'a>, line: usize) {
        let Some(value) = attribute(tag, "viewBox") else {
            return;
        };
        let numbers: Option<Vec<f64>> = value
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(number)
            .collect();
        match numbers.as_deref() {
            Some(&[x, y, w, h]) if w > 0.0 && h > 0.0 => {
                self.geometry.view_box = Some(Rect {
                    x0: x,
                    y0: y,
                    x1: x + w,
                    y1: y + h,
                });
            }
            _ => self.unmeasured(
                line,
                "svg",
                "a viewBox of other than four numbers, or an empty one",
            ),
        }
    }

    /// A drawing element outside a text
    fn draw(
        &mut self,
        tag: &Tag<'a>,
        local: &str,
        line: usize,
        ctm: &Result<Affine, &'static str>,
        stroked: bool,
    ) -> Result<(), &'static str> {
        let shape = match local {
            "rect" => Shape::Rect,
            "circle" => Shape::Circle,
            "ellipse" => Shape::Ellipse,
            "line" => Shape::Line,
            "polyline" => Shape::Polyline,
            "polygon" => Shape::Polygon,
            "path" => Shape::Path,
            _ => {
                if let Some((_, why)) = UNMEASURABLE.iter().find(|(name, _)| *name == local) {
                    self.unmeasured(line, local, why);
                }
                return Ok(());
            }
        };
        let measured = match ctm {
            Ok(ctm) => measure(shape, tag, ctm),
            Err(why) => Err(*why),
        };
        match measured {
            Ok((bounds, outline)) => self.push(Item {
                line,
                shape,
                bounds,
                text: None,
                outline,
                stroked,
            })?,
            Err(why) => self.unmeasured(line, local, why),
        }
        Ok(())
    }

    /// Text starts: its first chunk
    fn begin_text(&mut self, tag: &Tag<'a>, line: usize, style: Style, lost: Option<&'static str>) {
        let at = match (position(tag, "x"), position(tag, "y")) {
            (Ok(x), Ok(y)) => Some((x.unwrap_or(0.0), y.unwrap_or(0.0))),
            _ => None,
        };
        let dy = position(tag, "dy");
        let dx = position(tag, "dx");
        let state = self.text.as_mut().expect("a text is open");
        state.lost = lost.map(|why| (line, why));
        match (at, dx, dy) {
            (Some((x, y)), Ok(dx), Ok(dy)) => state.chunks.push(Chunk {
                line,
                at: (x + dx.unwrap_or(0.0), y + dy.unwrap_or(0.0)),
                anchor: style.anchor,
                runs: Vec::new(),
            }),
            _ => {
                state
                    .lost
                    .get_or_insert((line, "a text position that is no list of one px number"));
            }
        }
    }

    /// An element inside a text: only `tspan` is read
    fn inside_text(
        &mut self,
        tag: &Tag<'a>,
        local: &str,
        line: usize,
        ctm: &Result<Affine, &'static str>,
        style: Style,
        lost: Option<&'static str>,
    ) {
        let state = self.text.as_mut().expect("a text is open");
        if ctm.is_err() {
            state
                .lost
                .get_or_insert((line, "a transform it cannot read"));
        }
        if let Some(why) = lost {
            state.lost.get_or_insert((line, why));
        }
        if local != "tspan" {
            state
                .lost
                .get_or_insert((line, "an element inside a text other than a tspan"));
            return;
        }
        let x = position(tag, "x");
        let y = position(tag, "y");
        let dx = position(tag, "dx");
        let dy = position(tag, "dy");
        match (x, y, dx, dy) {
            (Ok(None), Ok(None), Ok(None), Ok(None)) => {}
            (Ok(Some(x)), Ok(y), Ok(dx), Ok(dy)) => {
                let base = state.chunks.last().map_or(0.0, |c| c.at.1);
                state.chunks.push(Chunk {
                    line,
                    at: (x + dx.unwrap_or(0.0), y.unwrap_or(base) + dy.unwrap_or(0.0)),
                    anchor: style.anchor,
                    runs: Vec::new(),
                });
            }
            (Ok(None), _, _, _) => {
                state
                    .lost
                    .get_or_insert((line, "a tspan moved without an x"));
            }
            _ => {
                state
                    .lost
                    .get_or_insert((line, "a tspan position that is no list of one px number"));
            }
        }
    }

    fn characters(&mut self, text: &str) {
        self.add_text(text);
    }

    /// Text inside a `<text>`
    fn add_text(&mut self, text: &str) {
        let Some(state) = self.text.as_mut() else {
            return;
        };
        let Some(frame) = self.stack.last() else {
            return;
        };
        let Some(chunk) = state.chunks.last_mut() else {
            return;
        };
        let text = unescape(text);
        chunk.runs.push(Run {
            text,
            style: frame.style,
        });
    }

    fn close(&mut self) {
        let Some(frame) = self.stack.pop() else {
            return;
        };
        if frame.name == "text"
            && let Some(state) = self.text.take_if(|s| s.depth == self.stack.len() + 1)
        {
            self.finish_text(state);
        }
    }

    /// A text's element ends: its chunks become items
    fn finish_text(&mut self, state: TextState) {
        let line = state.chunks.first().map_or(0, |c| c.line);
        if let Some((at, why)) = state.lost {
            self.unmeasured(at, "text", why);
            return;
        }
        let ctm = match state.ctm {
            Ok(ctm) if ctm.axis_aligned() => ctm,
            Ok(_) => {
                self.unmeasured(line, "text", "a text under a rotating or skewing matrix");
                return;
            }
            Err(why) => {
                self.unmeasured(line, "text", why);
                return;
            }
        };
        for chunk in state.chunks {
            let runs = collapse(chunk.runs);
            let content: String = runs.iter().map(|r| r.text.as_str()).collect();
            if content.is_empty() {
                continue;
            }
            if content.chars().count() > TEXT_CHARS_MAX {
                self.unmeasured(chunk.line, "text", "a text longer than TEXT_CHARS_MAX");
                continue;
            }
            let width: f64 = runs
                .iter()
                .map(|r| {
                    self.metrics
                        .advance(&r.text, r.style.font_px, r.style.bold, r.style.mono)
                })
                .sum();
            let font_px = runs.iter().map(|r| r.style.font_px).fold(0.0, f64::max);
            let first = runs[0].style;
            let (x, y) = chunk.at;
            let x0 = match chunk.anchor {
                Anchor::Start => x,
                Anchor::Middle => x - width / 2.0,
                Anchor::End => x - width,
            };
            let local = Rect {
                x0,
                y0: y - ASCENT * font_px,
                x1: x0 + width,
                y1: y + DESCENT * font_px,
            };
            let bounds = ctm.rect(local);
            let item = Item {
                line: chunk.line,
                shape: Shape::Text,
                bounds,
                outline: Vec::new(),
                stroked: false,
                text: Some(Text {
                    at: ctm.apply((x, y)),
                    content,
                    font_px: font_px * ctm.d.abs(),
                    bold: runs.iter().any(|r| r.style.bold),
                    mono: first.mono,
                    anchor: chunk.anchor,
                }),
            };
            if self.push(item).is_err() {
                self.unmeasured(chunk.line, "text", "too many elements");
            }
        }
    }
}

/// The runs of a chunk with whitespace collapsed to single spaces, the ends trimmed, empty runs dropped
fn collapse(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut space = true;
    for run in runs {
        let mut text = String::new();
        for c in run.text.chars() {
            if c.is_whitespace() {
                if !space {
                    text.push(' ');
                }
                space = true;
            } else {
                text.push(c);
                space = false;
            }
        }
        if !text.is_empty() {
            out.push(Run {
                text,
                style: run.style,
            });
        }
    }
    if let Some(last) = out.last_mut() {
        let trimmed = last.text.trim_end().len();
        last.text.truncate(trimmed);
    }
    out.retain(|r| !r.text.is_empty());
    out
}

/// The characters of a text with the XML entities decoded; one it does not know stays as written
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name
                    .strip_prefix("#x")
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            c.map(|c| (c, end))
        });
        if let Some((c, end)) = decoded {
            out.push(c);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// An attribute's value
fn attribute<'a>(tag: &Tag<'a>, name: &str) -> Option<&'a str> {
    tag.attributes
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, v, _)| *v)
}

/// A finite number within [`COORDINATE_MAX`]
fn number(text: &str) -> Option<f64> {
    let v: f64 = text.parse().ok()?;
    (v.is_finite() && v.abs() <= COORDINATE_MAX).then_some(v)
}

/// A length: a number, with or without `px`; any other unit is not read
fn length(text: &str) -> Option<f64> {
    let text = text.trim();
    number(text.strip_suffix("px").unwrap_or(text).trim_end())
}

/// A length attribute: `Ok(None)` when absent, `Err` when it is not a length
fn position(tag: &Tag<'_>, name: &str) -> Result<Option<f64>, ()> {
    attribute(tag, name).map_or(Ok(None), |v| length(v).map(Some).ok_or(()))
}

/// A length attribute that must be present
fn required(tag: &Tag<'_>, name: &str, why: &'static str) -> Result<f64, &'static str> {
    attribute(tag, name).and_then(length).ok_or(why)
}

/// A length attribute with a default when absent
fn optional(tag: &Tag<'_>, name: &str) -> Result<f64, &'static str> {
    position(tag, name)
        .map(|v| v.unwrap_or(0.0))
        .map_err(|()| "a length that is no number of px")
}

/// One transform function
fn transform_function(name: &str, args: &[f64]) -> Result<Affine, &'static str> {
    let id = Affine::IDENTITY;
    Ok(match (name, args) {
        ("translate", &[x]) => Affine { e: x, ..id },
        ("translate", &[x, y]) => Affine { e: x, f: y, ..id },
        ("scale", &[s]) => Affine { a: s, d: s, ..id },
        ("scale", &[x, y]) => Affine { a: x, d: y, ..id },
        ("matrix", &[a, b, c, d, e, f]) => Affine { a, b, c, d, e, f },
        ("translate" | "scale" | "matrix", _) => {
            return Err("a transform function with the wrong number of arguments");
        }
        _ => return Err("a transform other than translate, scale and matrix"),
    })
}

/// A `transform` attribute
fn transform(value: &str) -> Result<Affine, &'static str> {
    let mut out = Affine::IDENTITY;
    let mut rest = value.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    let mut count = 0;
    while !rest.is_empty() {
        count += 1;
        if count > TRANSFORMS_MAX {
            return Err("more transform functions than TRANSFORMS_MAX");
        }
        let open = rest.find('(').ok_or("a transform it cannot read")?;
        let close = rest.find(')').ok_or("a transform it cannot read")?;
        if close < open {
            return Err("a transform it cannot read");
        }
        let name = rest[..open].trim();
        let args: Option<Vec<f64>> = rest[open + 1..close]
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(number)
            .collect();
        let args = args.ok_or("a transform argument that is no number")?;
        let own = transform_function(name, &args)?;
        out = out.after(own);
        rest = rest[close + 1..].trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }
    Ok(out)
}

/// The box and the outline of a shape element under `ctm`
fn measure(
    shape: Shape,
    tag: &Tag<'_>,
    ctm: &Affine,
) -> Result<(Rect, Vec<Outline>), &'static str> {
    let (points, outline) = match shape {
        Shape::Rect => return measure_rect(tag, ctm),
        Shape::Circle | Shape::Ellipse => return measure_round(shape, tag, ctm),
        Shape::Line => {
            let ends = vec![
                (optional(tag, "x1")?, optional(tag, "y1")?),
                (optional(tag, "x2")?, optional(tag, "y2")?),
            ];
            (ends.clone(), vec![open(ends)])
        }
        Shape::Polyline | Shape::Polygon => {
            let points = point_list(attribute(tag, "points").ok_or("a shape without points")?)?;
            let outline = Outline {
                points: points.clone(),
                closed: shape == Shape::Polygon,
            };
            (points, vec![outline])
        }
        Shape::Path => path_points(attribute(tag, "d").ok_or("a path without d")?)?,
        Shape::Text => return Err("a text is measured as a chunk"),
    };
    let bounds =
        Rect::over(points.into_iter().map(|p| ctm.apply(p))).ok_or("a shape without points")?;
    let outline = outline
        .into_iter()
        .map(|o| Outline {
            points: o.points.into_iter().map(|p| ctm.apply(p)).collect(),
            closed: o.closed,
        })
        .collect();
    Ok((bounds, outline))
}

/// An open outline through `points`
fn open(points: Vec<(f64, f64)>) -> Outline {
    Outline {
        points,
        closed: false,
    }
}

/// The box and the outline of a `rect`; rounded corners are drawn square
fn measure_rect(tag: &Tag<'_>, ctm: &Affine) -> Result<(Rect, Vec<Outline>), &'static str> {
    let (x, y) = (optional(tag, "x")?, optional(tag, "y")?);
    let w = required(tag, "width", "a rect without a width in px")?;
    let h = required(tag, "height", "a rect without a height in px")?;
    if w < 0.0 || h < 0.0 {
        return Err("a negative size");
    }
    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    let outline = Outline {
        points: corners.iter().map(|p| ctm.apply(*p)).collect(),
        closed: true,
    };
    let bounds = ctm.rect(Rect {
        x0: x,
        y0: y,
        x1: x + w,
        y1: y + h,
    });
    Ok((bounds, vec![outline]))
}

/// The corners of a polygon of [`ROUND_CORNERS`] corners on the unit circle, from 3 o'clock on. Square roots only,
/// so every platform draws the same corners.
fn unit_round() -> [(f64, f64); ROUND_CORNERS] {
    let s2 = std::f64::consts::FRAC_1_SQRT_2;
    let c1 = (2.0 + std::f64::consts::SQRT_2).sqrt() / 2.0;
    let s1 = (2.0 - std::f64::consts::SQRT_2).sqrt() / 2.0;
    // a sixteenth of a turn apart: cos and sin of 0, 22.5, 45 and 67.5 degrees, then by quarter turns
    let quarter = [(1.0, 0.0), (c1, s1), (s2, s2), (s1, c1)];
    let mut out = [(0.0, 0.0); ROUND_CORNERS];
    for (i, slot) in out.iter_mut().enumerate() {
        let (c, s) = quarter[i % 4];
        *slot = match i / 4 {
            0 => (c, s),
            1 => (-s, c),
            2 => (-c, -s),
            _ => (s, -c),
        };
    }
    out
}

/// The box and the outline of a `circle` or an `ellipse`
fn measure_round(
    shape: Shape,
    tag: &Tag<'_>,
    ctm: &Affine,
) -> Result<(Rect, Vec<Outline>), &'static str> {
    let (cx, cy) = (optional(tag, "cx")?, optional(tag, "cy")?);
    let (rx, ry) = if shape == Shape::Circle {
        let r = required(tag, "r", "a circle without an r in px")?;
        (r, r)
    } else {
        (
            required(tag, "rx", "an ellipse without an rx in px")?,
            required(tag, "ry", "an ellipse without an ry in px")?,
        )
    };
    if rx < 0.0 || ry < 0.0 {
        return Err("a negative size");
    }
    if !ctm.axis_aligned() {
        return Err("a circle or ellipse under a rotating or skewing matrix");
    }
    let outline = Outline {
        points: unit_round()
            .iter()
            .map(|(c, s)| ctm.apply((cx + rx * c, cy + ry * s)))
            .collect(),
        closed: true,
    };
    let bounds = ctm.rect(Rect {
        x0: cx - rx,
        y0: cy - ry,
        x1: cx + rx,
        y1: cy + ry,
    });
    Ok((bounds, vec![outline]))
}

/// A `points` list: pairs of numbers
fn point_list(value: &str) -> Result<Vec<(f64, f64)>, &'static str> {
    let numbers: Option<Vec<f64>> = value
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(number)
        .collect();
    let numbers = numbers.ok_or("points that are no numbers")?;
    if numbers.len() % 2 != 0 {
        return Err("points of an odd count of numbers");
    }
    if numbers.len() / 2 > POINTS_MAX {
        return Err("more points than POINTS_MAX");
    }
    Ok(numbers.chunks(2).map(|p| (p[0], p[1])).collect())
}

/// The numbers of path data after a command letter
struct Scanner<'a> {
    rest: &'a str,
}

impl Scanner<'_> {
    fn skip(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    /// The next number, `None` at a letter or the end
    fn number(&mut self) -> Option<f64> {
        self.skip();
        let bytes = self.rest.as_bytes();
        let mut i = 0;
        if matches!(bytes.first(), Some(b'+' | b'-')) {
            i += 1;
        }
        let digits = |from: usize| {
            bytes[from..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count()
        };
        let whole = digits(i);
        i += whole;
        let mut fraction = 0;
        if bytes.get(i) == Some(&b'.') {
            fraction = digits(i + 1);
            i += 1 + fraction;
        }
        if whole + fraction == 0 {
            return None;
        }
        if matches!(bytes.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(bytes.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            let exp = digits(j);
            if exp > 0 {
                i = j + exp;
            }
        }
        let value = number(&self.rest[..i])?;
        self.rest = &self.rest[i..];
        Some(value)
    }

    /// The next command letter, `None` at the end
    fn command(&mut self) -> Option<char> {
        self.skip();
        let c = self.rest.chars().next()?;
        c.is_ascii_alphabetic().then(|| {
            self.rest = &self.rest[1..];
            c
        })
    }

    fn at_end(&mut self) -> bool {
        self.skip();
        self.rest.is_empty()
    }
}

/// The control point `S` or `T` implies: the last one of kind `kind` mirrored through `at`, else `at`
fn reflected(at: (f64, f64), control: Option<((f64, f64), char)>, kind: char) -> (f64, f64) {
    match control {
        Some((c, k)) if k == kind => (2.0 * at.0 - c.0, 2.0 * at.1 - c.1),
        _ => at,
    }
}

/// The pen of a path being read: where it is, where the subpath began, the last control point and what left it
struct Pen {
    points: Vec<(f64, f64)>,
    /// The subpaths drawn, curves flattened
    subpaths: Vec<Outline>,
    at: (f64, f64),
    start: (f64, f64),
    /// The last control point, and whether a cubic (`C`, `S`) or a quadratic (`Q`, `T`) left it
    control: Option<((f64, f64), char)>,
}

impl Pen {
    /// A coordinate pair at the scanner, relative to the pen when `relative`
    fn pair(&self, scan: &mut Scanner<'_>, relative: bool) -> Result<(f64, f64), &'static str> {
        let (ox, oy) = if relative { self.at } else { (0.0, 0.0) };
        let x = scan.number().ok_or(PATH_BAD)?;
        let y = scan.number().ok_or(PATH_BAD)?;
        Ok((ox + x, oy + y))
    }

    /// A curve to the scanner's point through `control`, left by `kind`
    fn curve(&mut self, controls: &[(f64, f64)], end: (f64, f64), kind: char) {
        let from = self.at;
        self.points.extend_from_slice(controls);
        self.points.push(end);
        for step in 1..=CURVE_STEPS {
            let t = step as f64 / CURVE_STEPS as f64;
            self.draw_to(bezier(from, controls, end, t));
        }
        self.control = controls.last().map(|c| (*c, kind));
        self.at = end;
    }

    /// A straight piece of the outline to `p`; after a close it starts a new subpath where the last one began
    fn draw_to(&mut self, p: (f64, f64)) {
        match self.subpaths.last_mut() {
            Some(open) if !open.closed => open.points.push(p),
            _ => self.subpaths.push(Outline {
                points: vec![self.start, p],
                closed: false,
            }),
        }
    }

    /// One command's numbers
    fn segment(&mut self, command: char, scan: &mut Scanner<'_>) -> Result<(), &'static str> {
        let relative = command.is_ascii_lowercase();
        match command.to_ascii_uppercase() {
            'M' | 'L' => {
                let p = self.pair(scan, relative)?;
                self.points.push(p);
                if command.eq_ignore_ascii_case(&'M') {
                    self.start = p;
                    self.subpaths.push(open(vec![p]));
                } else {
                    self.draw_to(p);
                }
                self.at = p;
                self.control = None;
            }
            'Z' => {
                if let Some(last) = self.subpaths.last_mut() {
                    last.closed = true;
                }
                self.at = self.start;
                self.control = None;
            }
            'H' | 'V' => {
                let v = scan.number().ok_or(PATH_BAD)?;
                let base = if relative { self.at } else { (0.0, 0.0) };
                self.at = if command.eq_ignore_ascii_case(&'H') {
                    (base.0 + v, self.at.1)
                } else {
                    (self.at.0, base.1 + v)
                };
                self.points.push(self.at);
                self.draw_to(self.at);
                self.control = None;
            }
            'A' => return Err("an arc"),
            _ => self.curve_segment(command, scan)?,
        }
        Ok(())
    }

    /// One curve command's numbers
    fn curve_segment(&mut self, command: char, scan: &mut Scanner<'_>) -> Result<(), &'static str> {
        let relative = command.is_ascii_lowercase();
        match command.to_ascii_uppercase() {
            'C' => {
                let c1 = self.pair(scan, relative)?;
                let c2 = self.pair(scan, relative)?;
                let end = self.pair(scan, relative)?;
                self.curve(&[c1, c2], end, 'C');
            }
            'S' => {
                let c1 = reflected(self.at, self.control, 'C');
                let c2 = self.pair(scan, relative)?;
                let end = self.pair(scan, relative)?;
                self.curve(&[c1, c2], end, 'C');
            }
            'Q' => {
                let c = self.pair(scan, relative)?;
                let end = self.pair(scan, relative)?;
                self.curve(&[c], end, 'Q');
            }
            'T' => {
                let c = reflected(self.at, self.control, 'Q');
                let end = self.pair(scan, relative)?;
                self.curve(&[c], end, 'Q');
            }
            _ => return Err(PATH_BAD),
        }
        Ok(())
    }
}

const PATH_BAD: &str = "path data it cannot read";

/// The point at `t` of a quadratic (one control) or cubic (two controls) curve
fn bezier(from: (f64, f64), controls: &[(f64, f64)], end: (f64, f64), t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let mix = |a: f64, b: f64, c: f64, d: Option<f64>| match d {
        None => u * u * a + 2.0 * u * t * b + t * t * c,
        Some(d) => u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d,
    };
    match controls {
        [c] => (mix(from.0, c.0, end.0, None), mix(from.1, c.1, end.1, None)),
        [c1, c2] => (
            mix(from.0, c1.0, c2.0, Some(end.0)),
            mix(from.1, c1.1, c2.1, Some(end.1)),
        ),
        _ => end,
    }
}

/// A shape's points and control points, and the outlines it draws, in its own coordinates
type Drawn = (Vec<(f64, f64)>, Vec<Outline>);

/// The points and control points of path data, and its subpaths, in the path's own coordinates
fn path_points(d: &str) -> Result<Drawn, &'static str> {
    let mut scan = Scanner { rest: d };
    let mut pen = Pen {
        points: Vec::new(),
        subpaths: Vec::new(),
        at: (0.0, 0.0),
        start: (0.0, 0.0),
        control: None,
    };
    let mut command = scan.command().ok_or(PATH_BAD)?;
    if !matches!(command, 'M' | 'm') {
        return Err("path data that does not start with a move");
    }
    loop {
        pen.segment(command, &mut scan)?;
        let drawn: usize = pen.subpaths.iter().map(|o| o.points.len()).sum();
        if pen.points.len() > POINTS_MAX || drawn > POINTS_MAX {
            return Err("more points than POINTS_MAX");
        }
        // More numbers after a move repeat as lines
        if matches!(command, 'M' | 'm') {
            command = if command == 'm' { 'l' } else { 'L' };
        }
        // `Z` takes no numbers, so a number after it is an error and a letter the next command
        if scan.at_end() {
            break;
        }
        if let Some(c) = scan.command() {
            command = c;
        } else if command.eq_ignore_ascii_case(&'Z') {
            return Err(PATH_BAD);
        }
    }
    Ok((pen.points, pen.subpaths))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Wide;

    impl TextMetrics for Wide {
        fn advance(&self, text: &str, font_px: f64, _: bool, _: bool) -> f64 {
            text.chars().count() as f64 * font_px
        }
    }

    fn unmeasured(svg: &str) -> Vec<&'static str> {
        read(svg, &Wide)
            .unwrap()
            .unmeasured
            .iter()
            .map(|u| u.why)
            .collect()
    }

    #[test]
    fn more_items_than_the_maximum_are_refused() {
        let rects = "<rect width=\"1\" height=\"1\"/>".repeat(ITEMS_MAX + 1);
        let error = read(&format!("<svg>{rects}</svg>"), &Wide).unwrap_err();
        assert_eq!(error.to_string(), "line 1: too many elements");
        let rects = "<rect width=\"1\" height=\"1\"/>".repeat(ITEMS_MAX);
        assert_eq!(
            read(&format!("<svg>{rects}</svg>"), &Wide)
                .unwrap()
                .items
                .len(),
            ITEMS_MAX
        );
    }

    #[test]
    fn a_path_or_point_list_over_the_maximum_is_unmeasured() {
        let path = format!("M0 0{}", "L1 1".repeat(POINTS_MAX));
        let points = "1 1 ".repeat(POINTS_MAX + 1);
        let svg = format!("<svg><path d=\"{path}\"/><polygon points=\"{points}\"/></svg>");
        assert_eq!(
            unmeasured(&svg),
            ["more points than POINTS_MAX", "more points than POINTS_MAX"]
        );
    }

    #[test]
    fn more_transform_functions_than_the_maximum_are_unmeasured() {
        let t = "translate(1)".repeat(TRANSFORMS_MAX + 1);
        let svg = format!("<svg><rect width=\"1\" height=\"1\" transform=\"{t}\"/></svg>");
        assert_eq!(
            unmeasured(&svg),
            ["more transform functions than TRANSFORMS_MAX"]
        );
        let t = "translate(1)".repeat(TRANSFORMS_MAX);
        let svg = format!("<svg><rect width=\"1\" height=\"1\" transform=\"{t}\"/></svg>");
        assert_eq!(read(&svg, &Wide).unwrap().items[0].bounds.x0, 16.0);
    }

    #[test]
    fn a_coordinate_over_the_maximum_is_unmeasured() {
        let svg =
            "<svg><rect width=\"1e10\" height=\"1\"/><rect width=\"1e9\" height=\"1\"/></svg>";
        let g = read(svg, &Wide).unwrap();
        assert_eq!(g.items.len(), 1);
        assert_eq!(g.unmeasured.len(), 1);
    }

    #[test]
    fn a_text_over_the_maximum_is_unmeasured() {
        let word = "x".repeat(TEXT_CHARS_MAX + 1);
        let svg = format!("<svg><text x=\"0\" y=\"0\">{word}</text></svg>");
        assert_eq!(unmeasured(&svg), ["a text longer than TEXT_CHARS_MAX"]);
    }

    #[test]
    fn a_text_takes_its_height_from_its_size() {
        let g = read(
            "<svg><text x=\"0\" y=\"10\" class=\"small\">ab</text></svg>",
            &Wide,
        )
        .unwrap();
        let b = g.items[0].bounds;
        assert_eq!((b.x0, b.x1), (0.0, 2.0 * TEXT_SMALL_PX));
        assert!((b.y0 - (10.0 - ASCENT * TEXT_SMALL_PX)).abs() < 1e-9);
        assert!((b.y1 - (10.0 + DESCENT * TEXT_SMALL_PX)).abs() < 1e-9);
    }

    fn stroked(svg: &str) -> Vec<bool> {
        read(svg, &Wide)
            .unwrap()
            .items
            .iter()
            .map(|i| i.stroked)
            .collect()
    }

    #[test]
    fn a_shape_strokes_by_the_kits_classes_its_attribute_or_its_parent() {
        let svg = concat!(
            "<svg>",
            "<path d=\"M0 0 H9\" class=\"line\"/><path d=\"M0 0 H9\" class=\"faint\"/>",
            "<path d=\"M0 0 H9\" class=\"blue\"/><rect width=\"9\" height=\"9\" class=\"blue\"/>",
            "<rect width=\"9\" height=\"9\" class=\"thin\"/><path d=\"M0 0 H9\" class=\"line head\"/>",
            "<rect width=\"9\" height=\"9\" stroke=\"#000\"/><path d=\"M0 0 H9\" class=\"line\" stroke=\"none\"/>",
            "<g class=\"thin\"><circle r=\"3\"/></g><circle r=\"3\"/><text>a</text>",
            "</svg>"
        );
        assert_eq!(
            stroked(svg),
            [
                true, false, true, false, true, false, true, false, true, false, false
            ]
        );
    }

    #[test]
    fn an_outline_closes_or_runs_open_piece_by_piece() {
        let g = read(
            "<svg><rect x=\"1\" y=\"2\" width=\"3\" height=\"4\"/><path d=\"M0 0 H5 V5 M9 9 L9 0 Z\"/></svg>",
            &Wide,
        )
        .unwrap();
        let rect = &g.items[0].outline;
        assert_eq!(rect.len(), 1);
        assert!(rect[0].closed);
        assert_eq!(rect[0].pieces().count(), 4);
        let path = &g.items[1].outline;
        assert_eq!(
            path.iter()
                .map(|o| (o.points.clone(), o.closed))
                .collect::<Vec<_>>(),
            [
                (vec![(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)], false),
                (vec![(9.0, 9.0), (9.0, 0.0)], true),
            ]
        );
        assert_eq!(path[1].pieces().count(), 1);
    }
}
