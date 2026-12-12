//! The shared fixtures (`tests/fixtures`), which the package's Python tests read too.

mod board;

use std::path::{Path, PathBuf};
use vz_core::abbreviations::{Abbreviations, AbbreviationsError};
use vz_core::code_index::{FORMAT, Index, Kind};
use vz_core::ext::{CODE_REFS_EXTENSION, Settings};
use vz_core::frame::{Checks, ChecksError, Level};
use vz_core::glossary::{Glossary, GlossaryError};
use vz_core::review::{Review, ReviewError, State};
use vz_core::sources::{Sources, SourcesError};

fn fixtures(format: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("a fixture is readable text")
}

/// Each `err-*` file of a format's folder whose name ends with `suffix`, with its error kind: the name's part
/// between `err-` and `suffix` that names a kind
fn error_files(format: &str, suffix: &str, kinds: &[&'static str]) -> Vec<(PathBuf, &'static str)> {
    let mut files: Vec<(PathBuf, &'static str)> = std::fs::read_dir(fixtures(format))
        .expect("the fixtures folder is there")
        .map(|e| e.expect("a fixture's entry is readable").path())
        .filter_map(|p| {
            let name = p
                .file_name()?
                .to_str()?
                .strip_suffix(suffix)?
                .strip_prefix("err-")?
                .to_owned();
            let kind = kinds
                .iter()
                .find(|k| name == **k || name.starts_with(&format!("{k}-")))
                .unwrap_or_else(|| panic!("{}: no error kind of {kinds:?}", p.display()));
            Some((p, *kind))
        })
        .collect();
    files.sort();
    for kind in kinds {
        assert!(
            files.iter().any(|(_, k)| k == kind),
            "{format}: no fixture for error kind {kind}"
        );
    }
    files
}

#[test]
fn the_glossary_fixture_reads() {
    let g = Glossary::parse(&read(&fixtures("glossary").join("ok.toml"))).unwrap();
    let names: Vec<&str> = g.terms.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["piece", "CRC", "tape"]);
    assert_eq!(g.find("PIECES").unwrap().name, "piece");
    assert_eq!(
        g.find("piece").unwrap().chapter.as_deref(),
        Some("../pieces/")
    );
    let crc = g.find("crc").unwrap();
    assert_eq!(crc.long.as_deref(), Some("cyclic redundancy check"));
    assert_eq!(crc.short, "A checksum over a piece.");
    assert_eq!(g.find("tape").unwrap().forms.len(), 0);
}

#[test]
fn every_glossary_error_fixture_fails_with_its_kind() {
    let kinds = ["parse", "blank-form", "chapter", "two-terms"];
    for (path, kind) in error_files("glossary", ".toml", &kinds) {
        let e = Glossary::parse(&read(&path)).unwrap_err();
        let got = match e {
            GlossaryError::TooLarge => "too-large",
            GlossaryError::Parse(_) => "parse",
            GlossaryError::BlankForm { .. } => "blank-form",
            GlossaryError::Chapter { .. } => "chapter",
            GlossaryError::TwoTerms { .. } => "two-terms",
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

#[test]
fn the_abbreviations_fixture_reads() {
    let a = Abbreviations::parse(&read(&fixtures("abbreviations").join("ok.toml"))).unwrap();
    assert_eq!(
        a.long_forms.keys().collect::<Vec<_>>(),
        ["CAN", "CRC", "I/O", "eMMC"]
    );
    assert_eq!(a.long_form("eMMC"), Some("embedded MultiMediaCard"));
    assert_eq!(a.long_form("emmc"), None);
}

#[test]
fn every_abbreviations_error_fixture_fails_with_its_kind() {
    let kinds = ["parse", "abbreviation", "long-form"];
    for (path, kind) in error_files("abbreviations", ".toml", &kinds) {
        let e = Abbreviations::parse(&read(&path)).unwrap_err();
        let got = match e {
            AbbreviationsError::TooLarge => "too-large",
            AbbreviationsError::Parse(_) => "parse",
            AbbreviationsError::Abbreviation { .. } => "abbreviation",
            AbbreviationsError::LongForm { .. } => "long-form",
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

#[test]
fn the_sources_fixture_reads() {
    let s = Sources::parse(&read(&fixtures("sources").join("ok.toml"))).unwrap();
    let names: Vec<&str> = s.sources.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["ww_stdlib", "shrink_wrap"]);
    let la = s.source_of("std_library/ww_logic_analyzer.md").unwrap();
    assert_eq!(la.crates, ["ww_logic_analyzer"]);
    assert_eq!(la.on_crates_io, ["ww_logic_analyzer"]);
    assert_eq!(la.root, "../ww_stdlib");
    assert!(!la.pinned);
    let serdes = s.source_of("serdes/index.md").unwrap();
    assert_eq!(serdes.crates.len(), 0);
    assert!(serdes.pinned);
    assert!(s.source_of("index.md").is_none());
}

#[test]
fn every_sources_error_fixture_fails_with_its_kind() {
    let kinds = [
        "parse",
        "format",
        "name",
        "two-sources",
        "root",
        "repository",
        "commit",
        "no-pages",
        "page-twice",
        "page",
    ];
    for (path, kind) in error_files("sources", ".toml", &kinds) {
        let e = Sources::parse(&read(&path)).unwrap_err();
        let got = match e {
            SourcesError::TooLarge => "too-large",
            SourcesError::TooMany => "too-many",
            SourcesError::Parse(_) => "parse",
            SourcesError::Format { .. } => "format",
            SourcesError::Name { .. } => "name",
            SourcesError::TwoSources { .. } => "two-sources",
            SourcesError::Root { .. } => "root",
            SourcesError::Repository { .. } => "repository",
            SourcesError::Commit { .. } => "commit",
            SourcesError::NoPages { .. } => "no-pages",
            SourcesError::Page { .. } => "page",
            SourcesError::PageTwice { .. } => "page-twice",
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

#[test]
fn the_frame_fixture_reads() {
    let c = Checks::parse(&read(&fixtures("frame").join("ok.toml"))).unwrap();
    let parts: Vec<(&str, Level)> = c.part.iter().map(|p| (p.title.as_str(), p.level)).collect();
    assert_eq!(
        parts,
        [
            ("Introduction", Level::Basic),
            ("Basic", Level::Basic),
            ("Advanced", Level::Advanced),
            ("Nomicon", Level::Nomicon)
        ]
    );
    assert_eq!(c.outside, ["Reference", "Articles"]);
    assert_eq!(
        c.logos,
        ["docs/assets/logo.svg", "docs/assets/logo-dark.svg"]
    );
    assert_eq!(
        c.figure_waivers.keys().collect::<Vec<_>>(),
        ["docs/assets/old_flow.svg"]
    );
    assert_eq!(c.bare_fences["guide/old.md"], 3);
    assert_eq!(c.bare_fences.len(), 2);
    assert_eq!(
        c.figure_layout_waivers.keys().collect::<Vec<_>>(),
        ["docs/figures/flow.svg: near-miss 'input' / 'output'"]
    );
}

#[test]
fn every_frame_error_fixture_fails_with_its_kind() {
    for (path, kind) in error_files("frame", ".toml", &["parse", "title-twice"]) {
        let got = match Checks::parse(&read(&path)).unwrap_err() {
            ChecksError::TooLarge => "too-large",
            ChecksError::Parse(_) => "parse",
            ChecksError::TitleTwice { .. } => "title-twice",
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

#[test]
fn the_review_fixture_reads() {
    let text = read(&fixtures("review").join("ok.json"));
    let r = Review::parse(&text).unwrap().unwrap();
    let tracks = r.page("tracks.md").unwrap();
    assert_eq!((tracks.lines, tracks.read, tracks.stale), (120, 98, 3));
    assert_eq!(tracks.reviewed.as_deref(), Some("2026-11-26"));
    let sections: Vec<(Option<&str>, u32, State)> = tracks
        .sections
        .iter()
        .map(|s| (s.id.as_deref(), s.line, s.state))
        .collect();
    assert_eq!(
        sections,
        [
            (None, 1, State::Read),
            (Some("items-and-tracks"), 12, State::Partial),
            (Some("tape-format"), 40, State::Stale),
            (Some("open-questions"), 90, State::Unread),
        ]
    );
    assert_eq!(r.page("guide/new.md").unwrap().reviewed, None);
    let written =
        serde_json::json!({"format": 1, "pages": serde_json::to_value(&r.pages).unwrap()});
    let snapshot: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(written, snapshot, "the layout differs from the snapshot");
}

#[test]
fn a_review_file_of_another_format_is_skipped() {
    let text = read(&fixtures("review").join("other-format.json"));
    assert_eq!(Review::parse(&text).unwrap(), None);
}

#[test]
fn every_review_error_fixture_fails_with_its_kind() {
    let kinds = ["parse", "page", "counts", "date", "runs", "section"];
    for (path, kind) in error_files("review", ".json", &kinds) {
        let got = match Review::parse(&read(&path)).unwrap_err() {
            ReviewError::TooLarge => "too-large",
            ReviewError::Parse(_) => "parse",
            ReviewError::Page { .. } => "page",
            ReviewError::Counts { .. } => "counts",
            ReviewError::Date { .. } => "date",
            ReviewError::Runs { .. } => "runs",
            ReviewError::Section { .. } => "section",
        };
        assert_eq!(got, kind, "{}", path.display());
    }
}

#[test]
fn the_code_index_snapshot_holds_every_field_and_kind() {
    let text = read(&fixtures("code_index.json"));
    let index: Index = serde_json::from_str(&text).unwrap();
    assert_eq!(index.format, FORMAT);
    assert_eq!(index.sources["lib"].items[0].path, "lib::Chunk");
    let written: serde_json::Value = serde_json::to_value(&index).unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(written, snapshot, "the layout differs from the snapshot");
    let index = index.book;
    for kind in [
        Kind::Fn,
        Kind::Struct,
        Kind::Union,
        Kind::Field,
        Kind::Enum,
        Kind::Variant,
        Kind::Trait,
        Kind::Type,
        Kind::Const,
        Kind::Static,
        Kind::Macro,
    ] {
        assert!(
            index.items.iter().any(|i| i.kind == kind),
            "no item of {kind:?}"
        );
        assert_eq!(serde_json::to_value(kind).unwrap(), kind.name());
    }
    assert!(index.items.iter().any(|i| i.cfg.is_some()));
    assert!(index.items.iter().any(|i| i.reexports.is_some()));
    assert!(index.files.iter().any(|f| f.problem.is_some()));
    assert!(index.files.iter().any(|f| !f.sections.is_empty()));
}

#[test]
fn a_reader_ignores_fields_it_does_not_know() {
    let index: Index = serde_json::from_str(
        r#"{"format": 3, "book": {"commit": "c", "blob": "b", "items": [], "files": [], "more": 2}, "later": 1}"#,
    )
    .unwrap();
    assert_eq!(index.book.crates.len(), 0);
    assert!(index.sources.is_empty());
}

#[test]
fn a_zensical_toml_yields_the_settings() {
    let book: toml::Table = r#"
[project.markdown_extensions]
abbr = {}
"vhrd_zensical.code_refs" = { crates = ["tape"], on_crates_io = ["tape-core"] }
"#
    .parse()
    .unwrap();
    let ext = book["project"]["markdown_extensions"].as_table().unwrap();
    let s = Settings::from_toml(ext).unwrap();
    let c = s.code_refs.unwrap();
    assert_eq!(c.on_crates_io, ["tape-core"]);
    assert!(ext.contains_key(CODE_REFS_EXTENSION));
}

mod svg_geometry {
    use super::{fixtures, read};
    use std::fmt::Write;
    use vz_core::svg_geometry::{self, TextMetrics};

    /// Half a size per character; the code font 0.6, bold 1.2 times wider
    struct Fixed;

    impl TextMetrics for Fixed {
        fn advance(&self, text: &str, font_px: f64, bold: bool, mono: bool) -> f64 {
            let per = if mono { 0.6 } else { 0.5 };
            let chars = f64::from(u32::try_from(text.chars().count()).expect("a short text"));
            chars * font_px * per * if bold { 1.2 } else { 1.0 }
        }
    }

    /// A reading as lines: the view box, each item with its box, each unmeasured element
    pub(super) fn dump(text: &str) -> String {
        let geometry = match svg_geometry::read(text, &Fixed) {
            Ok(g) => g,
            Err(e) => return format!("error {e}\n"),
        };
        let mut out = String::new();
        if let Some(v) = geometry.view_box {
            writeln!(out, "view {:.2} {:.2} {:.2} {:.2}", v.x0, v.y0, v.x1, v.y1)
                .expect("a String takes writes");
        }
        for item in &geometry.items {
            let b = item.bounds;
            write!(
                out,
                "{} {:?} {:.2} {:.2} {:.2} {:.2}",
                item.line, item.shape, b.x0, b.y0, b.x1, b.y1
            )
            .expect("a String takes writes");
            if let Some(t) = &item.text {
                write!(
                    out,
                    " {:?} px {:.2}{}{}",
                    t.content,
                    t.font_px,
                    if t.bold { " bold" } else { "" },
                    if t.mono { " mono" } else { "" }
                )
                .expect("a String takes writes");
            }
            out.push('\n');
        }
        for u in &geometry.unmeasured {
            writeln!(out, "{} unmeasured {}: {}", u.line, u.element, u.why)
                .expect("a String takes writes");
        }
        out
    }

    #[test]
    fn every_geometry_fixture_reads_as_its_expected_dump() {
        let dir = fixtures("geometry");
        let mut count = 0;
        for entry in std::fs::read_dir(&dir).expect("the fixtures folder is there") {
            let path = entry.expect("an entry").path();
            if path.extension().is_some_and(|e| e == "svg") {
                let expected = read(&path.with_extension("txt"));
                assert_eq!(dump(&read(&path)), expected, "{}", path.display());
                count += 1;
            }
        }
        assert!(count >= 8, "{count} geometry fixtures");
    }
}
