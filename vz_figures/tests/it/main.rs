//! The seeded-fault fixtures (`tests/fixtures`): each `err-RULE.svg` holds one fault only RULE finds.

use std::path::{Path, PathBuf};
use vz_core::font_metrics::BookFont;
use vz_core::svg_geometry;
use vz_figures::{Rule, check};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// The findings of a fixture, measured in the book's default font: rule, names and detail
fn found(name: &str) -> Vec<(Rule, String)> {
    let text = std::fs::read_to_string(fixture(name)).expect("a fixture is readable text");
    let geometry = svg_geometry::read(&text, &BookFont::new(None)).expect("a fixture reads");
    assert_eq!(geometry.unmeasured, [], "{name}: every element is measured");
    check(&geometry)
        .expect("a fixture has few items")
        .into_iter()
        .map(|f| (f.rule, format!("{}: {}", f.key(), f.detail)))
        .collect()
}

#[test]
fn the_clean_figure_has_no_finding() {
    assert_eq!(found("ok.svg"), []);
}

#[test]
fn each_seeded_fault_is_found_once_by_its_rule_alone() {
    for rule in Rule::ALL {
        let name = format!("err-{rule}.svg");
        let got = found(&name);
        assert_eq!(got.len(), 1, "{name}: {got:#?}");
        assert_eq!(got[0].0, rule, "{name}: {got:#?}");
    }
}

#[test]
fn every_fixture_is_a_rule_or_the_clean_one() {
    let mut names: Vec<String> = std::fs::read_dir(fixture(""))
        .expect("the fixtures folder is there")
        .map(|e| {
            e.expect("an entry is readable")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|n| Path::new(n).extension().is_some_and(|e| e == "svg"))
        .collect();
    names.sort();
    let mut want: Vec<String> = Rule::ALL.iter().map(|r| format!("err-{r}.svg")).collect();
    want.push("ok.svg".to_owned());
    want.sort();
    assert_eq!(names, want);
}
