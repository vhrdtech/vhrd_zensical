# vz_diagram

Board diagrams drawn as figures: a board snapshot, its diagram file and a view (show, hide, dim, highlight) to a
stylized SVG drawn only with the classes of `vz-figures.css`: the outline and holes, and each part as a clean
shape at its true size and place. Labels sit just outside the board, measured with the book font's advance tables,
on short straight leaders that never cross, or on the board beside a part that no leader under 64 px reaches; the
renderer checks its own layout with `draw_check`.

`page` draws the `/// board` blocks of a page, for the build and for `vz check`: it loads each diagram file and its
snapshot through a function the caller passes, and writes the figure with its caption and label.

Layer `model`: depends on `vz_core`, `vz_figures` (the book's leader limits and rule names), `draw_check` and `libm`; no I/O.
