//! The laid-out figure written as SVG: classes of `vz-figures.css` only, no colour or font of its own

use crate::geom::{Bx, Cubic, P, arc_cubics, cubics};
use crate::layout::{Layout, Map, Panel};
use crate::scene::{Dot, Kind, Path, Seg, Thing};
use crate::text::Block;
use std::fmt::Write as _;
use vz_core::board::Mm;
use vz_core::board::diagram::Look;
use vz_core::board::diagram::Shape;
use vz_core::svg_geometry::Anchor;

/// Why writing to a `String` cannot fail
const TO_STRING: &str = "writing to a String cannot fail";
/// A connector's pad drawn as a dot of this radius in pixels at least
const DOT_MIN: f64 = 1.0;
/// A connector's pad drawn as a dot of this radius in pixels at most
const DOT_MAX: f64 = 3.5;
/// Pads drawn as dots at most; a connector with more shows its body only
const DOTS_MAX: usize = 64;
/// Pixels between two pad dots at least; closer pads show the body only
const DOT_ROOM: f64 = 1.0;
/// The corner radius of a part's box
const PART_RX: f64 = 2.0;
/// The corner radius of a connector's shell: a metal can, nearly square
const SHELL_RX: f64 = 1.0;
/// The radius of an LED's dot in pixels at least
const LED_MIN: f64 = 2.5;
/// The radius of an LED's dot in pixels at most
const LED_MAX: f64 = 4.0;

/// The radius a round part is drawn at, from the radius of its body in pixels
pub(crate) fn drawn_radius(shape: Shape, r: f64) -> f64 {
    if shape == Shape::Led {
        r.clamp(LED_MIN, LED_MAX)
    } else {
        r
    }
}
/// The radius of the dot a leader into a region ends on
const LEADER_DOT: f64 = 2.0;

/// A number as SVG writes it: two decimals at most, no `-0`
pub(crate) fn num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r == 0.0 {
        "0".to_owned()
    } else {
        format!("{r}")
    }
}

/// Text with `&`, `<`, `>` and `"` escaped
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// The SVG of a layout
pub(crate) fn write(layout: &Layout, title: &str, desc: &str) -> String {
    let (w, h) = (num(layout.width), num(layout.height));
    let mut out = format!(
        "<svg class=\"vz-svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\" aria-label=\"{}\" xmlns=\"http://www.w3.org/2000/svg\">\n",
        escape(title)
    );
    writeln!(out, "  <title>{}</title>", escape(title)).expect(TO_STRING);
    writeln!(out, "  <desc>{}</desc>", escape(desc)).expect(TO_STRING);
    for panel in &layout.panels {
        panel_svg(&mut out, panel);
    }
    out.push_str("</svg>\n");
    out
}

fn panel_svg(out: &mut String, panel: &Panel) {
    let map = &panel.map;
    writeln!(out, "  <!-- the {} side -->", panel.scene.side).expect(TO_STRING);
    out.push_str("  <g>\n");
    let mut d = path_d(&panel.scene.outline, map);
    for c in &panel.scene.cutouts {
        d.push(' ');
        d += &path_d(c, map);
    }
    for (at, r) in &panel.scene.holes {
        d.push(' ');
        d += &circle_d(map.p(*at), map.len(Mm(*r)));
    }
    writeln!(
        out,
        "    <path d=\"{d}\" fill-rule=\"evenodd\" class=\"faint\"/>"
    )
    .expect(TO_STRING);
    writeln!(
        out,
        "    <path d=\"{d}\" fill-rule=\"evenodd\" class=\"thin\"/>"
    )
    .expect(TO_STRING);
    // regions under parts, parts under captions
    for thing in panel.scene.things.iter().filter(|t| t.is_region()) {
        thing_svg(out, thing, map);
    }
    for thing in panel.scene.things.iter().filter(|t| !t.is_region()) {
        thing_svg(out, thing, map);
    }
    for (_, block) in &panel.inner {
        block_svg(out, block);
    }
    for c in &panel.outer {
        let mut d = String::new();
        for (i, p) in c.leader.iter().enumerate() {
            write!(
                d,
                "{}{} {}",
                if i == 0 { "M" } else { " L" },
                num(p.x),
                num(p.y)
            )
            .expect(TO_STRING);
        }
        writeln!(out, "    <path d=\"{d}\" class=\"thin\"/>").expect(TO_STRING);
        if let Some(p) = c.dot {
            writeln!(
                out,
                "    <circle cx=\"{}\" cy=\"{}\" r=\"{}\" class=\"thin head\"/>",
                num(p.x),
                num(p.y),
                num(LEADER_DOT)
            )
            .expect(TO_STRING);
        }
        block_svg(out, &c.block);
    }
    if let Some(t) = &panel.title {
        block_svg(out, t);
    }
    out.push_str("  </g>\n");
}

/// A path's `d`, closed
fn path_d(path: &Path, map: &Map) -> String {
    let mut at = map.p(path.start);
    let mut d = format!("M{} {}", num(at.x), num(at.y));
    for seg in &path.segs {
        match *seg {
            Seg::Line(to) => {
                let to = map.p(to);
                write!(d, " L{} {}", num(to.x), num(to.y)).expect(TO_STRING);
                at = to;
            }
            Seg::Arc { mid, to } => {
                let (mid, to) = (map.p(mid), map.p(to));
                match arc_cubics(at, mid, to) {
                    Some(pieces) => write_cubics(&mut d, &pieces),
                    None => write!(d, " L{} {}", num(to.x), num(to.y)).expect(TO_STRING),
                }
                at = to;
            }
        }
    }
    d.push('Z');
    d
}

/// Cubic pieces as path commands
fn write_cubics(d: &mut String, pieces: &[Cubic]) {
    for [c1, c2, end] in pieces {
        write!(
            d,
            " C{} {} {} {} {} {}",
            num(c1.x),
            num(c1.y),
            num(c2.x),
            num(c2.y),
            num(end.x),
            num(end.y)
        )
        .expect(TO_STRING);
    }
}

/// A circle as a closed path of four quarter curves
fn circle_d(c: P, r: f64) -> String {
    let mut d = format!("M{} {}", num(c.x + r), num(c.y));
    write_cubics(&mut d, &cubics(c, r, 0.0, std::f64::consts::TAU));
    d.push('Z');
    d
}

fn polygon_d(points: &[P], map: &Map) -> String {
    let mut d = String::new();
    for (i, p) in points.iter().enumerate() {
        let p = map.p(*p);
        write!(
            d,
            "{}{} {}",
            if i == 0 { "M" } else { " L" },
            num(p.x),
            num(p.y)
        )
        .expect(TO_STRING);
    }
    d.push('Z');
    d
}

fn rect(out: &mut String, b: Bx, rx: f64, class: &str) {
    writeln!(
        out,
        "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" class=\"{class}\"/>",
        num(b.x0),
        num(b.y0),
        num(b.width()),
        num(b.height()),
        num(rx)
    )
    .expect(TO_STRING);
}

fn thing_svg(out: &mut String, thing: &Thing, map: &Map) {
    let mut body = String::new();
    let accent = thing.look == Look::Highlight;
    match &thing.kind {
        Kind::Block { tint, polygons } => {
            let class = if accent { "tint-accent" } else { tint };
            for poly in polygons {
                writeln!(
                    body,
                    "    <path d=\"{}\" class=\"{class}\"/>",
                    polygon_d(poly, map)
                )
                .expect(TO_STRING);
            }
        }
        Kind::Room { polygons } => {
            let class = if accent {
                "accent-line dash"
            } else {
                "thin dash"
            };
            for poly in polygons {
                writeln!(
                    body,
                    "    <path d=\"{}\" class=\"{class}\"/>",
                    polygon_d(poly, map)
                )
                .expect(TO_STRING);
            }
        }
        Kind::Part {
            body: b,
            shape,
            dots,
        } => part_svg(&mut body, map.bx(*b), *shape, dots, map, accent),
    }
    if thing.look == Look::Dim {
        out.push_str("    <g class=\"dim\">\n");
        for line in body.lines() {
            writeln!(out, "  {line}").expect(TO_STRING);
        }
        out.push_str("    </g>\n");
    } else {
        out.push_str(&body);
    }
}

fn part(out: &mut String, b: Bx, rx: f64, accent: bool) {
    rect(out, b, rx, "hollow");
    if accent {
        rect(out, b, rx, "accent-line");
    }
}

/// A part as its shape draws it, `b` its body in pixels
fn part_svg(out: &mut String, b: Bx, shape: Shape, dots: &[Dot], map: &Map, accent: bool) {
    let c = b.centre();
    let r = b.width().min(b.height()) / 2.0;
    match shape {
        Shape::Box => part(out, b, PART_RX, accent),
        Shape::Shell => part(out, b, SHELL_RX, accent),
        Shape::Pads => {
            if !dots_svg(out, dots, map, accent) {
                part(out, b, PART_RX, accent);
            }
        }
        Shape::Led => {
            let class = if accent { "accent" } else { "ink" };
            circle(out, c, drawn_radius(shape, r), class);
        }
        Shape::Button => {
            circle(out, c, r, "hollow");
            if accent {
                circle(out, c, r, "accent-line");
            }
        }
    }
}

fn circle(out: &mut String, c: P, r: f64, class: &str) {
    writeln!(
        out,
        "    <circle cx=\"{}\" cy=\"{}\" r=\"{}\" class=\"{class}\"/>",
        num(c.x),
        num(c.y),
        num(r)
    )
    .expect(TO_STRING);
}

/// A connector's pads as dots, when there are few enough and they keep apart; whether it drew them
fn dots_svg(out: &mut String, dots: &[Dot], map: &Map, accent: bool) -> bool {
    if dots.is_empty() || dots.len() > DOTS_MAX {
        return false;
    }
    let placed: Vec<(P, f64)> = dots
        .iter()
        .map(|d| {
            let at = map.p(d.at);
            (
                P::new(at.x - 0.5, at.y - 0.5),
                map.len(Mm(d.radius)).clamp(DOT_MIN, DOT_MAX),
            )
        })
        .collect();
    let apart = placed.iter().enumerate().all(|(i, (a, ra))| {
        placed[i + 1..]
            .iter()
            .all(|(b, rb)| a.distance(*b) >= ra + rb + DOT_ROOM)
    });
    if !apart {
        return false;
    }
    let class = if accent { "accent" } else { "ink" };
    for (at, r) in placed {
        writeln!(
            out,
            "    <circle cx=\"{}\" cy=\"{}\" r=\"{}\" class=\"{class}\"/>",
            num(at.x),
            num(at.y),
            num(r)
        )
        .expect(TO_STRING);
    }
    true
}

fn block_svg(out: &mut String, block: &Block) {
    for line in &block.lines {
        let anchor = match line.anchor {
            Anchor::Start => "",
            Anchor::Middle => " text-anchor=\"middle\"",
            Anchor::End => " text-anchor=\"end\"",
        };
        writeln!(
            out,
            "    <text x=\"{}\" y=\"{}\"{anchor} class=\"{}\">{}</text>",
            num(line.at.x),
            num(line.at.y),
            line.classes,
            escape(&line.text)
        )
        .expect(TO_STRING);
    }
}
