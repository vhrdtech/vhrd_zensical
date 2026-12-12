//! The figure's own check of its layout: text clear of text, of parts and of the board's edge, leaders that
//! neither cross nor run through text, everything on the canvas

use crate::geom::{Bx, P, edges, segment_enters};
use crate::layout::Layout;
use crate::scene::Kind;
use draw_check::{Pt, Rect, Segment, Shape, overlap_area, separation_under, sweep};

/// Hundredths of a pixel per pixel: `draw_check` measures on integers
const UNIT: f64 = 100.0;

/// A layout rule a figure breaks
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The rule: `text-overlap`, `text-on-part`, `text-on-edge`, `leader-cross`, `leader-through-text` or
    /// `off-canvas`
    pub rule: &'static str,
    /// What breaks it, by the text involved
    pub what: String,
}

fn pt(p: P) -> Pt {
    Pt::new((p.x * UNIT).round() as i64, (p.y * UNIT).round() as i64)
}

fn rect(b: Bx) -> Rect {
    Rect::of(pt(P::new(b.x0, b.y0)), pt(P::new(b.x1, b.y1)))
}

/// One line of text on the figure
struct Words {
    text: String,
    /// The caption it belongs to, across panels
    block: usize,
    bx: Bx,
}

/// One leader: its caption's first line and its segments
struct Leader {
    name: String,
    block: usize,
    segments: Vec<Segment>,
}

/// What a layout draws, as the check sees it
#[derive(Default)]
struct Drawn {
    words: Vec<Words>,
    leaders: Vec<Leader>,
    parts: Vec<Bx>,
    /// The edges of the board's outlines and cutouts
    edges: Vec<(P, P)>,
}

impl Drawn {
    fn of(layout: &Layout) -> Self {
        let mut out = Self::default();
        let mut block = 0;
        for panel in &layout.panels {
            let blocks = panel
                .inner
                .iter()
                .map(|(_, b)| (b, None))
                .chain(panel.outer.iter().map(|c| (&c.block, Some(&c.leader))))
                .chain(panel.title.iter().map(|t| (t, None)));
            for (b, leader) in blocks {
                out.words.extend(b.lines.iter().map(|line| Words {
                    text: line.text.clone(),
                    block,
                    bx: line.bx,
                }));
                if let Some(points) = leader {
                    out.leaders.push(Leader {
                        name: b.lines.first().map_or_else(String::new, |l| l.text.clone()),
                        block,
                        segments: points
                            .windows(2)
                            .map(|s| Segment::new(pt(s[0]), pt(s[1])))
                            .collect(),
                    });
                }
                block += 1;
            }
            out.parts
                .extend(panel.scene.things.iter().filter_map(|t| match &t.kind {
                    Kind::Part { body } | Kind::Connector { body, .. } => Some(panel.map.bx(*body)),
                    Kind::Block { .. } | Kind::Room { .. } => None,
                }));
            for path in std::iter::once(&panel.scene.outline).chain(&panel.scene.cutouts) {
                let points: Vec<P> = path.points().into_iter().map(|q| panel.map.p(q)).collect();
                out.edges.extend(edges(&points));
            }
        }
        out
    }
}

/// Every fault of a layout
pub(crate) fn check(layout: &Layout) -> Vec<Fault> {
    let drawn = Drawn::of(layout);
    let boxes: Vec<Vec<Shape>> = drawn
        .words
        .iter()
        .map(|w| vec![Shape::Box(rect(w.bx))])
        .collect();
    let mut faults = text_overlaps(&drawn.words, &boxes);
    faults.extend(
        drawn
            .words
            .iter()
            .filter(|w| drawn.parts.iter().any(|p| p.overlaps(w.bx)))
            .map(|w| Fault {
                rule: "text-on-part",
                what: format!("'{}'", w.text),
            }),
    );
    faults.extend(text_on_edges(&drawn.words, &drawn.edges));
    faults.extend(leader_crossings(&drawn.leaders));
    faults.extend(leaders_through_text(&drawn.leaders, &drawn.words, &boxes));
    let canvas = Bx::new(0.0, 0.0, layout.width, layout.height);
    faults.extend(
        drawn
            .words
            .iter()
            .filter(|w| !canvas.holds(w.bx))
            .map(|w| Fault {
                rule: "off-canvas",
                what: format!("'{}'", w.text),
            }),
    );
    faults
}

/// Lines of text an edge of the board runs through
fn text_on_edges(words: &[Words], edges: &[(P, P)]) -> Vec<Fault> {
    words
        .iter()
        .filter(|w| edges.iter().any(|&(a, b)| segment_enters(a, b, w.bx)))
        .map(|w| Fault {
            rule: "text-on-edge",
            what: format!("'{}'", w.text),
        })
        .collect()
}

/// Lines of two captions whose glyph boxes overlap
fn text_overlaps(words: &[Words], boxes: &[Vec<Shape>]) -> Vec<Fault> {
    sweep(
        words.len(),
        |i| words[i].block,
        |a, b| words[a].block == words[b].block,
        |a, b| overlap_area(&boxes[a], &boxes[b]).filter(|area| *area > 0),
    )
    .into_iter()
    .map(|hit| Fault {
        rule: "text-overlap",
        what: format!("'{}' and '{}'", words[hit.a].text, words[hit.b].text),
    })
    .collect()
}

/// Two leaders that cross
fn leader_crossings(leaders: &[Leader]) -> Vec<Fault> {
    let cross = |a: &Leader, b: &Leader| {
        a.segments
            .iter()
            .any(|s| b.segments.iter().any(|t| s.crosses(*t)))
    };
    sweep(
        leaders.len(),
        |i| i,
        |_, _| false,
        |a, b| cross(&leaders[a], &leaders[b]).then_some(1),
    )
    .into_iter()
    .map(|hit| Fault {
        rule: "leader-cross",
        what: format!("'{}' and '{}'", leaders[hit.a].name, leaders[hit.b].name),
    })
    .collect()
}

/// A leader that runs through another caption's text
fn leaders_through_text(leaders: &[Leader], words: &[Words], boxes: &[Vec<Shape>]) -> Vec<Fault> {
    let mut out = Vec::new();
    for l in leaders {
        let line: Vec<Shape> = l
            .segments
            .iter()
            .map(|s| Shape::Line { a: s.a, b: s.b })
            .collect();
        for (w, b) in words.iter().zip(boxes) {
            if w.block != l.block && separation_under(&line, b, 0).is_some() {
                out.push(Fault {
                    rule: "leader-through-text",
                    what: format!("the leader of '{}' through '{}'", l.name, w.text),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str, block: usize, bx: Bx) -> Words {
        Words {
            text: text.to_owned(),
            block,
            bx,
        }
    }

    fn leader(name: &str, block: usize, points: &[P]) -> Leader {
        Leader {
            name: name.to_owned(),
            block,
            segments: points
                .windows(2)
                .map(|s| Segment::new(pt(s[0]), pt(s[1])))
                .collect(),
        }
    }

    fn shapes(words: &[Words]) -> Vec<Vec<Shape>> {
        words.iter().map(|w| vec![Shape::Box(rect(w.bx))]).collect()
    }

    #[test]
    fn overlapping_captions_are_found_lines_of_one_caption_are_not() {
        let w = [
            words("A", 0, Bx::new(0.0, 0.0, 20.0, 10.0)),
            words("a note", 0, Bx::new(0.0, 8.0, 30.0, 16.0)),
            words("B", 1, Bx::new(15.0, 5.0, 40.0, 15.0)),
            words("C", 2, Bx::new(50.0, 0.0, 60.0, 10.0)),
        ];
        let faults = text_overlaps(&w, &shapes(&w));
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert_eq!(faults[0].rule, "text-overlap");
        assert!(faults[0].what.contains("'B'"));
    }

    #[test]
    fn crossing_leaders_and_leaders_through_text_are_found() {
        let l = [
            leader("A", 0, &[P::new(0.0, 0.0), P::new(10.0, 10.0)]),
            leader("B", 1, &[P::new(10.0, 0.0), P::new(0.0, 10.0)]),
            leader("C", 2, &[P::new(20.0, 0.0), P::new(20.0, 10.0)]),
        ];
        let crossings = leader_crossings(&l);
        assert_eq!(crossings.len(), 1, "{crossings:?}");
        assert_eq!(crossings[0].what, "'A' and 'B'");
        let w = [
            words("D", 3, Bx::new(18.0, 4.0, 30.0, 6.0)),
            words("C", 2, Bx::new(18.0, -8.0, 30.0, -1.0)),
        ];
        let through = leaders_through_text(&l, &w, &shapes(&w));
        assert_eq!(through.len(), 1, "{through:?}");
        assert_eq!(through[0].what, "the leader of 'C' through 'D'");
    }

    #[test]
    fn text_the_board_edge_runs_through_is_found() {
        let w = [
            words("across", 0, Bx::new(0.0, 0.0, 20.0, 10.0)),
            words("beside", 1, Bx::new(30.0, 0.0, 50.0, 10.0)),
        ];
        let edge = [
            (P::new(10.0, -5.0), P::new(10.0, 15.0)),
            (P::new(25.0, -5.0), P::new(25.0, 15.0)),
        ];
        let faults = text_on_edges(&w, &edge);
        assert_eq!(
            faults,
            [Fault {
                rule: "text-on-edge",
                what: "'across'".to_owned()
            }]
        );
    }
}
