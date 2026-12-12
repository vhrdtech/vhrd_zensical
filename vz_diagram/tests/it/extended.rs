//! Boards that are no open source, read through settings and skipped without them: `VZ_DIAGRAMS` names a folder of
//! `*.diagram.toml` files, each beside the snapshot its `board` names; every view of each must keep the layout
//! rules. With `VZ_DIAGRAMS_OUT` the figures are written there, `NAME.VIEW.svg`, to look at.

use std::path::{Path, PathBuf};
use vz_core::board::diagram::{Diagram, Lists};
use vz_core::board::snapshot::Snapshot;
use vz_core::font_metrics::BookFont;
use vz_diagram::{Figure, render};

fn diagrams(folder: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
        .map(|e| e.expect("a folder entry").path())
        .filter(|p| p.to_string_lossy().ends_with(".diagram.toml"))
        .collect();
    out.sort();
    out
}

/// The default view and every named one of a diagram file, drawn
fn figures(path: &Path) -> Vec<(String, Figure)> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let diagram = Diagram::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let board = path.with_file_name(&diagram.board);
    let snapshot = Snapshot::parse(
        &std::fs::read_to_string(&board).unwrap_or_else(|e| panic!("{}: {e}", board.display())),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", board.display()));
    let views = std::iter::once(None).chain(diagram.views.keys().map(|v| Some(v.as_str())));
    views
        .map(|view| {
            let selection = diagram
                .select(&snapshot, view, &Lists::default())
                .unwrap_or_else(|e| panic!("{} view {view:?}: {e}", path.display()));
            let figure = render(
                &snapshot,
                &diagram,
                &selection,
                &BookFont::new(None),
                "The board",
            )
            .unwrap_or_else(|e| panic!("{} view {view:?}: {e}", path.display()));
            (view.unwrap_or("default").to_owned(), figure)
        })
        .collect()
}

#[test]
#[expect(
    clippy::print_stderr,
    reason = "a skipped test says so where the test run shows it"
)]
fn every_view_of_the_extended_boards_keeps_the_layout_rules() {
    let Some(folder) = std::env::var_os("VZ_DIAGRAMS").map(PathBuf::from) else {
        eprintln!(
            "note: skipped: VZ_DIAGRAMS unset (diagrams of boards kept outside this repository)"
        );
        return;
    };
    let out = std::env::var_os("VZ_DIAGRAMS_OUT").map(PathBuf::from);
    let found = diagrams(&folder);
    assert!(!found.is_empty(), "{}: no *.diagram.toml", folder.display());
    let mut faults = Vec::new();
    for path in found {
        let name = path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .replace(".diagram.toml", "");
        for (view, figure) in figures(&path) {
            if let Some(out) = &out {
                std::fs::write(out.join(format!("{name}.{view}.svg")), &figure.svg).unwrap();
            }
            faults.extend(
                crate::book_rules(&figure.svg)
                    .into_iter()
                    .map(|f| format!("{name} {view}: {f}")),
            );
            faults.extend(
                figure
                    .faults
                    .iter()
                    .map(|f| format!("{name} {view}: {}: {}", f.rule, f.what)),
            );
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
