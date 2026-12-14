# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.12.1] - 2026-12-14

### Fixed

- A recording waits for the player's stylesheet, so after instant navigation its screen fits the figure (CAST-3).
- A transcript's lines start at its left edge, no longer centred one by one (CAST-4).

## [0.12.0] - 2026-12-14

### Added

- `vz check` fails a text closer than 3 px beside, or 1 px above or below, a shape (FRAME-13).
- `vz check` fails a label off the centre of its box or of the gap between two shapes (FRAME-14).
- `vz check` fails captions of parts in one row whose baselines differ (FRAME-15).

### Fixed

- A recording on a page reached by instant navigation plays styled, not as a lone cursor (CAST-3).

## [0.11.0] - 2026-12-13

### Added

- The `vhrd_zensical.boards` extension shows `/// board` blocks as figures; `vz check` draws them and checks their layout (BOARD-4).

## [0.10.0] - 2026-12-13

### Added

- Board diagram formats in `vz_core::board`: snapshot, diagram file, `/// board` page block with a `fig:` label, view selection (BOARD-1).
- `vz_diagram` draws a board view as a stylized SVG with show, hide, dim and highlight (BOARD-3).
- A diagram's `turn` lays the board on its side in figures (BOARD-3).
- A diagram element's `shape` draws its part as a box, shell, pad row, LED or button (BOARD-3).
- A figure's leader runs 64 px at most, else its caption sits beside the part; `leader-long` flags one (BOARD-3).
- A button is drawn from its outline; only an element's `shape = "button"` draws it round (BOARD-3).
- A diagram element's `colour` fills its part, as an LED's light; `vz-figures.css` gains `red` (BOARD-3).
- Board snapshots keep a footprint's body outline: its `Body.F`/`Body.B` drawing first, else fab, else courtyard (BOARD-2).
- A body outline leaves out notches and pin teeth under 0.5 mm; steps stay (BOARD-2).
- `vz board pull` writes a board snapshot from a KiCad 8, 9 or 10 board; `--check` compares its hash (BOARD-2).
- `Snapshot::to_toml` writes a board snapshot in one canonical layout; snapshot lengths count from the board's place origin (BOARD-1).
- `vz_core::svg_geometry` reads the box of each shape and text of an SVG; what it cannot measure is listed (FRAME-5).
- Advance tables of IBM Plex, Inter and Roboto measure figure text; `theme.font.text` picks one; `vz font-tables` (FRAME-6).
- `vz check` fails a figure whose texts overlap or sit side by side closer than 1 px (FRAME-7).
- `vz check` fails a figure where a stroked line or a shape's edge runs through a text (FRAME-8).
- `vz check` fails a figure with an item past its `viewBox` (FRAME-9).
- `vz check` fails like items of a figure 1 to 4 px off one row or column (FRAME-10).
- `vz check` fails a text within 3 px of its box's side or 1 px of top or bottom (FRAME-11).
- `vz check` fails a caption's leader over 64 px, near another leader, or over a part (FRAME-12).
- `[figure_layout_waivers]` in `book_checks.toml` keeps a layout finding by its fingerprint; unused waivers fail (FRAME-7).

### Changed

- Building the kit needs Rust 1.92 (was 1.91), as better_erc's board reader does (BOARD-2).
- A usage error for a missing argument or subcommand lists the choices with their help texts (PKG-1).

## [0.9.0] - 2026-12-12

### Added

- Each command of a multi-command `console` block or transcript has a copy button; list `vz-copy.css` and `.js` (THEME-7).
- A transcript's ANSI colours show in its `console` block, in the player's light and dark palette (CAST-2).
- The build and `vz check` fail a transcript with an escape a page cannot show (CAST-2).
- Extension `vhrd_zensical.numbers`: labelled figures, tables and recordings numbered per nav section in their captions (REFS-12).
- `[[fig:NAME]]` shows a numbered item's number linked to it; an unknown label fails build and `vz check` (REFS-12).
- `/// cast` blocks take `label: cast:NAME`, the recording's id for numbering (REFS-12).

### Changed

- `vz-casts.css` names its terminal palette `--vz-ansi-N` (was `--vz-cast-N`) (CAST-2).

### Fixed

- A playing recording takes the new colours when the reader switches between light and dark (CAST-2).

## [0.8.0] - 2026-12-11

### Added

- `vz check --links` fails a built site's broken internal link or anchor; `--external` tries outside links (FRAME-3).
- `vz check` fails a feature whose stylesheet or script `extra_css` or `extra_javascript` does not list (PKG-5).
- `extra.vz_social`: `vz prep` writes Open Graph and Twitter card tags with a site image; `vz check` checks it (SOCIAL-1).
- `/// cast` blocks: a terminal recording plays in place of its transcript, via self-hosted asciinema-player (CAST-1).
- `vz check` fails a missing or unfit recording or transcript a page names (CAST-1).
- The copy button on a `console` block with prompts copies only its commands, continuation lines included (LEX-1).
- Extension `vhrd_zensical.comments` marks each block with its source file and line, includes too (COMMENT-1).
- `extra.vz_comments` names a GitHub repository or Discourse forum for readers' comments; `vz check` checks it (COMMENT-1).
- Selected text offers Comment, collected in a review sent as one prefilled issue or topic, and Suggest a change (COMMENT-1).

### Fixed

- A glossary term has its card at its first use in a section; later uses there are plain text (REFS-10).
- Glossary term and chapter links resolve on a book served under a path (REFS-1).
- `vz_social` no longer overwrites a book's own `main.html`: tags go to a partial, `vz check` names the include (SOCIAL-1).
- Recordings: the player gets the page's code font, so a wide recording's right edge is no longer clipped (CAST-1).

## [0.7.0] - 2026-12-09

### Added

- Pygments lexer `vz-help` for a command's `--help` text in clap's layout (LEX-3).
- Search highlight: Esc or a button clears marks and `?h=`; `vz prep` writes `vz-search-clear.js` and `.css` (THEME-2).

## [0.6.0] - 2026-12-09

### Added

- `extra.vz_home_link`: `vz prep` links the book name to the home page in the header and the open menu (THEME-1).

## [0.5.0] - 2026-11-29

### Added

- `vz-figures.css`: classes and light and dark tokens for inlined SVG figures; `vz prep` and `vz assets` write it (FRAME-2).
- `vz check` fails figures shown as images, with literal colours or fonts, or unlabelled; `[figure_waivers]` and `logos` exempt (FRAME-2).

### Changed

- `frame::check` reads pages and figures through the `Files` trait; `Page::copied` is now `Page::unpinned` (FRAME-2).
- `vz check`: copies of a `pinned` source may no longer hold fewer fences than waived (FRAME-1).

## [0.4.0] - 2026-11-26

### Added

- `vhrd_zensical.review`: a read badge beside the table of contents and per-block review marks toggled with `r` (REVIEW-1).

### Changed

- Code comments in `vz-code.css` keep their muted colour and lose the italic (REFS-5).

### Fixed

- `vz-rust` colours calls, upper-case types and constants; struct literal values and `true` are no longer types (LEX-2).

## [0.3.1] - 2026-11-25

### Added

- `vz check`: a book's nav level order, page levels, duplicate pages, bare `rust` fences, stale generated files (FRAME-1).

## [0.3.0] - 2026-11-25

### Added

- Code links on pages copied from other repositories resolve against those repositories, named in a sources file (REFS-9).

### Changed

- **Breaking:** the code index is format 3: the book's workspace under `book`, each source's under `sources` (REFS-9).
- Ambiguity and unknown-file errors name where they looked: `the book's crates`, `the book's repository` (REFS-9).

## [0.2.1] - 2026-11-24

### Fixed

- A code span of 2+ backticks no longer crashes the build on Markdown 3.7-3.10 (REFS-1).

## [0.2.0] - 2026-11-24

### Added

- `release.yml`: on a tag, builds abi3 wheels and an sdist, checks them, publishes to GitHub and PyPI (PKG-3).

### Changed

- The extensions' logic moved into Rust behind `vhrd_zensical._vz`; Python keeps only the Markdown and Pygments adapters (REFS-8).
- `vz refs` reads the glossary bounded, through the same loader as the extension (REFS-8).

### Fixed

- A code link naming an item's whole path resolves to it, so every form an ambiguity error suggests works (REFS-8).

## [0.1.0] - 2026-11-24

### Added

- Python package `vhrd-zensical` carrying the `vz` command as a console script, one version (PKG-1).
- `vz` with `--version`, `--color` and shell completion; commands register themselves (PKG-1).
- `vz_core`: glossary.toml parser, moved from spirit_level sl_book_refs; forms are never blank (REFS-3).
- `docs/abbreviations.toml`: abbreviations with long forms, replacing spirit_level.toml's `long-forms` table (REFS-3).
- Extension ids `vhrd_zensical.glossary`, `.code_refs`, `.abbreviations`; `on_crates_io` is a code_refs setting (REFS-3).
- Code index types with `FORMAT` 2, the stamp's markers and default paths, shared format fixtures (REFS-3).
- `vz_refs`: code index of a workspace's public items and tracked text files, with its own cargo loader (REFS-4).
- Card assets `vz-refs.css`, `vz-refs.js` and code colours `vz-code.css`, renamed from spl's `spl-` classes (REFS-5).
- `just test-js`: the cards' script on a fake page under node, part of `just test` (REFS-5).
- `just package-check`: install from git at HEAD in a fresh uv cache, check `vz` and the import (PKG-2).
- Python package: glossary and code-link Markdown extensions with hover cards, moved from spirit_level's `spl_book_ext` (REFS-1, REFS-2).
- `vhrd_zensical.abbreviations`: reads `docs/abbreviations.toml` directly, replacing the JSON table spirit_level wrote (REFS-6).
- Pygments lexers `vz-console` and `vz-rust`, found through the package's entry points (LEX-1).
- `vz_core/tests/fixtures`: pytest reads the same glossary and abbreviations fixtures as the Rust parsers (REFS-3).
- `vz_stamp`: the footer build stamp and its age script, on `vz_core`'s markers and default paths (STAMP-1).
- `vz refs`: checks the glossary, writes the code index and the cards' stylesheet and script (REFS-1).
- `vz stamp`: writes the stamp partial under the theme's `custom_dir` and the age script (STAMP-1).
- `vz assets`: writes every card and code colour asset unconditionally (REFS-7).
- `vz prep`: writes everything a book's `zensical.toml` settings ask for in one step (PKG-4).
- `vz build` and `vz serve`: `vz prep`, then Zensical, from the same environment (PKG-4).
- `vhrd-zensical[zensical]`: an extra pinning the kit's tested Zensical release, 0.1.2 (PKG-4).
