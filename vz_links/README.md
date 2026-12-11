# vz_links

A built book's links checked: every internal link, image and `#anchor` of its HTML pages resolved against the
built site, a root-absolute address against the path `site_url` serves it under; with a cache and retries, the
outside links. `vz check --links` runs it.

Layer `model`: no workspace crate below it; `ureq` with rustls for the outside links.
