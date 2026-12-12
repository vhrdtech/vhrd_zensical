//! What one side of the board shows, in millimetres: the outline, holes and the selected items, each with its look
//! and caption; the bottom side mirrored, as seen from below

use crate::geom::{Bx, P, arc_points, area, cubics};
use std::collections::BTreeSet;
use vz_core::board::diagram::{Colour, Diagram, Item, Look, Selection, Shape, Turn};
use vz_core::board::snapshot::{Footprint, Loop, Snapshot};
use vz_core::board::{Layer, Point, Side};

/// The tint classes the blocks take in turn, by the order of their labels on the board
pub(crate) const TINTS: [&str; 5] = [
    "tint-blue",
    "tint-green",
    "tint-purple",
    "tint-amber",
    "tint-teal",
];

/// The smallest dot a connector's pad is drawn as, in millimetres, when its pad is smaller
const DOT_MIN: f64 = 0.3;

/// A piece of a loop
#[derive(Clone, Copy, Debug)]
pub(crate) enum Seg {
    /// A straight line to a point
    Line(P),
    /// An arc through `mid` to `to`
    Arc { mid: P, to: P },
}

/// A closed path of lines and arcs
#[derive(Clone, Debug)]
pub(crate) struct Path {
    pub(crate) start: P,
    pub(crate) segs: Vec<Seg>,
}

impl Path {
    /// The points that bound it, arcs sampled
    pub(crate) fn points(&self) -> Vec<P> {
        let mut out = vec![self.start];
        let mut at = self.start;
        for seg in &self.segs {
            match *seg {
                Seg::Line(to) => {
                    out.push(to);
                    at = to;
                }
                Seg::Arc { mid, to } => {
                    out.extend(arc_points(at, mid, to));
                    at = to;
                }
            }
        }
        out
    }

    /// The same path with each point moved by `f`
    pub(crate) fn map(&self, f: impl Fn(P) -> P) -> Self {
        Self {
            start: f(self.start),
            segs: self
                .segs
                .iter()
                .map(|s| match *s {
                    Seg::Line(to) => Seg::Line(f(to)),
                    Seg::Arc { mid, to } => Seg::Arc {
                        mid: f(mid),
                        to: f(to),
                    },
                })
                .collect(),
        }
    }
}

/// The words a figure puts beside an item
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Caption {
    pub(crate) text: String,
    pub(crate) note: Option<String>,
}

/// What an item is drawn as
#[derive(Clone, Debug)]
pub(crate) enum Kind {
    /// A region of the Blocks layer: tinted polygons
    Block {
        tint: &'static str,
        polygons: Vec<Vec<P>>,
    },
    /// A region of the Rooms layer: dashed outlines
    Room { polygons: Vec<Vec<P>> },
    /// A part: its body's box, how it is drawn, for its pads a dot each, its body's outline when it is no box
    /// (empty when it is) and the colour it is filled with
    Part {
        body: Bx,
        shape: Shape,
        dots: Vec<Dot>,
        outline: Vec<P>,
        colour: Option<Colour>,
    },
}

/// A pad drawn as a dot
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dot {
    pub(crate) at: P,
    pub(crate) radius: f64,
}

/// One selected item on one side
#[derive(Clone, Debug)]
pub(crate) struct Thing {
    pub(crate) look: Look,
    /// Its caption; none when it is dimmed
    pub(crate) caption: Option<Caption>,
    /// Whether the diagram names it or the view highlights it: a named region's caption goes outside the board
    /// when it does not fit inside, an unnamed one's is left out
    pub(crate) named: bool,
    pub(crate) kind: Kind,
}

impl Thing {
    /// The box it covers
    pub(crate) fn bounds(&self) -> Bx {
        match &self.kind {
            Kind::Block { polygons, .. } | Kind::Room { polygons } => {
                Bx::around(polygons.iter().flatten().copied())
                    .unwrap_or(Bx::new(0.0, 0.0, 0.0, 0.0))
            }
            Kind::Part { body, .. } => *body,
        }
    }

    /// The outline a leader ends on: its largest polygon, or its body
    pub(crate) fn outline(&self) -> Vec<P> {
        match &self.kind {
            Kind::Block { polygons, .. } | Kind::Room { polygons } => polygons
                .iter()
                .max_by(|a, b| area(a).total_cmp(&area(b)))
                .cloned()
                .unwrap_or_default(),
            Kind::Part {
                body,
                shape,
                outline,
                ..
            } => match shape {
                Shape::Box | Shape::Shell | Shape::Pads if outline.len() >= 3 => outline.clone(),
                Shape::Button => {
                    let (c, r) = (body.centre(), body.width().min(body.height()) / 2.0);
                    cubics(c, r, 0.0, std::f64::consts::TAU)
                        .into_iter()
                        .flat_map(|[a, _, end]| [a, end])
                        .collect()
                }
                Shape::Box | Shape::Shell | Shape::Pads | Shape::Led => body.corners().to_vec(),
            },
        }
    }

    /// Whether it is a region, whose caption may sit inside it
    pub(crate) fn is_region(&self) -> bool {
        matches!(self.kind, Kind::Block { .. } | Kind::Room { .. })
    }
}

/// One side of the board as a figure draws it, in millimetres
#[derive(Clone, Debug)]
pub(crate) struct SideScene {
    pub(crate) side: Side,
    pub(crate) outline: Path,
    pub(crate) cutouts: Vec<Path>,
    /// Holes: centre and radius
    pub(crate) holes: Vec<(P, f64)>,
    pub(crate) things: Vec<Thing>,
    /// The board's box
    pub(crate) board: Bx,
}

impl SideScene {
    /// The box of the board and everything drawn on it
    pub(crate) fn content(&self) -> Bx {
        self.things
            .iter()
            .map(Thing::bounds)
            .fold(self.board, Bx::union)
    }
}

fn pt(p: Point) -> P {
    P::new(p.x.0, p.y.0)
}

fn path(l: &Loop) -> Path {
    Path {
        start: pt(l.start),
        segs: l
            .edges
            .iter()
            .map(|e| match e.mid {
                Some(mid) => Seg::Arc {
                    mid: pt(mid),
                    to: pt(e.to),
                },
                None => Seg::Line(pt(e.to)),
            })
            .collect(),
    }
}

/// A footprint's local point on the board
fn place(f: &Footprint, local: P) -> P {
    let r = f.rotation.0.to_radians();
    let (sin, cos) = (libm::sin(r), libm::cos(r));
    P::new(
        f.at.x.0 + local.x * cos + local.y * sin,
        f.at.y.0 - local.x * sin + local.y * cos,
    )
}

/// The box a footprint's body covers on the board: its body, else its pads, else a small square at its origin
fn body(f: &Footprint) -> Bx {
    const BARE: f64 = 0.5;
    if let Some(b) = f.body {
        let corners = [
            P::new(b.min.x.0, b.min.y.0),
            P::new(b.max.x.0, b.min.y.0),
            P::new(b.max.x.0, b.max.y.0),
            P::new(b.min.x.0, b.max.y.0),
        ];
        if let Some(bx) = Bx::around(corners.map(|c| place(f, c))) {
            return bx;
        }
    }
    let pads = f.pads.iter().flat_map(|p| {
        let (w, h) = (p.size.width.0 / 2.0, p.size.height.0 / 2.0);
        Bx::new(p.at.x.0 - w, p.at.y.0 - h, p.at.x.0 + w, p.at.y.0 + h)
            .corners()
            .map(|c| place(f, c))
    });
    Bx::around(pads)
        .map(|b| b.grown(0.3))
        .unwrap_or_else(|| Bx::new(f.at.x.0, f.at.y.0, f.at.x.0, f.at.y.0).grown(BARE))
}

/// Whether a connector is a USB-C receptacle or plug, drawn as a rounded slot
/// The words of a footprint's name, its library's after the colon, upper case: `LED`, `0603`, ...
fn words(f: &Footprint) -> Vec<String> {
    let name = f
        .library
        .rsplit(':')
        .next()
        .expect("a split gives one piece at least");
    format!("{name} {}", f.value)
        .to_ascii_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// How a footprint is drawn when its diagram does not say: told from its kind, name and reference
fn shape_of(f: &Footprint) -> Shape {
    let words = words(f);
    let has = |w: &str| words.iter().any(|x| x == w);
    let starts = |w: &str| words.iter().any(|x| x.starts_with(w));
    let numbered = |prefix: &str| {
        f.reference
            .strip_prefix(prefix)
            .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
    };
    if f.connector {
        if starts("USB") || has("TYPE") && has("C") {
            Shape::Shell
        } else if f.pads.is_empty() {
            Shape::Box
        } else {
            Shape::Pads
        }
    } else if has("LED") || numbered("LD") || numbered("LED") {
        Shape::Led
    } else if [
        "PTS",
        "TACTILE",
        "PUSH",
        "PUSHBUTTON",
        "TL3342",
        "SKQG",
        "SPST",
    ]
    .iter()
    .any(|w| starts(w))
    {
        Shape::Button
    } else {
        Shape::Box
    }
}

/// A footprint as a part drawn as `shape`, filled in `colour`; a button's body is the square of its round mark
fn part(f: &Footprint, shape: Shape, colour: Option<Colour>) -> Kind {
    let body = body(f);
    let body = match shape {
        Shape::Button => {
            let c = body.centre();
            let r = (body.width().min(body.height()) / 2.0).max(DOT_MIN);
            Bx::new(c.x - r, c.y - r, c.x + r, c.y + r)
        }
        Shape::Box | Shape::Shell | Shape::Pads | Shape::Led => body,
    };
    let outline = match shape {
        Shape::Box | Shape::Shell | Shape::Pads if f.outline.len() >= 3 => {
            f.outline.iter().map(|p| place(f, pt(*p))).collect()
        }
        _ => Vec::new(),
    };
    let dots = match shape {
        Shape::Pads => f
            .pads
            .iter()
            .map(|p| Dot {
                at: place(f, pt(p.at)),
                radius: (p.size.width.0.min(p.size.height.0) / 2.0).max(DOT_MIN),
            })
            .collect(),
        Shape::Box | Shape::Shell | Shape::Led | Shape::Button => Vec::new(),
    };
    Kind::Part {
        body,
        shape,
        dots,
        outline,
        colour,
    }
}

/// The caption of an item: its element's label and note, else its reference or region label
fn caption(diagram: &Diagram, item: &Item) -> Caption {
    let element = diagram.element_of(item).map(|(_, e)| e);
    let fallback = match item {
        Item::Footprint(reference) => reference.clone(),
        Item::Region(_, label) => label.clone(),
    };
    Caption {
        text: element.and_then(|e| e.label.clone()).unwrap_or(fallback),
        note: element.and_then(|e| e.note.clone()),
    }
}

/// The scenes of a selection, one per side it draws, in its order
pub(crate) fn scenes(
    snapshot: &Snapshot,
    diagram: &Diagram,
    selection: &Selection,
) -> Vec<SideScene> {
    let outline = path(&snapshot.outline);
    let board = Bx::around(outline.points()).unwrap_or(Bx::new(0.0, 0.0, 0.0, 0.0));
    let blocks: Vec<&str> = snapshot.labels(Layer::Blocks).into_iter().collect();
    selection
        .sides
        .iter()
        .map(|&side| {
            // the bottom seen from below: mirrored about the board's middle; then turned as the diagram says
            let mirror = |p: P| {
                let p = match side {
                    Side::Front => p,
                    Side::Back => P::new(board.x0 + board.x1 - p.x, p.y),
                };
                turned(p, diagram.turn)
            };
            let mut things = Vec::new();
            for (item, &look) in &selection.items {
                let kind = match item {
                    Item::Footprint(reference) => match snapshot.footprint(reference) {
                        Some(f) if f.side == side => {
                            let element = diagram.element_of(item).map(|(_, e)| e);
                            let named = element.and_then(|e| e.shape);
                            part(
                                f,
                                named.unwrap_or_else(|| shape_of(f)),
                                element.and_then(|e| e.colour),
                            )
                        }
                        _ => continue,
                    },
                    Item::Region(layer, label) => {
                        let polygons: Vec<Vec<P>> = snapshot
                            .regions
                            .iter()
                            .filter(|r| r.side == side && r.layer == *layer && &r.label == label)
                            .map(|r| r.points.iter().map(|p| pt(*p)).collect())
                            .collect();
                        if polygons.is_empty() {
                            continue;
                        }
                        match layer {
                            Layer::Blocks => {
                                let at = blocks
                                    .iter()
                                    .position(|b| b == label)
                                    .expect("a region's label is among the labels of its layer");
                                Kind::Block {
                                    tint: TINTS[at % TINTS.len()],
                                    polygons,
                                }
                            }
                            Layer::Rooms => Kind::Room { polygons },
                        }
                    }
                };
                things.push(Thing {
                    look,
                    caption: (look != Look::Dim).then(|| caption(diagram, item)),
                    named: look == Look::Highlight || diagram.element_of(item).is_some(),
                    kind: mirror_kind(kind, &mirror),
                });
            }
            SideScene {
                side,
                outline: outline.map(mirror),
                cutouts: snapshot
                    .cutouts
                    .iter()
                    .map(|c| path(c).map(mirror))
                    .collect(),
                holes: snapshot
                    .holes
                    .iter()
                    .map(|h| (mirror(pt(h.at)), h.diameter.0 / 2.0))
                    .collect(),
                things,
                board: Bx::around(outline.points().into_iter().map(mirror)).unwrap_or(board),
            }
        })
        .collect()
}

/// `p` turned counter-clockwise as the reader sees it, y down
fn turned(p: P, turn: Turn) -> P {
    match turn {
        Turn::None => p,
        Turn::Quarter => P::new(p.y, -p.x),
        Turn::Half => P::new(-p.x, -p.y),
        Turn::ThreeQuarters => P::new(-p.y, p.x),
    }
}

fn mirror_kind(kind: Kind, f: &impl Fn(P) -> P) -> Kind {
    let bx = |b: Bx| Bx::around(b.corners().map(f)).unwrap_or(b);
    let polys = |ps: Vec<Vec<P>>| -> Vec<Vec<P>> {
        ps.into_iter()
            .map(|p| p.into_iter().map(f).collect())
            .collect()
    };
    match kind {
        Kind::Block { tint, polygons } => Kind::Block {
            tint,
            polygons: polys(polygons),
        },
        Kind::Room { polygons } => Kind::Room {
            polygons: polys(polygons),
        },
        Kind::Part {
            body,
            shape,
            dots,
            outline,
            colour,
        } => Kind::Part {
            body: bx(body),
            shape,
            outline: outline.into_iter().map(f).collect(),
            colour,
            dots: dots
                .into_iter()
                .map(|d| Dot {
                    at: f(d.at),
                    radius: d.radius,
                })
                .collect(),
        },
    }
}

/// The references of the footprints a selection draws on no side it shows
pub(crate) fn off_side(snapshot: &Snapshot, selection: &Selection) -> BTreeSet<String> {
    selection
        .items
        .keys()
        .filter_map(|item| match item {
            Item::Footprint(r) => snapshot
                .footprint(r)
                .filter(|f| !selection.sides.contains(&f.side))
                .map(|f| f.reference.clone()),
            Item::Region(..) => None,
        })
        .collect()
}
