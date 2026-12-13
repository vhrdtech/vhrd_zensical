//! The board diagram extension's logic: a page's board blocks drawn as figures, over `vz_diagram::page`. The
//! extension keeps only the Python-Markdown preprocessor.

use crate::refs::RefError;
use pyo3::prelude::*;
use std::path::Path;
use vz_core::font_metrics::BookFont;
use vz_diagram::page::Boards;

pyo3::create_exception!(
    _vz,
    BoardError,
    RefError,
    "A board block that does not read, or whose diagram, view or element is unknown or cannot be drawn"
);

/// A page's lines with each board block written as its figure, an SVG of the view; the diagram files are in
/// `folder`, named from the current folder, the project root. `page` is the page's path under the docs folder and
/// `text_font` the book's `theme.font.text`, which the labels are measured in.
#[pyfunction]
#[pyo3(signature = (lines, folder, page, text_font = None))]
fn board_svg(
    lines: Vec<String>,
    folder: &str,
    page: &str,
    text_font: Option<&str>,
) -> PyResult<Vec<String>> {
    let font = BookFont::new(text_font);
    let mut read = |path: &str| vz_refs::read::optional(Path::new(path));
    Boards::new(folder, &font, &mut read)
        .expand(lines, page)
        .map_err(|e| BoardError::new_err(e.to_string()))
}

/// Adds the function, its exception and the folder's default to the module
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("BoardError", m.py().get_type::<BoardError>())?;
    m.add("DEFAULT_BOARDS", vz_core::ext::DEFAULT_BOARDS)?;
    m.add_function(wrap_pyfunction!(board_svg, m)?)
}
