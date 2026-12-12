//! The terminal recordings extension's logic: a page's recording blocks written as figures, over
//! `vz_refs::casts`. The extension keeps only the Python-Markdown preprocessor.

use crate::refs::RefError;
use pyo3::prelude::*;
use std::path::Path;

pyo3::create_exception!(
    _vz,
    CastError,
    RefError,
    "A recording block that does not read, or a recording or transcript that is missing or unfit"
);

/// A page's lines with each recording block written as its figure; files are named from the current folder, the
/// project root. `page` is the page's path under `docs` and `url` its URL from the site's root, when known.
#[pyfunction]
#[pyo3(signature = (lines, docs, page, url = None))]
fn expand_casts(
    lines: Vec<String>,
    docs: &str,
    page: &str,
    url: Option<&str>,
) -> PyResult<Vec<String>> {
    vz_refs::casts::expand(lines, Path::new("."), docs, page, url)
        .map_err(|e| CastError::new_err(e.to_string()))
}

/// A page's HTML with the terminal escapes in its code blocks written as styled spans; `page` names the page in
/// the error
#[pyfunction]
fn render_ansi(html: String, page: &str) -> PyResult<String> {
    match vz_refs::ansi::html(&html) {
        Ok(Some(out)) => Ok(out),
        Ok(None) => Ok(html),
        Err(e) => Err(CastError::new_err(format!("{page}: {e}"))),
    }
}

/// Adds the functions and their exception to the module
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("CastError", m.py().get_type::<CastError>())?;
    m.add_function(wrap_pyfunction!(expand_casts, m)?)?;
    m.add_function(wrap_pyfunction!(render_ansi, m)?)
}
