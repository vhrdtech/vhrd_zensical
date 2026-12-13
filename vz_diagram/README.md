# vz_diagram

Board diagrams drawn as figures: a board snapshot, its diagram file and a view (show, hide, dim, highlight) to a
stylized SVG drawn only with the classes of `vz-figures.css`: the outline and holes, and each part as a clean
shape at its true size and place. Labels sit just outside the board, measured with the book font's advance tables,
on short straight leaders that never cross, or on the board beside a part that no leader under 64 px reaches; the
renderer checks its own layout with `draw_check`.

Layer `model`: depends on `vz_core`, `vz_figures` (the book's leader limits), `draw_check` and `libm`; no I/O.
