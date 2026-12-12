//! The numbers extension's logic: the book's numbered figures, tables and recordings, over `vz_refs::numbers`.
//! The extension keeps only the Python-Markdown preprocessor and the reference pattern.

use crate::refs::RefError;
use pyo3::prelude::*;
use std::path::Path;
use vz_core::numbers::Kind;
use vz_refs::numbers::{BookNumbers as Book, NumberRef};

pyo3::create_exception!(
    _vz,
    NumberError,
    RefError,
    "A numbered item not fit to number, a label two items carry, or a reference to a label no item carries"
);

/// A book's numbered items, read from its configuration file `config` (`zensical.toml`) and the pages of its nav;
/// files are named from the current folder, the project root
#[pyclass(frozen, module = "vhrd_zensical._vz")]
pub(crate) struct BookNumbers(Book);

/// What a reference shows and where it links
#[pyclass(frozen, module = "vhrd_zensical._vz")]
pub(crate) struct Numbered(NumberRef);

#[pymethods]
impl Numbered {
    /// The item's name and number: `Figure 2.14`
    #[getter]
    fn text(&self) -> &str {
        &self.0.text
    }

    /// The item, linked from the referring page's Markdown
    #[getter]
    fn href(&self) -> &str {
        &self.0.href
    }
}

#[pymethods]
impl BookNumbers {
    #[new]
    fn new(config: &str) -> PyResult<Self> {
        Book::read(Path::new("."), config)
            .map(Self)
            .map_err(|e| NumberError::new_err(e.to_string()))
    }

    /// Whether the configuration and every page are as they were read
    fn fresh(&self) -> bool {
        self.0.fresh()
    }

    /// The rendered lines of `page`, its path under the docs folder, with each numbered item's number at the start
    /// of its caption; `NumberError` when an item is not fit to number
    fn expand(&self, lines: Vec<String>, page: &str) -> PyResult<Vec<String>> {
        self.0
            .expand(lines, page)
            .map_err(|e| NumberError::new_err(e.to_string()))
    }

    /// What the reference to `label` on `page` shows and where it links; `NumberError` when no item carries it
    #[pyo3(signature = (label, page = None))]
    fn find(&self, label: &str, page: Option<&str>) -> PyResult<Numbered> {
        self.0
            .find(label, page)
            .map(Numbered)
            .map_err(|e| NumberError::new_err(e.to_string()))
    }
}

/// Adds the classes, the label kinds' prefixes and the exception to the module
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("NumberError", m.py().get_type::<NumberError>())?;
    m.add("LABEL_KINDS", Kind::ALL.map(Kind::prefix).to_vec())?;
    m.add("NUMBER_REF_CLASS", vz_refs::numbers::REFERENCE_CLASS)?;
    m.add_class::<BookNumbers>()?;
    m.add_class::<Numbered>()
}
