//! The figure's own check of its layout: text clear of text, of parts and of the board's edge, leaders that
//! neither cross, run near each other, run over a part they do not name nor through text, nor run long,
//! everything on the canvas

use crate::clear::{Keep, LEADER_GAP, LEADER_MAX, leader_length};
use crate::geom::{Bx, P, edges, segment_enters, segments_distance};
use crate::layout::Layout;
use crate::scene::Kind;
use draw_check::{Pt, Rect, Segment, Shape, overlap_area, separation_under, sweep};

/// Hundredths of a pixel per pixel: `draw_check` measures on integers
const UNIT: f64 = 100.0;

/// A layout rule a figure breaks
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The rule: `text-overlap`, `text-on-part`, `text-on-edge`, `leader-cross`, `leader-near`,
    /// `leader-on-part`, `leader-through-text`, `leader-long` or `off-canvas`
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
    /// Its panel, the thing it names there, and its points
    panel: usize,
    thing: usize,
    points: Vec<P>,
}

/// A drawn part: its panel, its thing there, its reference or caption, and its shape
struct Part {
    panel: usize,
    thing: usize,
    name: String,
    shape: Keep,
}

/// What a layout draws, as the check sees it
#[derive(Default)]
struct Drawn {
    words: Vec<Words>,
    leaders: Vec<Leader>,
    parts: Vec<Bx>,
    shapes: Vec<Part>,
    /// The edges of the board's outlines and cutouts
    edges: Vec<(P, P)>,
}

impl Drawn {
    fn of(layout: &Layout) -> Self {
        let mut out = Self::default();
        let mut block = 0;
        for (index, panel) in layout.panels.iter().enumerate() {
            let blocks = panel
                .inner
                .iter()
                .map(|(_, b)| (b, None))
                .chain(
                    panel
                        .outer
                        .iter()
                        .map(|c| (&c.block, Some((&c.leader, c.thing)))),
                )
                .chain(panel.title.iter().map(|t| (t, None)));
            for (b, leader) in blocks {
                out.words.extend(b.lines.iter().map(|line| Words {
                    text: line.text.clone(),
                    block,
                    bx: line.bx,
                }));
                if let Some((points, thing)) = leader {
                    out.leaders.push(Leader {
                        name: b.lines.first().map_or_else(String::new, |l| l.text.clone()),
                        block,
                        segments: points
                            .windows(2)
                            .map(|s| Segment::new(pt(s[0]), pt(s[1])))
                            .collect(),
                        panel: index,
                        thing,
                        points: points.clone(),
                    });
                }
                block += 1;
            }
            out.parts
                .extend(panel.scene.things.iter().filter_map(|t| match &t.kind {
                    Kind::Part { body, .. } => Some(panel.map.bx(*body)),
                    Kind::Block { .. } | Kind::Room { .. } => None,
                }));
            out.shapes.extend(
                panel
                    .scene
                    .things
                    .iter()
                    .enumerate()
                    .filter_map(|(thing, t)| {
                        Some(Part {
                            panel: index,
                            thing,
                            name: t
                                .caption
                                .as_ref()
                                .map_or_else(|| "a part".to_owned(), |c| c.text.clone()),
                            shape: Keep::part(t, &panel.map)?,
                        })
                    }),
            );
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
    faults.extend(leaders_near(&drawn.leaders));
    faults.extend(leaders_on_parts(&drawn.leaders, &drawn.shapes));
    faults.extend(leaders_through_text(&drawn.leaders, &drawn.words, &boxes));
    faults.extend(long_leaders(&drawn.leaders));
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

/// Two leaders of a panel nearer than [`LEADER_GAP`] that do not cross: they read as one, or as a cross
fn leaders_near(leaders: &[Leader]) -> Vec<Fault> {
    let mut out = Vec::new();
    for (i, a) in leaders.iter().enumerate() {
        for b in leaders[i + 1..].iter().filter(|b| b.panel == a.panel) {
            let d = a
                .points
                .windows(2)
                .flat_map(|s| {
                    b.points
                        .windows(2)
                        .map(move |t| segments_distance(s[0], s[1], t[0], t[1]))
                })
                .fold(f64::INFINITY, f64::min);
            if d > 0.0 && d < LEADER_GAP {
                out.push(Fault {
                    rule: "leader-near",
                    what: format!("'{}' and '{}', {d:.1} px apart", a.name, b.name),
                });
            }
        }
    }
    out
}

/// A leader that runs over a part it does not name or nearer to it than [`crate::clear::PART_CLEAR`]; not one its
/// end lies in, as a leader to a region there must
fn leaders_on_parts(leaders: &[Leader], parts: &[Part]) -> Vec<Fault> {
    let mut out = Vec::new();
    for l in leaders {
        let Some(&end) = l.points.last() else {
            continue;
        };
        for p in parts
            .iter()
            .filter(|p| p.panel == l.panel && p.thing != l.thing)
        {
            let near = |a: P, b: P| p.shape.over(a, b) || p.shape.near(a, b);
            if !p.shape.holds(end) && l.points.windows(2).any(|s| near(s[0], s[1])) {
                out.push(Fault {
                    rule: "leader-on-part",
                    what: format!("the leader of '{}' over or near '{}'", l.name, p.name),
                });
            }
        }
    }
    out
}

/// A leader longer than [`LEADER_MAX`]
fn long_leaders(leaders: &[Leader]) -> Vec<Fault> {
    leaders
        .iter()
        .filter(|l| leader_length(&l.points) > LEADER_MAX)
        .map(|l| Fault {
            rule: "leader-long",
            what: format!("the leader of '{}' runs over {LEADER_MAX} px", l.name),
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
            panel: 0,
            thing: block,
            points: points.to_vec(),
        }
    }

    #[test]
    fn the_red_led_leader_threading_past_the_green_one_is_found() {
        // B153's tour before the fix: no crossing, but 7.4 px from the green leader and 4.2 px from its dot
        let leaders = [
            leader(
                "Green LED",
                0,
                &[
                    P::new(215.5, 23.5),
                    P::new(215.5, 39.5),
                    P::new(223.5, 79.5),
                ],
            ),
            leader("Red LED", 1, &[P::new(237.5, 39.5), P::new(224.5, 120.5)]),
        ];
        assert_eq!(leader_crossings(&leaders), Vec::new(), "they do not cross");
        assert_eq!(leaders_near(&leaders).len(), 1);
        let green = Part {
            panel: 0,
            thing: 0,
            name: "Green LED".to_owned(),
            shape: Keep::Round(P::new(224.0, 82.0), 2.5),
        };
        assert_eq!(leaders_on_parts(&leaders[1..], &[green]).len(), 1);
    }

    #[test]
    fn a_leader_running_far_across_the_board_is_found() {
        // B153's tour before the fix: the red LED's leader ran 336 px across the board to a caption on the right
        let leaders = [
            leader("Red LED", 0, &[P::new(572.5, 163.5), P::new(236.5, 163.5)]),
            leader(
                "Bent",
                1,
                &[P::new(10.5, 10.5), P::new(10.5, 40.5), P::new(50.5, 70.5)],
            ),
            leader("Short", 2, &[P::new(166.5, 84.5), P::new(214.5, 117.5)]),
        ];
        let long = long_leaders(&leaders);
        assert_eq!(long.len(), 2, "{long:?}");
        assert_eq!(long[0].what, "the leader of 'Red LED' runs over 64 px");
        assert_eq!(long[1].what, "the leader of 'Bent' runs over 64 px");
    }

    #[test]
    fn leaders_near_each_other_or_over_a_part_are_found() {
        let leaders = [
            leader("Green", 0, &[P::new(0.0, 0.0), P::new(0.0, 40.0)]),
            leader("Red", 1, &[P::new(3.0, 0.0), P::new(3.0, 60.0)]),
            leader("Far", 2, &[P::new(20.0, 0.0), P::new(20.0, 60.0)]),
        ];
        let near = leaders_near(&leaders);
        assert_eq!(near.len(), 1, "{near:?}");
        assert!(near[0].what.starts_with("'Green' and 'Red'"));
        let dot = |thing, y| Part {
            panel: 0,
            thing,
            name: format!("dot {thing}"),
            shape: Keep::Round(P::new(0.0, y), 2.0),
        };
        // the green dot lies on the red leader's way; the red dot is where the red leader ends
        let parts = [dot(0, 30.0), dot(1, 62.0)];
        let red = [leader("Red", 1, &[P::new(0.0, 0.0), P::new(0.0, 60.0)])];
        let on = leaders_on_parts(&red, &parts);
        assert_eq!(
            on,
            vec![Fault {
                rule: "leader-on-part",
                what: "the leader of 'Red' over or near 'dot 0'".to_owned()
            }]
        );
        assert!(
            leaders_on_parts(&leaders[..1], &parts[..1]).is_empty(),
            "a leader may end on its own part"
        );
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
