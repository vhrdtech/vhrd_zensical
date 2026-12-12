//! Synthetic boards, written by the tests: a snapshot and a diagram file as text

use std::fmt::Write as _;

/// Why writing to a `String` cannot fail
const TO_STRING: &str = "writing to a String cannot fail";

/// A footprint of a synthetic board
pub struct Part<'a> {
    pub reference: &'a str,
    pub value: &'a str,
    pub library: &'a str,
    pub side: &'a str,
    pub at: (f64, f64),
    pub rotation: f64,
    pub body: Option<((f64, f64), (f64, f64))>,
    /// Its body's outline, local; empty when it is its box
    pub outline: Vec<(f64, f64)>,
    pub connector: bool,
    /// Pads: local centre and size
    pub pads: Vec<((f64, f64), (f64, f64))>,
}

impl<'a> Part<'a> {
    pub fn new(reference: &'a str, value: &'a str, side: &'a str, at: (f64, f64)) -> Self {
        Self {
            reference,
            value,
            library: "Demo:Part",
            side,
            at,
            rotation: 0.0,
            body: None,
            outline: Vec::new(),
            connector: false,
            pads: Vec::new(),
        }
    }

    pub fn body(mut self, w: f64, h: f64) -> Self {
        self.body = Some(((-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0)));
        self
    }

    pub fn rotated(mut self, rotation: f64) -> Self {
        self.rotation = rotation;
        self
    }

    /// A connector with a row of `n` round pads `pitch` apart along x, centred
    pub fn header(mut self, n: usize, pitch: f64) -> Self {
        self.connector = true;
        self.library = "Demo:PinHeader";
        let x0 = -(n as f64 - 1.0) * pitch / 2.0;
        self.pads = (0..n)
            .map(|i| ((x0 + i as f64 * pitch, 0.0), (1.7, 1.7)))
            .collect();
        let w = n as f64 * pitch;
        self.body(w, pitch)
    }

    /// A USB-C receptacle 9 x 7.2 mm
    pub fn usb_c(mut self) -> Self {
        self.connector = true;
        self.library = "Demo:USB_C_Receptacle";
        self.pads = vec![((-3.2, -2.7), (0.6, 1.15)), ((3.2, -2.7), (0.6, 1.15))];
        // a shell whose far corners are rounded off
        self.outline = vec![
            (-4.5, -3.6),
            (4.5, -3.6),
            (4.5, 2.6),
            (3.5, 3.6),
            (-3.5, 3.6),
            (-4.5, 2.6),
        ];
        self.body(9.0, 7.2)
    }
}

/// A region of a synthetic board
pub struct Region<'a> {
    pub layer: &'a str,
    pub side: &'a str,
    pub label: &'a str,
    pub points: Vec<(f64, f64)>,
}

/// A rectangle's corners, clockwise
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// A board `w` x `h` mm with corners rounded by `r`, its holes, parts and regions, as a snapshot's text
pub fn snapshot(
    w: f64,
    h: f64,
    r: f64,
    holes: &[(f64, f64)],
    parts: &[Part<'_>],
    regions: &[Region<'_>],
) -> String {
    let mut s = String::from("format = 1\nboard = \"hw/demo/demo.kicad_pcb\"\n");
    s += "sha256 = \"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\"\n\n";
    let k = r * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
    let edge = |s: &mut String, to: (f64, f64), mid: Option<(f64, f64)>| {
        write!(s, "[[outline.edges]]\nto = [{}, {}]\n", to.0, to.1).expect(TO_STRING);
        if let Some(m) = mid {
            writeln!(s, "mid = [{}, {}]", m.0, m.1).expect(TO_STRING);
        }
        s.push('\n');
    };
    write!(s, "[outline]\nstart = [{r}, 0.0]\n\n").expect(TO_STRING);
    edge(&mut s, (w - r, 0.0), None);
    edge(&mut s, (w, r), Some((w - k, k)));
    edge(&mut s, (w, h - r), None);
    edge(&mut s, (w - r, h), Some((w - k, h - k)));
    edge(&mut s, (r, h), None);
    edge(&mut s, (0.0, h - r), Some((k, h - k)));
    edge(&mut s, (0.0, r), None);
    edge(&mut s, (r, 0.0), Some((k, k)));
    for (x, y) in holes {
        write!(s, "[[hole]]\nat = [{x}, {y}]\ndiameter = 3.2\n\n").expect(TO_STRING);
    }
    for p in parts {
        write!(
            s,
            "[[footprint]]\nref = \"{}\"\nvalue = \"{}\"\nlibrary = \"{}\"\nside = \"{}\"\nat = [{}, {}]\nrotation = {:?}\n",
            p.reference, p.value, p.library, p.side, p.at.0, p.at.1, p.rotation
        )
        .expect(TO_STRING);
        if let Some((a, b)) = p.body {
            writeln!(s, "body = [[{:?}, {:?}], [{:?}, {:?}]]", a.0, a.1, b.0, b.1)
                .expect(TO_STRING);
        }
        if !p.outline.is_empty() {
            let points: Vec<String> = p
                .outline
                .iter()
                .map(|(x, y)| format!("[{x:?}, {y:?}]"))
                .collect();
            writeln!(s, "outline = [{}]", points.join(", ")).expect(TO_STRING);
        }
        if p.connector {
            s += "connector = true\n";
        }
        s.push('\n');
        for (i, (at, size)) in p.pads.iter().enumerate() {
            write!(
                s,
                "[[footprint.pads]]\nnumber = \"{}\"\nat = [{:?}, {:?}]\nsize = [{:?}, {:?}]\nshape = \"circle\"\n\n",
                i + 1,
                at.0,
                at.1,
                size.0,
                size.1
            )
            .expect(TO_STRING);
        }
    }
    for r in regions {
        let points: Vec<String> = r
            .points
            .iter()
            .map(|(x, y)| format!("[{x:?}, {y:?}]"))
            .collect();
        write!(
            s,
            "[[region]]\nlayer = \"{}\"\nside = \"{}\"\nlabel = \"{}\"\npoints = [{}]\n\n",
            r.layer,
            r.side,
            r.label,
            points.join(", ")
        )
        .expect(TO_STRING);
    }
    s
}
