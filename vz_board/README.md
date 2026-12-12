# vz_board

A board diagram's snapshot (`*.board.toml`) pulled from a KiCad 8, 9 or 10 board: the outline and cutouts, holes, footprints with their body boxes, connector pads, and the labelled polygons of the Rooms and Blocks layers. `vz board pull` runs it; `--check` compares a snapshot's hash with its board.

Layer `model`: depends on `vz_core` (the snapshot format) and on better_erc's `erc_kicad` and `erc_model` (the board reader), by git.
