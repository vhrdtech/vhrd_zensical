//! The comments extension's logic (COMMENT-1): `extra.vz_comments` read, each block's source file and line, and
//! the settings the page's script reads, over `vz_refs::comments`. The extension keeps only the walk over
//! Python-Markdown's tree.

use crate::refs::RefError;
use pyo3::prelude::*;
use std::path::{Path, PathBuf};
use vz_core::comments::Comments;

pyo3::create_exception!(
    _vz,
    CommentsError,
    RefError,
    "An extra.vz_comments setting that cannot be used"
);

/// The JSON text the page carries in `data-vz-comments`: `setting` is `extra.vz_comments` as JSON (`None` when the
/// book sets none), `repo_url` and `edit_uri` as Zensical resolved them; `None` when there is nothing to offer
///
/// `site_url` and `site_name` name the book, `url` is the page's address from the book's, `page` its file in
/// `docs_dir`.
#[pyfunction]
#[pyo3(signature = (setting, repo_url, edit_uri, docs_dir, page, url, site_url = None, site_name = None))]
#[expect(
    clippy::too_many_arguments,
    reason = "a flat call from Python, one argument per setting Zensical resolved"
)]
fn comments_settings(
    setting: Option<&str>,
    repo_url: Option<&str>,
    edit_uri: Option<&str>,
    docs_dir: &str,
    page: &str,
    url: &str,
    site_url: Option<&str>,
    site_name: Option<&str>,
) -> PyResult<Option<String>> {
    let comments = setting
        .map(Comments::from_json_text)
        .transpose()
        .map_err(|e| CommentsError::new_err(e.to_string()))?;
    let edit = repo_url
        .zip(edit_uri)
        .and_then(|(r, e)| vz_refs::comments::edit_root(r, e, docs_dir));
    let file = vz_refs::comments::page_path(docs_dir, page);
    let page = vz_refs::comments::Page {
        site: site_url,
        book: site_name,
        url,
        file: &file,
    };
    Ok(vz_refs::comments::page_settings(
        comments.as_ref(),
        edit.as_deref(),
        page,
    ))
}

/// The `path:line` mark of each of the `count` top-level blocks the page at `page` (relative to `docs_dir`)
/// renders to, its snippets included from `bases`; `None` when its Markdown does not split into `count` blocks
#[pyfunction]
#[expect(
    clippy::needless_pass_by_value,
    reason = "pyo3 extracts a Python list as an owned Vec"
)]
fn block_sources(
    root: &str,
    bases: Vec<String>,
    docs_dir: &str,
    page: &str,
    count: usize,
) -> Option<Vec<String>> {
    let bases: Vec<PathBuf> = bases.iter().map(PathBuf::from).collect();
    let disk = vz_refs::comments::Disk::new(Path::new(root), &bases).ok()?;
    let page = vz_refs::comments::page_path(docs_dir, page);
    let sources = disk.page_sources(&page, count)?;
    Some(
        sources
            .iter()
            .map(vz_refs::comments::Source::mark)
            .collect(),
    )
}

/// Adds the comments functions and their error to the module
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("CommentsError", m.py().get_type::<CommentsError>())?;
    m.add_function(wrap_pyfunction!(comments_settings, m)?)?;
    m.add_function(wrap_pyfunction!(block_sources, m)?)?;
    m.add("COMMENTS_KEY", vz_core::comments::KEY)
}
