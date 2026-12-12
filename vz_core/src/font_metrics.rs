//! Advance tables of the fonts a book sets its text in, for measuring the text of a figure.
//!
//! A [`FontTable`] holds the advance of each character of one font at one weight, in the font's units per em. The
//! committed tables (`fonts/tables.txt`, written by `vz font-tables` from the OFL font files) cover IBM Plex Sans,
//! Inter and Roboto for the page's text and IBM Plex Mono for code, each at weights 400 and 600. [`BookFont`]
//! picks them from the book's `theme.font.text` and implements [`TextMetrics`].
//!
//! A table has no kerning, no ligatures and no shaping: a width is the sum of the characters' advances. A
//! character a table lacks counts as the widest of printable ASCII, so a missing glyph never makes a figure's
//! text look narrower than it is.

use crate::svg_geometry::TextMetrics;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

/// The committed tables, as `vz font-tables` writes them
const TABLES_TEXT: &str = include_str!("../fonts/tables.txt");

/// The page's text fonts a table exists for
pub const TEXT_FAMILIES: [&str; 3] = ["IBM Plex Sans", "Inter", "Roboto"];
/// The code font; every `mono` text is measured in it
pub const MONO_FAMILY: &str = "IBM Plex Mono";
/// The text font of a book that names none: Zensical's own
pub const DEFAULT_TEXT_FAMILY: &str = "Inter";
/// The weight of regular text
pub const WEIGHT_REGULAR: u16 = 400;
/// The weight of strong text
pub const WEIGHT_STRONG: u16 = 600;

/// The first line of a table in the file: `table`, family, weight, mono (`0` or `1`), units per em
const TABLE_KEY: &str = "table";
/// The lowest and highest character whose widest advance is the fallback
const FALLBACK_RANGE: std::ops::RangeInclusive<char> = ' '..='~';
/// Bytes of a tables file at most
const TABLES_BYTES_MAX: usize = 1 << 20;

/// Why a tables file does not read
#[derive(Debug, PartialEq, Eq)]
pub struct TableError {
    /// The line, from 1
    pub line: usize,
    /// What is wrong with it
    pub what: String,
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "font tables, line {}: {}", self.line, self.what)
    }
}

impl std::error::Error for TableError {}

/// The advances of one font at one weight
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontTable {
    /// The family, as `theme.font` names it
    pub family: String,
    /// The weight the advances are of
    pub weight: u16,
    /// Whether the font is the code font
    pub mono: bool,
    /// The font's units per em: an advance is of this many
    pub units_per_em: u16,
    /// The advance of each character the table has, in units per em
    pub advances: BTreeMap<char, u16>,
}

impl FontTable {
    /// The advance of `c` in units per em: its own, or the widest of printable ASCII
    pub fn advance_units(&self, c: char) -> u16 {
        self.advances
            .get(&c)
            .copied()
            .unwrap_or_else(|| self.fallback_units())
    }

    /// The widest advance of printable ASCII, in units per em
    pub fn fallback_units(&self) -> u16 {
        self.advances
            .range(*FALLBACK_RANGE.start()..=*FALLBACK_RANGE.end())
            .map(|(_, a)| *a)
            .max()
            .unwrap_or(self.units_per_em)
    }

    /// The width of `text` in units per em
    pub fn width_units(&self, text: &str) -> u64 {
        text.chars().map(|c| u64::from(self.advance_units(c))).sum()
    }

    /// The width of `text` set at `size`, in the unit of `size`
    pub fn width(&self, text: &str, size: f64) -> f64 {
        // a width of units per em, well within an f64's exact integers
        #[expect(
            clippy::cast_precision_loss,
            reason = "a text's width in units is far below 2^52"
        )]
        let units = self.width_units(text) as f64;
        units * size / f64::from(self.units_per_em)
    }
}

/// Reads a tables file
///
/// # Errors
///
/// The file is longer than a tables file may be, or a line is malformed: [`TableError`] names it.
pub fn parse_tables(text: &str) -> Result<Vec<FontTable>, TableError> {
    let err = |line: usize, what: &str| TableError {
        line,
        what: what.to_owned(),
    };
    if text.len() > TABLES_BYTES_MAX {
        return Err(err(1, "the file is too long"));
    }
    let mut tables: Vec<FontTable> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        if fields.next() == Some(TABLE_KEY) {
            let (Some(family), Some(weight), Some(mono), Some(upem), None) = (
                fields.next(),
                fields.next().and_then(|w| w.parse().ok()),
                fields.next(),
                fields.next().and_then(|u| u.parse::<u16>().ok()),
                fields.next(),
            ) else {
                return Err(err(
                    n,
                    "a table line is `table`, family, weight, mono, units per em",
                ));
            };
            let mono = match mono {
                "0" => false,
                "1" => true,
                _ => return Err(err(n, "mono is 0 or 1")),
            };
            if upem == 0 {
                return Err(err(n, "units per em is 0"));
            }
            tables.push(FontTable {
                family: family.to_owned(),
                weight,
                mono,
                units_per_em: upem,
                advances: BTreeMap::new(),
            });
        } else {
            let table = tables
                .last_mut()
                .ok_or_else(|| err(n, "an advance before the first table line"))?;
            for pair in line.split(' ') {
                let (code, advance) = pair
                    .split_once(':')
                    .ok_or_else(|| err(n, "an advance is `hexcode:units`"))?;
                let c = u32::from_str_radix(code, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| err(n, "a code is not a character"))?;
                let advance = advance
                    .parse()
                    .ok()
                    .ok_or_else(|| err(n, "an advance is not a number"))?;
                table.advances.insert(c, advance);
            }
        }
    }
    Ok(tables)
}

/// Writes tables as a tables file: [`parse_tables`] reads it back
pub fn render_tables(tables: &[FontTable]) -> String {
    let mut out = String::from(
        "# Advance widths of the book fonts, generated by `vz font-tables`; do not edit.\n# Lines: `table`, family, weight, mono, units per em; then `hexcode:advance` pairs.\n",
    );
    for t in tables {
        let head = [
            TABLE_KEY.to_owned(),
            t.family.clone(),
            t.weight.to_string(),
            u8::from(t.mono).to_string(),
            t.units_per_em.to_string(),
        ];
        out.push_str(&head.join("\t"));
        out.push('\n');
        let pairs: Vec<String> = t
            .advances
            .iter()
            .map(|(c, a)| format!("{:x}:{a}", u32::from(*c)))
            .collect();
        out.push_str(&pairs.join(" "));
        out.push('\n');
    }
    out
}

/// The committed tables
///
/// # Panics
///
/// Never in a built kit: a test reads the committed file.
pub fn committed() -> &'static [FontTable] {
    static TABLES: OnceLock<Vec<FontTable>> = OnceLock::new();
    TABLES.get_or_init(|| {
        parse_tables(TABLES_TEXT).expect("the committed font tables parse (a test reads them)")
    })
}

/// The table of `family` at `weight`
fn find(family: &str, weight: u16) -> Option<&'static FontTable> {
    committed()
        .iter()
        .find(|t| t.family == family && t.weight == weight)
}

/// A family name without case or spaces, so `ibm plex sans` and `IBMPlexSans` agree
fn normalised(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// The fonts a book's figures are measured in
#[derive(Debug, Clone, Copy)]
pub struct BookFont {
    text: &'static str,
}

impl BookFont {
    /// The fonts of a book whose `theme.font.text` is `text_font`
    ///
    /// `None` is Zensical's own font, [`DEFAULT_TEXT_FAMILY`]. A name with no table is measured in the widest of
    /// [`TEXT_FAMILIES`], so a figure checked against it fits in whichever font the browser falls back to.
    pub fn new(text_font: Option<&str>) -> Self {
        let family = match text_font {
            None => Some(DEFAULT_TEXT_FAMILY),
            Some(name) => {
                let name = normalised(name);
                TEXT_FAMILIES.into_iter().find(|f| normalised(f) == name)
            }
        };
        Self {
            text: family.unwrap_or_else(Self::widest_family),
        }
    }

    /// Whether `text_font` has a table of its own
    pub fn knows(text_font: &str) -> bool {
        let name = normalised(text_font);
        TEXT_FAMILIES.into_iter().any(|f| normalised(f) == name)
    }

    /// The family the text is measured in
    pub fn family(&self) -> &'static str {
        self.text
    }

    /// The family of [`TEXT_FAMILIES`] whose strong table sets printable ASCII widest
    pub fn widest_family() -> &'static str {
        let ascii: String = FALLBACK_RANGE.collect();
        TEXT_FAMILIES
            .into_iter()
            .max_by(|a, b| {
                let width = |f: &str| find(f, WEIGHT_STRONG).map_or(0.0, |t| t.width(&ascii, 1.0));
                width(a).total_cmp(&width(b))
            })
            .unwrap_or(DEFAULT_TEXT_FAMILY)
    }

    /// The table a text of this weight and kind is measured with
    pub fn table(&self, bold: bool, mono: bool) -> Option<&'static FontTable> {
        let family = if mono { MONO_FAMILY } else { self.text };
        find(family, if bold { WEIGHT_STRONG } else { WEIGHT_REGULAR })
    }
}

impl TextMetrics for BookFont {
    fn advance(&self, text: &str, font_px: f64, bold: bool, mono: bool) -> f64 {
        self.table(bold, mono)
            .map_or(0.0, |t| t.width(text, font_px))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_tables_read_and_cover_every_font_at_both_weights() {
        let tables = parse_tables(TABLES_TEXT).unwrap();
        assert_eq!(tables.len(), 8);
        for family in TEXT_FAMILIES.into_iter().chain([MONO_FAMILY]) {
            for weight in [WEIGHT_REGULAR, WEIGHT_STRONG] {
                let t = find(family, weight).unwrap_or_else(|| panic!("{family} {weight}"));
                assert!(t.advances.len() > 200, "{family} {weight}");
                assert_eq!(t.mono, family == MONO_FAMILY);
            }
        }
        assert_eq!(render_tables(&tables), TABLES_TEXT);
    }

    #[test]
    fn the_code_font_is_monospaced() {
        let t = find(MONO_FAMILY, WEIGHT_REGULAR).unwrap();
        assert_eq!(t.advance_units('i'), t.advance_units('W'));
        assert_eq!(t.width("abcd", 10.0), 4.0 * 10.0 * 0.6);
    }

    #[test]
    fn a_font_is_picked_by_name_without_case_or_spaces() {
        assert_eq!(
            BookFont::new(Some("IBM Plex Sans")).family(),
            "IBM Plex Sans"
        );
        assert_eq!(BookFont::new(Some("ibmplexsans")).family(), "IBM Plex Sans");
        assert_eq!(BookFont::new(Some("roboto")).family(), "Roboto");
        assert_eq!(BookFont::new(None).family(), DEFAULT_TEXT_FAMILY);
    }

    #[test]
    fn an_unknown_font_takes_the_widest() {
        let unknown = BookFont::new(Some("Comic Neue"));
        assert_eq!(unknown.family(), BookFont::widest_family());
        assert!(!BookFont::knows("Comic Neue"));
        let sample = "Typical figure label 0123456789 mV";
        for family in TEXT_FAMILIES {
            let own = BookFont::new(Some(family)).advance(sample, 13.0, true, false);
            assert!(
                unknown.advance(sample, 13.0, true, false) >= own,
                "{family}"
            );
        }
    }

    #[test]
    fn strong_text_is_not_narrower_than_regular() {
        for family in TEXT_FAMILIES {
            let font = BookFont::new(Some(family));
            let regular = font.advance("Registers and flags", 13.0, false, false);
            let strong = font.advance("Registers and flags", 13.0, true, false);
            assert!(strong >= regular, "{family}");
        }
    }

    #[test]
    fn a_missing_character_counts_as_the_widest_ascii() {
        let t = find("Inter", WEIGHT_REGULAR).unwrap();
        assert_eq!(t.advance_units('\u{10FFFF}'), t.fallback_units());
        assert!(t.fallback_units() >= t.advance_units('W'));
    }

    #[test]
    fn a_malformed_file_names_its_line() {
        let e = parse_tables("table\tInter\t400\t0\t2048\n41:x\n").unwrap_err();
        assert_eq!(e.line, 2);
        let e = parse_tables("41:10\n").unwrap_err();
        assert_eq!(e.line, 1);
        let e = parse_tables("table\tInter\t400\t2\t2048\n").unwrap_err();
        assert!(e.what.contains("mono"), "{e}");
    }
}
