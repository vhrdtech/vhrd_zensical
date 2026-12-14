# Features

Status: ✅ done · 🚧 in progress · 📋 planned · 🐛 bug. Ids are stable; never renumber or reuse.

## REFS - glossary, code links and cards

- ✅ `REFS-1` book-refs: glossary terms `[[term]]`, code links `` [`Item`] `` and file links in any Zensical book, each with a card; `vz refs` checks the glossary and writes the code index and the cards' files; an unknown name fails the build. Successor of spirit_level BOOK-7 book-refs.
- ✅ `REFS-2` code-card-links: a card's head links its lines on GitHub at the book's commit; crates in `on_crates_io` link to docs.rs. Successor of spirit_level DOCS-16 code-card-links.
- ✅ `REFS-3` book-formats: `vz_core` holds the formats the kit and spl's lints share: glossary.toml, docs/abbreviations.toml, the extensions' ids and settings (`ExtConfig`), the code index types with `FORMAT`, the stamp's markers; shared fixtures in `vz_core/tests/fixtures`.
- ✅ `REFS-4` code-index: `vz_refs` indexes a workspace's public items and git's text files; own cargo loader, no spirit_level. Matches spl 0.8.0's index of ww_tape and logring.
- ✅ `REFS-5` card-assets: the cards' `stylesheets/vz-refs.css` and `javascripts/vz-refs.js` (`vz-` classes, `data-vz-card`) and the code colours `stylesheets/vz-code.css`; node tests of the script.
- ✅ `REFS-6` abbreviations: the `vhrd_zensical.abbreviations` extension shows an abbreviation's long form on hover from `docs/abbreviations.toml`, parsed with `vz_core`'s format; the `abbr` extension must be on.
- ✅ `REFS-7` assets-command: `vz assets` writes the cards' stylesheet and script and the code colours unconditionally, for a book that does not turn on `vz refs`'s checks.
- ✅ `REFS-8` refs-in-rust: the extensions' logic is Rust (`vz_refs`, through `vhrd_zensical._vz`): file loading, name resolution and its errors, docs.rs addresses, doc-comment links, text bounding, cards. Python keeps the Python-Markdown and Pygments adapters.
- ✅ `REFS-9` copied-page-refs: a book's sources file (`vz_core::sources`, `sources` setting) lists repositories it copies pages from; `vz refs` indexes each at its commit; links on a copied page resolve there first, then the book's own.
- ✅ `REFS-10` term-once: a glossary term has its link and card at its first use under an h1 or h2; later uses there are plain text; a term in a heading never has one.
- ✅ `REFS-12` numbered-items: a `<figure>` labelled `fig:`, `tbl:` or `cast:` gets a number per top-level nav section (`Figure 2.14`) in its caption; `[[fig:NAME]]` shows it as a link; `vz check` and the build fail an unknown or repeated label.

## STAMP - build stamp

- ✅ `STAMP-1` book-stamp: the footer build stamp (crate version, git commit, build time) and the script that shows the build's age; `vz stamp`. Successor of spirit_level BOOK-3 book-stamp and BOOK-9 book-build-stamp.

## LEX - lexers

- ✅ `LEX-1` console-lexer: Pygments `vz-console` colours each command, subcommand and flag; `vz-rust` marks every macro call. Successor of spirit_level BOOK-8 console-lexer.
- ✅ `LEX-2` rust-name-kinds: `vz-rust` colours names by shape as GitHub does: calls, upper-case types and constants; a struct literal's values are not types.
- ✅ `LEX-3` help-lexer: Pygments `vz-help` colours a command's clap `--help`: the usage line, headings, flags, subcommands, placeholders, and `[env]`, `[default]` and `[possible values]` notes.

## FRAME - book frame

- ✅ `FRAME-1` frame-check: `vz check` checks the nav against `book_checks.toml`: ramp parts in level order, a level on every page, no page twice, bare `rust` fences within waived counts that only go down, no generated file left unincluded. Successor of wire_weaver's `ww-book check`.
- ✅ `FRAME-2` figure-check: `vz-figures.css` gives inlined SVG figures classes with light and dark tokens; `vz check` fails a figure a page shows as an image, with a literal colour or font, or inlined without a label, unless `[figure_waivers]` names it (a list that only shrinks); `logos` are exempt.
- ✅ `FRAME-3` link-check: `vz check --links` walks the built site and fails on every internal link, image and `#anchor` that does not resolve, a root-absolute one outside `site_url`'s path included, naming page, line and link; `--external` also fetches outside links (retried, cached a week in `target/vz/links.json`, never in the default run).
- ✅ `FRAME-5` svg-geometry: `vz_core::svg_geometry::read` returns a box for each `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path` and `text` of an SVG under `translate`, `scale` and `matrix`, and its `viewBox`; an element it cannot measure is listed with its line, never guessed.
- ✅ `FRAME-6` font-tables: `vz_core::font_metrics` measures figure text from committed advance tables of IBM Plex Sans, Inter and Roboto and IBM Plex Mono code, at weights 400 and 600; `theme.font.text` picks one (none: Inter), an unknown font takes the widest; `vz font-tables generate` rebuilds them from the OFL font files (`VZ_FONTS_DIR`), `show` names the pick.
- ✅ `FRAME-7` text-overlap: `vz check` fails a figure whose texts, measured in the book's font, lie over each other or side by side closer than 1 px; `[figure_layout_waivers]` keeps a finding by its fingerprint (figure, rule, items' names), a list that only shrinks, and so for FRAME-8 to FRAME-11.
- ✅ `FRAME-8` text-crossing: `vz check` fails a figure where a stroked line or a shape's edge runs through a text; a fill's edge inside a stroked frame that holds the text too is a segment, not a crossing.
- ✅ `FRAME-9` off-canvas: `vz check` fails a figure with an item past its `viewBox`, a curve measured by its outline, not its control points.
- ✅ `FRAME-10` near-miss: `vz check` fails two like items of a figure in one row or column whose anchors, baselines or edges are 1 to 4 px apart: neighbours within 120 px only, a plot's marks and lines left out.
- ✅ `FRAME-11` crowded: `vz check` fails a text closer than 3 px to a side or 1 px to the top or bottom of the innermost box it sits in.
- ✅ `FRAME-12` leaders: `vz check` fails a caption's leader (a straight or once-bent line from beside a caption in no box to a shape) longer than 64 px (`leader-long`), within 8 px of another without crossing (`leader-near`), or over or within 5 px of a part it does not end on (`leader-on-part`); `vz_diagram` lays out to the same limits.
- ✅ `FRAME-13` text-near-shape: `vz check` fails a text outside a shape closer than 3 px to its outline side by side, or 1 px above or below; lines and the box a text sits in are left to other rules.
- ✅ `FRAME-14` off-centre: `vz check` fails a text 1 px or more off centre: middle-anchored alone in a box of texts (up to 4 px), or in no box filling at least half the gap between two boxes or circles, unless its anchor lines up with an alike text's.
- ✅ `FRAME-15` caption-row: `vz check` fails captions (texts at most 24 px straight above or below a part, not a level wire or an arc) of parts in one row, set alike, whose baselines differ by 1 to under 24 px; their near miss is this rule's alone.

## THEME - theme overrides

- ✅ `THEME-1` home-link: with `extra.vz_home_link = true`, `vz prep` writes `partials/header.html` and `partials/nav.html` under the theme's `custom_dir`: the pinned Zensical's templates with the book name linked to the home page, in the header and in the open menu. A pytest compares the kit's copies with the installed `zensical_ui`.
- ✅ `THEME-2` search-clear: `vz-search-clear.js` and `.css` add a "clear highlight" button and the Esc key to a page opened from a search result: they remove the marks and `?h=` from the URL in one step. `vz prep` and `vz assets` write them.
- ✅ `THEME-7` command-copy: `vz-copy.js` and `.css` give each command of a `console` block with two or more commands, and of a cast's transcript, its own copy button: the command alone, continuation lines included, without prompt or output. `vz prep` and `vz assets` write them.

## SOCIAL - link previews

- ✅ `SOCIAL-1` link-previews: with `extra.vz_social`, `vz prep` writes `partials/vz-social.html` under the theme's `custom_dir`, and a marked `main.html` including it only when the book has none: Open Graph and Twitter card tags with the site image, absolute from `site_url`, `?v=` from the image's hash. `vz check` fails a missing `site_url`, a missing image or one not 1200 × 627 px, or a book's own `main.html` without the include. A pytest reads the tags of a built test book.

## REVIEW - proofread display

- ✅ `REVIEW-1` proofread-display: the `vhrd_zensical.review` extension reads glossator's book export (`vz_core::review`, format 1; another format or no file shows nothing); a badge `Read 82% · changed since` above the table of contents. Review marks per block, from the export's line runs (per section when the blocks do not line up), with the day on hover. The reader turns them on with the badge or the `r` key, kept in localStorage.

## CAST - terminal recordings

- ✅ `CAST-1` live-recordings: a `/// cast` block names an asciicast v2 recording and its transcript; the `vhrd_zensical.casts` extension shows the transcript as a `console` block, and `vz-casts.js` replaces it in view with the vendored asciinema-player 3.18.0 (wide screens, no reduced motion; autoplay, loop, 2 s idle limit), in the page's code colours, light and dark. `vz prep` and `vz assets` write the player; `vz check` fails a missing or unfit recording or transcript.
- ✅ `CAST-2` transcript-colours: a transcript's SGR escapes (16 colours, foreground and background; bold, faint, italic, underline, strike) show as styled spans in its `console` block, in the same light and dark palette the player gives the recording's; the casts extension does so for every code block of a page, snippets included. A playing recording starts again where it was when the reader switches between light and dark: the player reads its colours once, at its start. A 256-colour index past 15, a 24-bit colour, a cursor or erase sequence, a lone carriage return or an escape in a command line fails the build and `vz check`.
- ✅ `CAST-3` cast-after-instant-nav: a recording on a page that instant navigation loads plays with the player's stylesheet. The swapped head dropped it, and the player drew only its cursor; `vz-casts.js` adds it again when it is gone, and starts a player only once the stylesheet has loaded, so its screen fits the figure.
- ✅ `CAST-4` transcript-left: a transcript's lines start at its left edge. The theme centres a figure's content, and `vz-casts.css` reset only the caption, so each line of a transcript sat centred.

## COMMENT - comments and suggestions on a selection

- ✅ `COMMENT-1` selection-review: readers select text, then "Comment" adds it to a review kept in localStorage per book; the review's panel edits, removes, downloads and clears comments, and one Send opens a prefilled GitHub issue or Discourse topic with every comment (past 8000 characters the review goes to the clipboard); sending deletes nothing. "Suggest a change" opens the source file in the forge's editor. The `vhrd_zensical.comments` extension marks each block with its source file and line (includes name their own file); `extra.vz_comments` names the target; `vz check` fails a malformed one. Node tests and headless-Chromium tests.

## BOARD - board diagrams

- ✅ `BOARD-1` board-formats: `vz_core::board` reads a board snapshot (`*.board.toml`), a diagram file (`*.diagram.toml`) and the `/// board | NAME` page block, and selects what a view draws; valid and refused fixtures; `turn` lays a board on its side; an element's `shape` names how its part is drawn and its `colour` fills it; the default view draws the elements.
- ✅ `BOARD-2` board-pull: `vz board pull BOARD --to FILE` writes a board snapshot from a KiCad 8, 9 or 10 board (`vz_board`, through better_erc's reader): Edge.Cuts joined into loops, holes, footprints with their body's box and outline (a `Body.F`/`Body.B` layer, else fab, else courtyard), connector pads, Rooms and Blocks by layer name, lengths from the place origin, and notes on what it leaves out. `--check` compares the snapshot's hash with its board, or says the board is not there.
- ✅ `BOARD-3` board-render: `vz_diagram::render` draws a view of a board snapshot as an SVG of vz-figures.css classes only: faint outline with its holes, block tints, each part as a clean shape at its true size (its real outline, pads inside their body, an LED's body in its colour, a button round only when named, else a box), captions just outside on straight leaders that keep clear of other parts and leaders, never cross and run 64 px at most (on another side when the nearest is too tight, beside the part on the board when no side is near), a side with nothing selected left out, both sides side by side (the bottom seen from below), dim and highlight; it checks its own layout. Golden SVGs of synthetic boards and `VZ_DIAGRAMS`'s private boards keep its rules and `vz_figures`'s.
- ✅ `BOARD-4` board-block: the `vhrd_zensical.boards` extension shows a `/// board | NAME` block as an inline SVG figure of its view, with its caption and its `fig:` number; `vz check` draws the same blocks (`vz_diagram::page`), fails an unknown diagram, view or element and a part on a side not drawn, and runs the layout rules on each drawing, waivable by page, drawing, rule and items.

## PKG - package and command

- ✅ `PKG-1` one-wheel: the package `vhrd-zensical` carries the extension module `vhrd_zensical._vz` and the console script `vz` (`vz_cli`), one version; `vz` has `--version`, `--color`, completion and a self-registering command registry.
- ✅ `PKG-2` git-install-check: `just package-check` installs the package from git at HEAD in a fresh uv cache and checks `vz --version` and the import; CI runs it.
- 🚧 `PKG-3` pypi-wheels: prebuilt wheels on PyPI and GitHub releases, built by CI on a tag (`release.yml`), so a book needs no Rust toolchain. Open: the first tag run and the PyPI trusted publisher.
- ✅ `PKG-4` book-recipe: `vz prep` writes everything a book's settings ask for in one step; `vz build` and `vz serve` run it, then Zensical, from the same environment. The kit pins its tested Zensical as an extra, `vhrd-zensical[zensical]`, so a book's recipe pins one thing.
- ✅ `PKG-5` assets-listed: `vz check` fails a book that sets `vz_comments`, turns on the casts, comments or review extension, or the `search.highlight` theme feature, without listing the feature's stylesheet and script in `extra_css` and `extra_javascript`.
