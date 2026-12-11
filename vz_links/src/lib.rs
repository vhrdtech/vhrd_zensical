//! A built book's links checked: what `vz check --links` runs.
//!
//! - [`html`]: one page's anchors and links, from a tag scanner.
//! - [`site`]: every internal link, image and `#anchor` of a built site resolved against its files, root-absolute
//!   addresses against the path `site_url` serves the site under.
//! - [`external`]: outside `http` and `https` links tried, with retries and a cache of the ones that answered.

pub mod external;
pub mod html;
pub mod site;
