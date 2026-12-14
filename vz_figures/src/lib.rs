//! Layout rules of a book's figures, beside the scheme rules of [`vz_core::figures`].
//!
//! [`check`] runs eleven rules on the geometry of one figure ([`vz_core::svg_geometry`]), in px of its `viewBox`:
//!
//! | Rule | Feature | Fails |
//! |---|---|---|
//! | `text-overlap` | FRAME-7 | two texts over each other, or side by side closer than [`rules::TEXT_GAP_MIN`] |
//! | `text-crossing` | FRAME-8 | a drawn line or a shape's edge runs through a text |
//! | `off-canvas` | FRAME-9 | an item reaches outside the `viewBox` |
//! | `near-miss` | FRAME-10 | anchors, baselines, edges or centres of two items in one row or column [`rules::NEAR_MISS_MIN`] to [`rules::NEAR_MISS_MAX`] apart |
//! | `crowded` | FRAME-11 | a text inside a box closer than [`rules::CROWDED_GAP_MIN`] to its side or [`rules::CROWDED_STACK_MIN`] to its top or bottom |
//! | `text-near-shape` | FRAME-13 | a text outside a shape closer to its outline than [`rules::SHAPE_GAP_MIN`] side by side or [`rules::CROWDED_STACK_MIN`] above or below |
//! | `off-centre` | FRAME-14 | a text [`rules::CENTRE_OFF_MIN`] or more off the centre of the box it sits alone in (up to [`rules::NEAR_MISS_MAX`]), or of the gap between two shapes it fills at least half of |
//! | `caption-row` | FRAME-15 | captions of parts in one row whose baselines differ by [`rules::NEAR_MISS_MIN`] to under [`rules::CAPTION_GAP_MAX`]; their near miss is this rule's alone |
//! | `leader-long` | FRAME-12 | a caption's leader longer than [`rules::LEADER_MAX`] |
//! | `leader-near` | FRAME-12 | two leaders nearer than [`rules::LEADER_GAP_MIN`] that do not cross |
//! | `leader-on-part` | FRAME-12 | a leader over a part it does not end on, or nearer to it than [`rules::PART_CLEAR_MIN`] |
//!
//! A text's box is its words measured in the book's font, from the ascent to the descent of its size; a shape's
//! box is the box of its outline, a curve's control points and a stroke's width not added. A line that strokes
//! nothing (a `faint` path) crosses no text, and neither does the edge of a fill inside a stroked frame around the
//! text too, a plot's segment. A leader is a straight line, or one with one bend, from beside a caption outside
//! any box to a shape; a line between nodes, a curve or an axis under its label is none. The geometry comes from
//! `vz_core`, the pair sweeps from `draw_check`.
//!
//! Two items of one figure with the same name, such as two `'run'` labels, are told apart by their count in
//! document order: `'run' (2)`. A text two lines run through gives a finding for each line.
//!
//! [`check_book`] runs the rules on the figures a book's pages inline. A finding names the figure, the line of its
//! first item and the items: `docs/figures/x.svg:14: text-overlap 'USB-C plug' / 'to the device': ...`. A
//! figure a page block draws, a board diagram's view, has no file: its finding names the page, the block's line and
//! what it draws, `guide/power.md:12: board b153, view power: near-miss ...`, the drawing's own faults with it. Its
//! fingerprint, the same without the line and the measure, keys a waiver in `[figure_layout_waivers]` of
//! `book_checks.toml`; a waiver that matches no finding fails, so the list only shrinks.

pub mod rules;

pub use rules::{Finding, Rule, TooManyItems, check};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use vz_core::frame::{FILE, Inlined};
use vz_core::svg_geometry::{self, TextMetrics};

/// A finding in one of a book's figures
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigureFinding {
    /// The figure, from the project root; of a block's drawing its page, under the docs folder
    pub figure: String,
    /// The line of its first item; of a block's drawing the block's line on the page
    pub line: usize,
    /// What the page block draws; `None`: the figure is a file
    pub drawn: Option<String>,
    /// The rule and the items' names
    pub key: String,
    /// What was measured; empty when the rule gives no measure
    pub detail: String,
}

impl FigureFinding {
    /// A finding in `figure` at `line` of its file, or at the block that draws it
    fn new(figure: &Inlined, line: usize, key: String, detail: String) -> Self {
        Self {
            figure: figure.figure.clone(),
            line: figure.drawn.as_ref().map_or(line, |d| d.line),
            drawn: figure.drawn.as_ref().map(|d| d.name.clone()),
            key,
            detail,
        }
    }

    /// What a waiver keys on: the figure, what a block draws, the rule and the items' names
    pub fn fingerprint(&self) -> String {
        match &self.drawn {
            Some(drawn) => format!("{}: {drawn}: {}", self.figure, self.key),
            None => format!("{}: {}", self.figure, self.key),
        }
    }
}

impl fmt::Display for FigureFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: ", self.figure, self.line)?;
        if let Some(drawn) = &self.drawn {
            write!(f, "{drawn}: ")?;
        }
        f.write_str(&self.key)?;
        if self.detail.is_empty() {
            Ok(())
        } else {
            write!(f, ": {}", self.detail)
        }
    }
}

/// One thing wrong with the layout of a book's figures
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// A rule's finding no waiver keeps
    Finding(FigureFinding),
    /// A figure the geometry reader refuses
    Unreadable {
        /// The figure
        figure: String,
        /// Why
        why: String,
    },
    /// A figure with more items than the rules compare
    TooManyItems {
        /// The figure
        figure: String,
        /// How many
        error: TooManyItems,
    },
    /// A waiver whose fingerprint no finding has
    WaiverUnused {
        /// The fingerprint
        fingerprint: String,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Finding(found) => write!(f, "{found}"),
            Self::Unreadable { figure, why } => write!(f, "{figure}: layout unreadable: {why}"),
            Self::TooManyItems { figure, error } => write!(f, "{figure}: {error}"),
            Self::WaiverUnused { fingerprint } => write!(
                f,
                "{FILE}: [figure_layout_waivers] names `{fingerprint}`, which no figure has; drop its line"
            ),
        }
    }
}

/// What [`check_book`] found
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// Every problem: the findings by figure, then the unused waivers
    pub problems: Vec<Problem>,
    /// The figures checked
    pub figures: usize,
    /// The elements the geometry reader could not measure, which no rule saw
    pub unmeasured: usize,
    /// The findings a waiver keeps
    pub waived: usize,
}

/// The layout rules on every inlined figure, measured in `metrics`, against `waivers` (fingerprint to reason)
pub fn check_book(
    inlined: &[Inlined],
    metrics: &dyn TextMetrics,
    waivers: &BTreeMap<String, String>,
) -> Report {
    let mut report = Report {
        figures: inlined.len(),
        ..Report::default()
    };
    let mut used = BTreeSet::new();
    for figure in inlined {
        let name = || match &figure.drawn {
            Some(drawn) => format!("{}:{}: {}", figure.figure, drawn.line, drawn.name),
            None => figure.figure.clone(),
        };
        let geometry = match svg_geometry::read(&figure.text, metrics) {
            Ok(geometry) => geometry,
            Err(e) => {
                report.problems.push(Problem::Unreadable {
                    figure: name(),
                    why: e.to_string(),
                });
                continue;
            }
        };
        report.unmeasured += geometry.unmeasured.len();
        let findings = match check(&geometry) {
            Ok(findings) => findings,
            Err(error) => {
                report.problems.push(Problem::TooManyItems {
                    figure: name(),
                    error,
                });
                continue;
            }
        };
        let own = figure.drawn.iter().flat_map(|d| &d.faults);
        let found = findings
            .into_iter()
            .map(|f| FigureFinding::new(figure, f.line(&geometry), f.key(), f.detail))
            .chain(own.map(|fault| FigureFinding::new(figure, 0, fault.clone(), String::new())));
        for found in found {
            let fingerprint = found.fingerprint();
            if waivers.contains_key(&fingerprint) {
                report.waived += 1;
                used.insert(fingerprint);
            } else {
                report.problems.push(Problem::Finding(found));
            }
        }
    }
    for fingerprint in waivers.keys() {
        if !used.contains(fingerprint) {
            report.problems.push(Problem::WaiverUnused {
                fingerprint: fingerprint.clone(),
            });
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use vz_core::frame::Drawn;

    /// Every character as wide as half its size
    struct Half;

    impl TextMetrics for Half {
        fn advance(&self, text: &str, font_px: f64, _: bool, _: bool) -> f64 {
            text.chars().count() as f64 * font_px / 2.0
        }
    }

    fn figure(path: &str, text: &str) -> Inlined {
        Inlined {
            figure: path.to_owned(),
            page: "a.md".to_owned(),
            text: text.to_owned(),
            drawn: None,
        }
    }

    const OVERLAP: &str = "<svg viewBox=\"0 0 200 100\">\n<text x=\"10\" y=\"20\">hello</text>\n<text x=\"20\" y=\"20\">world</text>\n</svg>";

    #[test]
    fn a_finding_names_figure_line_rule_and_texts() {
        let report = check_book(&[figure("f/a.svg", OVERLAP)], &Half, &BTreeMap::new());
        let got: Vec<String> = report.problems.iter().map(ToString::to_string).collect();
        assert_eq!(
            got,
            ["f/a.svg:2: text-overlap 'hello' / 'world': over each other by 22.5 px by 13 px"]
        );
        assert_eq!(report.figures, 1);
    }

    #[test]
    fn a_waiver_keeps_its_finding_and_an_unused_one_fails() {
        let waivers: BTreeMap<String, String> = [
            (
                "f/a.svg: text-overlap 'hello' / 'world'",
                "set so on purpose",
            ),
            ("f/a.svg: crowded 'gone' / 'rect at 0,0'", "fixed since"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let report = check_book(&[figure("f/a.svg", OVERLAP)], &Half, &waivers);
        let got: Vec<String> = report.problems.iter().map(ToString::to_string).collect();
        assert_eq!(
            got,
            [
                "book_checks.toml: [figure_layout_waivers] names `f/a.svg: crowded 'gone' / 'rect at 0,0'`, which no figure has; drop its line"
            ]
        );
        assert_eq!(report.waived, 1);
    }

    #[test]
    fn a_blocks_drawing_is_named_by_its_page_line_and_view() {
        let drawn = |line| Inlined {
            drawn: Some(Drawn {
                line,
                name: "board demo, view power".to_owned(),
                faults: vec!["text-on-part 'hello'".to_owned()],
            }),
            ..figure("a.md", OVERLAP)
        };
        let report = check_book(&[drawn(7)], &Half, &BTreeMap::new());
        let got: Vec<String> = report.problems.iter().map(ToString::to_string).collect();
        assert_eq!(
            got,
            [
                "a.md:7: board demo, view power: text-overlap 'hello' / 'world': over each other by 22.5 px by 13 px",
                "a.md:7: board demo, view power: text-on-part 'hello'",
            ]
        );
        let waivers: BTreeMap<String, String> = [
            "a.md: board demo, view power: text-overlap 'hello' / 'world'",
            "a.md: board demo, view power: text-on-part 'hello'",
        ]
        .into_iter()
        .map(|k| (k.to_owned(), "why".to_owned()))
        .collect();
        let report = check_book(&[drawn(9)], &Half, &waivers);
        assert_eq!((report.problems, report.waived), (Vec::new(), 2));
    }

    #[test]
    fn an_unreadable_figure_and_unmeasured_elements_are_reported() {
        let report = check_book(
            &[
                figure("f/bad.svg", "<svg><rect"),
                figure(
                    "f/arc.svg",
                    "<svg><path d=\"M0 0 A 5 5 0 0 1 10 10\"/></svg>",
                ),
            ],
            &Half,
            &BTreeMap::new(),
        );
        let got: Vec<String> = report.problems.iter().map(ToString::to_string).collect();
        assert_eq!(
            got,
            ["f/bad.svg: layout unreadable: line 1: a tag is not closed"]
        );
        assert_eq!(report.unmeasured, 1);
    }
}
