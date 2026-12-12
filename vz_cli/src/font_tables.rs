//! `vz font-tables`: the advance tables of the book fonts (FRAME-6).
//!
//! `show` names the table a book's `theme.font.text` picks. `generate` reads the OFL font files from a folder and
//! writes `vz_core/fonts/tables.txt`, the committed tables [`vz_core::font_metrics`] measures figure text with. It
//! is a development command: the folder comes from `--fonts` or `VZ_FONTS_DIR`.

use crate::book::Book;
use crate::registry::Registered;
use crate::written::{Did, report, write_checked};
use clap::{ArgMatches, Command, FromArgMatches};
use skrifa::{MetadataProvider, raw::TableProvider};
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use vc_ui::{Exit, Paint};
use vz_core::font_metrics::{FontTable, MONO_FAMILY, WEIGHT_REGULAR, WEIGHT_STRONG, render_tables};

/// Where the generated tables are written, from the repository root
const TABLES_PATH: &str = "vz_core/fonts/tables.txt";

/// The characters a table holds, besides the ranges below: dashes, quotes, bullets, arrows, signs and units
const EXTRA_CHARS: &str = "–—‘’“”•…←↑→↓−×÷≈≠≤≥∼°µΩΔμπ";
/// Printable ASCII and Latin-1
const RANGES: [std::ops::RangeInclusive<u32>; 2] = [0x20..=0x7E, 0xA0..=0xFF];

/// One table to build: the file it comes from and what to read of it
struct Spec {
    family: &'static str,
    file: &'static str,
    weight: u16,
    /// Whether the file is variable: its `wght` axis is set to `weight`
    variable: bool,
}

const SPECS: [Spec; 8] = [
    spec(
        "IBM Plex Sans",
        "IBMPlexSans-Regular.ttf",
        WEIGHT_REGULAR,
        false,
    ),
    spec(
        "IBM Plex Sans",
        "IBMPlexSans-SemiBold.ttf",
        WEIGHT_STRONG,
        false,
    ),
    spec("Inter", "Inter.ttf", WEIGHT_REGULAR, true),
    spec("Inter", "Inter.ttf", WEIGHT_STRONG, true),
    spec("Roboto", "Roboto.ttf", WEIGHT_REGULAR, true),
    spec("Roboto", "Roboto.ttf", WEIGHT_STRONG, true),
    spec(
        MONO_FAMILY,
        "IBMPlexMono-Regular.ttf",
        WEIGHT_REGULAR,
        false,
    ),
    spec(
        MONO_FAMILY,
        "IBMPlexMono-SemiBold.ttf",
        WEIGHT_STRONG,
        false,
    ),
];

const fn spec(family: &'static str, file: &'static str, weight: u16, variable: bool) -> Spec {
    Spec {
        family,
        file,
        weight,
        variable,
    }
}

/// Why a table cannot be built from the font files
#[derive(Debug)]
enum FontError {
    /// A font file cannot be read
    Read(PathBuf, std::io::Error),
    /// A font file does not parse
    Parse(PathBuf, skrifa::raw::ReadError),
    /// A static font's weight is not the one the table is for
    Weight(PathBuf, u16),
    /// A font has no `head` or `OS/2` table
    Tables(PathBuf, skrifa::raw::ReadError),
    /// A variable font has no `wght` axis or cannot be set to the weight
    Axis(PathBuf),
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(p, _) => write!(f, "reading {}", p.display()),
            Self::Parse(p, _) => write!(f, "parsing {}", p.display()),
            Self::Weight(p, w) => write!(
                f,
                "{} has weight {w}, not the one the table is for",
                p.display()
            ),
            Self::Tables(p, _) => write!(f, "{} has no head or OS/2 table", p.display()),
            Self::Axis(p) => write!(
                f,
                "{} has no wght axis that reaches the table's weight",
                p.display()
            ),
        }
    }
}

impl Error for FontError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(_, e) => Some(e),
            Self::Parse(_, e) | Self::Tables(_, e) => Some(e),
            Self::Weight(..) | Self::Axis(_) => None,
        }
    }
}

/// The characters a table holds
fn charset() -> impl Iterator<Item = char> {
    RANGES
        .into_iter()
        .flatten()
        .filter_map(char::from_u32)
        .chain(EXTRA_CHARS.chars())
}

/// A font file read at one weight
struct Opened<'a> {
    font: skrifa::FontRef<'a>,
    location: skrifa::instance::Location,
}

impl<'a> Opened<'a> {
    /// `data` as a font at `spec`'s weight: a variable font's `wght` axis is set to it, a static font must have it
    fn new(data: &'a [u8], path: &Path, spec: &Spec) -> Result<Self, FontError> {
        let font = skrifa::FontRef::new(data).map_err(|e| FontError::Parse(path.to_owned(), e))?;
        if spec.variable {
            let wght = skrifa::Tag::new(b"wght");
            if !font.axes().iter().any(|a| a.tag() == wght) {
                return Err(FontError::Axis(path.to_owned()));
            }
        } else {
            let weight = font
                .os2()
                .map_err(|e| FontError::Tables(path.to_owned(), e))?
                .us_weight_class();
            if weight != spec.weight {
                return Err(FontError::Weight(path.to_owned(), weight));
            }
        }
        let location = font.axes().location([("wght", f32::from(spec.weight))]);
        Ok(Self { font, location })
    }

    /// The advance of `c` in the font's units per em; `None` when the font has no glyph for it
    fn advance(&self, c: char) -> Option<f32> {
        let glyph = self.font.charmap().map(c)?;
        self.font
            .glyph_metrics(skrifa::instance::Size::unscaled(), &self.location)
            .advance_width(glyph)
    }
}

/// The table of `spec`, read from the font file in `dir`
fn build(dir: &Path, spec: &Spec) -> Result<FontTable, FontError> {
    let path = dir.join(spec.file);
    let data = std::fs::read(&path).map_err(|e| FontError::Read(path.clone(), e))?;
    let opened = Opened::new(&data, &path, spec)?;
    let units_per_em = opened
        .font
        .head()
        .map_err(|e| FontError::Tables(path.clone(), e))?
        .units_per_em();
    let advances = charset()
        .filter_map(|c| opened.advance(c).map(|a| (c, a.round() as u16)))
        .collect();
    Ok(FontTable {
        family: spec.family.to_owned(),
        weight: spec.weight,
        mono: spec.family == MONO_FAMILY,
        units_per_em,
        advances,
    })
}

/// The tables of every font file in `dir`
fn build_all(dir: &Path) -> Result<Vec<FontTable>, FontError> {
    SPECS.iter().map(|s| build(dir, s)).collect()
}

#[derive(clap::Args)]
struct GenerateArgs {
    /// The folder with the OFL font files (`IBMPlexSans-Regular.ttf`, `IBMPlexSans-SemiBold.ttf`,
    /// `IBMPlexMono-Regular.ttf`, `IBMPlexMono-SemiBold.ttf`, the variable `Inter.ttf` and `Roboto.ttf`)
    #[arg(long, env = "VZ_FONTS_DIR", value_hint = clap::ValueHint::DirPath)]
    fonts: PathBuf,
    /// The kit's repository, where the tables are written
    #[arg(long, default_value = ".", value_hint = clap::ValueHint::DirPath)]
    root: PathBuf,
    /// Write nothing; fail when the committed tables are stale
    #[arg(long)]
    check: bool,
}

#[derive(clap::Args)]
struct ShowArgs {
    /// The project whose zensical.toml is read
    #[arg(long, default_value = ".", value_hint = clap::ValueHint::DirPath)]
    root: PathBuf,
}

pub(crate) fn command() -> Command {
    Command::new("font-tables")
        .about("The advance tables of the book fonts that measure figure text")
        .display_order(70)
        .subcommand_required(true)
        .subcommand(
            <ShowArgs as clap::Args>::augment_args(
                Command::new("show")
                    .about("Name the table the book's theme.font.text picks")
                    .after_help("Examples:\n  vz font-tables show\n  vz font-tables show --root ../book"),
            ),
        )
        .subcommand(
            <GenerateArgs as clap::Args>::augment_args(
                Command::new("generate")
                    .about("Write the committed tables from the font files (development)")
                    .after_help("Examples:\n  vz font-tables generate --fonts ~/fonts\n  VZ_FONTS_DIR=~/fonts vz font-tables generate --check"),
            ),
        )
        .after_help("Examples:\n  vz font-tables show\n  VZ_FONTS_DIR=~/fonts vz font-tables generate --check")
}

#[expect(
    clippy::print_stdout,
    reason = "the command's answer, printed in this one place"
)]
pub(crate) fn run(matches: &ArgMatches) -> Result<Exit, Box<dyn Error>> {
    match matches.subcommand() {
        Some(("show", m)) => {
            let book = Book::read(&ShowArgs::from_arg_matches(m)?.root)?;
            let font = book.fonts();
            let asked = book.text_font.as_deref();
            // spirit-level: allow(print-in-library) vz_cli carries the vz binary's whole logic (AGENTS.md section 5)
            println!("{}", describe(asked, font.family()));
            Ok(Exit::SUCCESS)
        }
        Some(("generate", m)) => {
            let args = GenerateArgs::from_arg_matches(m)?;
            let text = render_tables(&build_all(&args.fonts)?);
            let w = write_checked(
                &args.root.join(TABLES_PATH),
                &text,
                format!("{} tables", SPECS.len()),
                args.check,
            )?;
            report(Paint::stdout(), &w);
            Ok(if w.did == Did::Stale {
                Exit::FAILURE
            } else {
                Exit::SUCCESS
            })
        }
        _ => Err("no font-tables command given".into()),
    }
}

/// The line `show` prints for a book whose `theme.font.text` is `asked`, measured in `family`
fn describe(asked: Option<&str>, family: &str) -> String {
    match asked {
        None => format!("theme.font.text is not set: {family} (Zensical's own)"),
        Some(name) if vz_core::font_metrics::BookFont::knows(name) => {
            format!("theme.font.text = \"{name}\": {family}")
        }
        Some(name) => format!("theme.font.text = \"{name}\" has no table: {family}, the widest"),
    }
}

inventory::submit! { Registered { command, run } }

#[cfg(test)]
mod tests {
    use super::*;
    use vz_core::font_metrics::{BookFont, TEXT_FAMILIES, committed};
    use vz_core::svg_geometry::TextMetrics;

    /// The folder of font files, when the setting names one
    fn fonts_dir() -> Option<PathBuf> {
        let dir = std::env::var_os("VZ_FONTS_DIR").map(PathBuf::from);
        if dir.is_none() {
            #[expect(clippy::print_stderr, reason = "a test says it skipped")]
            {
                eprintln!(
                    "skipped: VZ_FONTS_DIR names no folder of font files, the tables are not compared with them"
                );
            }
        }
        dir
    }

    const SAMPLES: [&str; 4] = [
        "Device registers and flags",
        "0123456789 mV 3.3 V — 12.5 kHz",
        "The quick brown fox jumps over the lazy dog (Ω ≤ 10 µs)",
        "WWWWWiiiiillll",
    ];

    #[test]
    fn widths_are_within_one_percent_of_the_fonts_own_advances() {
        let Some(dir) = fonts_dir() else { return };
        for s in &SPECS {
            let data = std::fs::read(dir.join(s.file)).unwrap();
            let opened = Opened::new(&data, &dir.join(s.file), s).unwrap();
            let upem = f64::from(opened.font.head().unwrap().units_per_em());
            let font = BookFont::new(Some(s.family));
            for sample in SAMPLES {
                // a character the font lacks is measured as the widest of ASCII: not the font's own advance
                let text: String = sample
                    .chars()
                    .filter(|c| opened.advance(*c).is_some())
                    .collect();
                let text = text.as_str();
                let own: f64 = text
                    .chars()
                    .filter_map(|c| opened.advance(c))
                    .map(f64::from)
                    .sum::<f64>()
                    * 16.0
                    / upem;
                let ours = font.advance(
                    text,
                    16.0,
                    s.weight == WEIGHT_STRONG,
                    s.family == MONO_FAMILY,
                );
                assert!(
                    (ours - own).abs() <= own * 0.01,
                    "{} {} {text:?}: table {ours}, font {own}",
                    s.family,
                    s.weight
                );
            }
        }
    }

    #[test]
    fn the_committed_tables_are_what_the_fonts_give() {
        let Some(dir) = fonts_dir() else { return };
        assert_eq!(build_all(&dir).unwrap(), committed());
    }

    #[test]
    fn the_book_picks_its_font_from_zensical_toml() {
        let dir = std::env::temp_dir().join(format!("vz_cli_fonts_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let family = |toml: &str| {
            std::fs::write(dir.join("zensical.toml"), toml).unwrap();
            Book::read(&dir).unwrap().fonts().family()
        };
        assert_eq!(
            family("[project]\n[project.theme.font]\ntext = \"Roboto\"\n"),
            "Roboto"
        );
        assert_eq!(
            family("[project]\n[project.theme.font]\ntext = \"IBM Plex Sans\"\n"),
            "IBM Plex Sans"
        );
        assert_eq!(family("[project]\n"), "Inter");
        let unknown = family("[project]\n[project.theme.font]\ntext = \"Comic Neue\"\n");
        assert_eq!(unknown, BookFont::widest_family());
        assert!(TEXT_FAMILIES.contains(&unknown));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn show_says_when_a_font_has_no_table() {
        assert!(describe(Some("Comic Neue"), "Inter").contains("no table"));
        assert!(describe(None, "Inter").contains("not set"));
        assert!(!describe(Some("Inter"), "Inter").contains("no table"));
    }
}
