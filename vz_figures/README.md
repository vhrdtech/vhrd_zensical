# vz_figures

Layout rules of a book's figures, run by `vz check` on every inlined figure: text over text, a line or a shape's edge through a text, an item outside the `viewBox`, anchors, baselines or edges that just miss one row or column, a text too close to the edge of its box or of a shape beside it, a label off the centre of its box or of the gap between two shapes, captions of parts in one row on different baselines, and a caption's leader that runs over 64 px, within 8 px of another leader, or over or within 5 px of a part it does not end on.

The rules run on the geometry `vz_core::svg_geometry` reads, measured in the book's font, and on the generic geometry and sweeps of `draw_check`. `check` takes any geometry, so a renderer can check its own output; `check_book` runs them on a book's figures against the waivers of `book_checks.toml`.

Layer `model`: depends on `vz_core` and `draw_check`.
