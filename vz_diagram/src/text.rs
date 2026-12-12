//! Captions set as text: measured with the book font's tables, the label on one line and its note under it

use crate::geom::{Bx, P};
use crate::scene::Caption;
use vz_core::svg_geometry::{ASCENT, Anchor, DESCENT, TEXT_PX, TEXT_SMALL_PX, TextMetrics};

/// Baseline to baseline from a caption's label to its note, label at [`TEXT_PX`]
const PITCH: f64 = 16.0;
/// Baseline to baseline from a caption's label to its note, label at [`TEXT_SMALL_PX`]
const PITCH_SMALL: f64 = 15.0;

/// How a caption is set
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    /// Beside the board: the label at full size
    Outer,
    /// Inside a region: the label small
    Inner,
    /// A side's title: one small soft line
    Title,
}

/// One line of text as drawn
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) text: String,
    /// The point `x` and baseline `y` of the `<text>`
    pub(crate) at: P,
    pub(crate) anchor: Anchor,
    /// The classes of the `<text>`
    pub(crate) classes: String,
    /// The box the glyphs fill
    pub(crate) bx: Bx,
}

/// A caption's lines and the box around them
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Block {
    pub(crate) lines: Vec<Line>,
    pub(crate) bx: Bx,
}

impl Block {
    pub(crate) fn shifted(&self, d: P) -> Self {
        let mv = |b: Bx| Bx::new(b.x0 + d.x, b.y0 + d.y, b.x1 + d.x, b.y1 + d.y);
        Self {
            lines: self
                .lines
                .iter()
                .map(|l| Line {
                    at: P::new(l.at.x + d.x, l.at.y + d.y),
                    bx: mv(l.bx),
                    ..l.clone()
                })
                .collect(),
            bx: mv(self.bx),
        }
    }
}

/// A caption measured: the size of its block and of each line
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Measured {
    pub(crate) caption: Caption,
    pub(crate) setting: Setting,
    /// Wider of the two lines
    pub(crate) width: f64,
    pub(crate) height: f64,
    widths: (f64, f64),
}

impl Setting {
    /// The label's size and weight
    fn label(self) -> (f64, bool) {
        match self {
            Self::Outer => (TEXT_PX, true),
            Self::Inner => (TEXT_SMALL_PX, true),
            Self::Title => (TEXT_SMALL_PX, false),
        }
    }

    fn pitch(self) -> f64 {
        match self {
            Self::Outer => PITCH,
            Self::Inner | Self::Title => PITCH_SMALL,
        }
    }
}

/// Measures a caption as `setting` sets it
pub(crate) fn measure(caption: &Caption, setting: Setting, metrics: &dyn TextMetrics) -> Measured {
    let (size, bold) = setting.label();
    let w1 = metrics.advance(&caption.text, size, bold, false);
    let w2 = caption
        .note
        .as_deref()
        .map_or(0.0, |n| metrics.advance(n, TEXT_SMALL_PX, false, false));
    let height = match caption.note {
        Some(_) => ASCENT * size + setting.pitch() + DESCENT * TEXT_SMALL_PX,
        None => (ASCENT + DESCENT) * size,
    };
    Measured {
        caption: caption.clone(),
        setting,
        width: w1.max(w2),
        height,
        widths: (w1, w2),
    }
}

impl Measured {
    /// The caption without its note
    pub(crate) fn bare(&self, metrics: &dyn TextMetrics) -> Option<Self> {
        self.caption.note.as_ref()?;
        let caption = Caption {
            text: self.caption.text.clone(),
            note: None,
        };
        Some(measure(&caption, self.setting, metrics))
    }

    /// The caption set in box `bx` of its size, its lines lined up by `anchor`; with `accent` the label in the
    /// accent colour
    pub(crate) fn set(&self, bx: Bx, anchor: Anchor, accent: bool) -> Block {
        let (size, _) = self.setting.label();
        let x = |w: f64| match anchor {
            Anchor::Start => (bx.x0, bx.x0, bx.x0 + w),
            Anchor::Middle => {
                let c = f64::midpoint(bx.x0, bx.x1);
                (c, c - w / 2.0, c + w / 2.0)
            }
            Anchor::End => (bx.x1, bx.x1 - w, bx.x1),
        };
        let mut classes = match self.setting {
            Setting::Outer => "strong".to_owned(),
            Setting::Inner => "small strong".to_owned(),
            Setting::Title => "small soft".to_owned(),
        };
        if accent {
            classes += " accent";
        }
        let base = bx.y0 + ASCENT * size;
        let (ax, l0, l1) = x(self.widths.0);
        let mut lines = vec![Line {
            text: self.caption.text.clone(),
            at: P::new(ax, base),
            anchor,
            classes,
            bx: Bx::new(l0, base - ASCENT * size, l1, base + DESCENT * size),
        }];
        if let Some(note) = &self.caption.note {
            let base = base + self.setting.pitch();
            let (ax, l0, l1) = x(self.widths.1);
            lines.push(Line {
                text: note.clone(),
                at: P::new(ax, base),
                anchor,
                classes: "small soft".to_owned(),
                bx: Bx::new(
                    l0,
                    base - ASCENT * TEXT_SMALL_PX,
                    l1,
                    base + DESCENT * TEXT_SMALL_PX,
                ),
            });
        }
        let around = lines.iter().map(|l| l.bx).reduce(Bx::union).unwrap_or(bx);
        Block { lines, bx: around }
    }
}
