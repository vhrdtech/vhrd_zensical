//! The regions: polygons of the layers named `Rooms.F`, `Rooms.B`, `Blocks.F` and `Blocks.B`, each labelled by
//! the one text of its layer inside it.

use crate::{Note, placed, point, region_layer};
use erc_model::layout::{Geom, Layout, Pt};
use std::collections::BTreeMap;
use vz_core::board::snapshot::Region;
use vz_core::board::{Layer, Side};

/// A polygon of a region layer, and the labels found inside it
struct Polygon<'a> {
    layer: Layer,
    side: Side,
    points: Vec<Pt>,
    labels: Vec<&'a str>,
}

/// The labelled regions in file order; a polygon with no label or several, a label in no polygon and a shape that
/// is no polygon become notes
pub(crate) fn regions(layout: &Layout, origin: Pt, notes: &mut Vec<Note>) -> Vec<Region> {
    let layers: BTreeMap<&str, (Layer, Side)> = layout
        .layers
        .iter()
        .filter_map(|l| Some((l.name.as_str(), region_layer(l.user_name.as_deref()?)?)))
        .collect();
    let mut polygons: Vec<Polygon<'_>> = Vec::new();
    for shape in &layout.graphics {
        let Some(&(layer, side)) = layers.get(shape.layer.as_str()) else {
            continue;
        };
        let points = match &shape.geom {
            Geom::Poly(p) if p.len() >= 3 => p.clone(),
            Geom::Rect(a, b) => vec![*a, Pt::new(b.x, a.y), *b, Pt::new(a.x, b.y)],
            _ => {
                notes.push(Note::Shape { layer, side });
                continue;
            }
        };
        polygons.push(Polygon {
            layer,
            side,
            points,
            labels: Vec::new(),
        });
    }
    for text in &layout.texts {
        let Some(&(layer, side)) = layers.get(text.layer.as_str()) else {
            continue;
        };
        let home = polygons
            .iter_mut()
            .filter(|p| p.layer == layer && p.side == side && inside(&p.points, text.at))
            .min_by_key(|p| area(&p.points));
        match home {
            Some(p) => p.labels.push(&text.text),
            None => notes.push(Note::Stray {
                layer,
                side,
                label: text.text.clone(),
            }),
        }
    }
    let mut out = Vec::new();
    for p in polygons {
        match p.labels.as_slice() {
            [label] => out.push(Region {
                layer: p.layer,
                side: p.side,
                label: one_line(label),
                points: p.points.iter().map(|&q| placed(q, origin)).collect(),
            }),
            [] => notes.push(Note::Unlabelled {
                layer: p.layer,
                side: p.side,
                at: point(p.points[0]),
            }),
            labels => notes.push(Note::Labels {
                layer: p.layer,
                side: p.side,
                labels: labels.iter().map(|l| (*l).to_owned()).collect(),
            }),
        }
    }
    out
}

/// A label on one line: its lines joined by a space
fn one_line(text: &str) -> String {
    text.split(['\n', '\r'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `p` lies inside the polygon (even-odd rule)
fn inside(polygon: &[Pt], p: Pt) -> bool {
    let mut odd = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            // where the edge crosses the line y = p.y, compared without dividing
            let lhs = i128::from(p.x - a.x) * i128::from(b.y - a.y);
            let rhs = i128::from(b.x - a.x) * i128::from(p.y - a.y);
            if (lhs < rhs) == (b.y > a.y) {
                odd = !odd;
            }
        }
    }
    odd
}

/// Twice the polygon's area, in square nanometres
fn area(polygon: &[Pt]) -> i128 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)
        })
        .sum::<i128>()
        .abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_inside_a_square_and_not_beside_it() {
        let square = [
            Pt::new(0, 0),
            Pt::new(10, 0),
            Pt::new(10, 10),
            Pt::new(0, 10),
        ];
        assert!(inside(&square, Pt::new(5, 5)));
        assert!(!inside(&square, Pt::new(15, 5)));
        assert!(!inside(&square, Pt::new(5, -1)));
        assert_eq!(area(&square), 200);
    }

    #[test]
    fn a_label_spans_one_line() {
        assert_eq!(one_line("USB\nHub "), "USB Hub");
    }
}
