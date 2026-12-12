# vz_diagram

Board diagrams drawn as figures: a board snapshot, its diagram file and a view (show, hide, dim, highlight) to a
stylized SVG drawn only with the classes of `vz-figures.css`. Labels sit outside the board, measured with the book
font's advance tables, on orthogonal leaders that never cross; the renderer checks its own layout with
`draw_check`.

Layer `model`: depends on `vz_core`, `draw_check` and `libm`; no I/O.
