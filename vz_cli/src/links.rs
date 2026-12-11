//! `vz check --links`: the built site's links ([`vz_links`]), after the book's build.
//!
//! Every internal link, image and `#anchor` of the site in `site_dir` must resolve, a root-absolute address under
//! the path of `site_url`. With `--external`, every outside `http` and `https` address is fetched too: one that
//! answered within a week is remembered in [`CACHE`] and not fetched again; one whose server turns robots away is a
//! warning, not a problem.

use crate::book::Book;
use crate::written::{Did, Written};
use std::error::Error;
use vz_links::external::{self, Cache, Outcome};
use vz_links::site;

/// The outside links that answered, from the project root
pub(crate) const CACHE: &str = "target/vz/links.json";

/// What the link check found
pub(crate) struct Found {
    /// What was checked, for the report
    pub(crate) checked: Written,
    /// Each broken link, one line each
    pub(crate) problems: Vec<String>,
    /// Each outside address whose server turned the check away, one line each
    pub(crate) warnings: Vec<String>,
}

/// Checks the links of `book`'s built site; with `external`, at the time `now` since the Unix epoch, its outside
/// links too.
/// `progress(done, total)` follows the outside links fetched.
pub(crate) fn check(
    book: &Book,
    external: bool,
    now: std::time::Duration,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<Found, Box<dyn Error>> {
    let dir = book.root.join(&book.site_dir);
    let report = site::check(&dir, book.site_url.as_deref())?;
    let mut problems: Vec<String> = report.broken.iter().map(ToString::to_string).collect();
    let mut warnings = Vec::new();
    let mut what = format!("{} pages, {} internal links", report.pages, report.links);
    if external {
        let urls: Vec<String> = report.outside.keys().cloned().collect();
        let path = book.root.join(CACHE);
        let mut cache = Cache::read(&path)?;
        let settings = external::Settings::new(now);
        let outcomes = external::check(&urls, &mut cache, &settings, progress);
        cache.write(&path, &settings)?;
        for (url, outcome) in urls.iter().zip(&outcomes) {
            let places = &report.outside[url];
            if outcome.is_broken() {
                problems.extend(places.iter().map(|p| format!("{p}: {url}: {outcome}")));
            } else if let Outcome::Refused(_) = outcome {
                warnings.extend(places.iter().map(|p| format!("{p}: {url}: {outcome}")));
            }
        }
        what = format!("{what}, {} outside links", urls.len());
    }
    Ok(Found {
        checked: Written {
            did: Did::Checked,
            path: dir,
            what,
        },
        problems,
        warnings,
    })
}
