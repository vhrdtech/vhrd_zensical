# vhrd_zensical

[![spirit_level](.github/spl-badge.svg)](https://spl.vhrd.tech/tiers/small-workspace/)
[![CI](https://github.com/vhrdtech/vhrd_zensical/actions/workflows/ci.yml/badge.svg)](https://github.com/vhrdtech/vhrd_zensical/actions/workflows/ci.yml)

Zensical book kit: code cards, glossary, abbreviations, lexers, build stamp, frame check, proofread display.

One Python package, `vhrd-zensical`, carries the Markdown extensions and lexers and the `vz` command, built from the same Rust workspace. A book pins one version of the kit and gets all of them at that version.

## Use in a book

A release publishes prebuilt wheels to PyPI and the GitHub release (CPython 3.12+; Linux x86_64 and aarch64, glibc and musl; macOS x86_64 and arm64 in one universal2 wheel; Windows x86_64). A book pins the wheel, needs no Rust toolchain, and gets the Zensical release the kit is tested against with the `zensical` extra:

```just
kit := "vhrd-zensical[zensical]==0.1.0"

book:
    uv run --with "{{ kit }}" vz --version
```

The same pin works in a book's `pyproject.toml`: `dependencies = ["vhrd-zensical[zensical]==0.1.0"]`.

An unreleased commit still installs from git; the first `uv run` of a new commit builds the Rust part (about 1-2 minutes; needs a Rust toolchain), then uv caches it:

```just
kit := "vhrd-zensical @ git+https://github.com/vhrdtech/vhrd_zensical@<sha>"
```

Status of each part: [FEATURES.md](FEATURES.md).

## Pages copied from other repositories

A book that copies pages from other repositories' checkouts gets their code links resolved against those repositories. Its assembler writes a sources file at every build (not kept in git), and the code link extension names it:

```toml
[project.markdown_extensions]
"vhrd_zensical.code_refs" = { crates = ["wire_weaver"], sources = "target/vz/sources.toml" }
```

```toml
format = 1

[[source]]
name = "ww_stdlib"                                    # unique
root = "/home/u/.cache/ww_book/ww_stdlib"             # the checkout: git root and cargo workspace root; absolute or relative to the project root
repository = "https://github.com/vhrdtech/ww_stdlib"
commit = "0123456789abcdef0123456789abcdef01234567"   # full hash checked out at root
crates = ["ww_logic_analyzer"]                        # library names; empty or left out: every library
on_crates_io = ["ww_logic_analyzer"]                  # package names: their cards link to docs.rs
pages = ["std_library/ww_logic_analyzer.md"]          # the copies, relative to the docs folder
pinned = false                                        # true: the book pins commit (a Cargo.lock entry); default false
```

- `vz refs` (and `vz prep`) indexes each source's workspace at its commit, beside the book's own, into the one code index.
- A link on a copied page resolves against its source's crates and files first, then the book's own; its card links the source's repository at that commit.
- A name found in neither fails the build and names both places: `` [`Gone`]: no public item of ww_stdlib's or the book's crates has this name ``.
- An index written before the sources file changed fails until `vz prep` runs again; a listed page missing from the docs folder fails `vz refs`.
- The format's reference: `vz_core::sources`; its snapshot `vz_core/tests/fixtures/sources/ok.toml`. Readers ignore keys they do not know.

## The book's frame

`vz check` checks a book's nav and pages against `book_checks.toml` at the project root:

```toml
outside = ["Reference", "Articles"]  # top-level nav sections after the ramp; their pages may have any level

[[part]]                             # the reading ramp, in nav order
title = "Basic"                      # a top-level nav section
level = "basic"                      # the level of every page in it: basic, advanced or nomicon

logos = ["docs/assets/logo.svg"]     # SVGs pages show as drawn (logos, icons), from the project root

[bare_fences]                        # pages still holding bare `rust` fences, under the docs folder
"guide/old.md" = 3                   # how many it may hold; the count may only go down

[figure_waivers]                     # figures still drawn the old way, from the project root
"docs/assets/old.svg" = "redrawn by task 12"  # why; a figure that passes drops its line
```

It fails:

- a ramp that steps down a level when the reader clicks next, or a page in a part of another level;
- a top-level section that is neither a part nor a shelf in `outside`, or a part after a shelf;
- a page without `level:` in its front matter, a page listed twice, a page not in the docs folder;
- a `rust` fence that is not an include of a compiled source (`--8<-- "path:section"`), beyond the page's waived count; a Nomicon page may also show a sketch, marked `title="sketch: ..."`;
- a waived count higher than the page's bare fences, so counts only go down; a page copied from a source the book does not pin (`pinned = false`) may hold fewer;
- a file under `<docs>/generated/` that no page includes;
- a figure that does not follow the page's scheme (below), unless waived; a waived figure that passes, or that no page shows, fails too, so the list only shrinks. A figure only pages copied from an unpinned source show may pass while waived.

Pages are read from the docs folder: a book that copies pages assembles them before `vz check`. The format's reference: `vz_core::frame`.

### Links

`vz check --links` also walks the built site (`site_dir`) and fails on every internal link, image, script and `#anchor` that does not resolve, one line each with its page, line and link:

```text
problem basic/power/index.html:4: /glossary/#term-plug: root-absolute, outside the path `/portwright/` the site is served under
```

- A folder resolves to its `index.html`; an address under `site_url` counts as internal; a root-absolute link must be under `site_url`'s path, so a book served at `https://org.github.io/book/` fails `/glossary/`.
- `--external` also fetches every outside `http` and `https` link: up to 3 tries, a `Retry-After` kept, 2 at a time per host. A link that answered is kept in `target/vz/links.json` for a week and not fetched again. A 404, a 5xx after the last try or no answer fails; a 401, 403, 429 or 999 (a server that turns robots away) is a warning.
- Run it after the build, in the book's CI too; `--external` is slow and depends on other sites, so keep it out of the default run:

```just
book-check:
    uv run --with "{{ kit }}" vz build --name book -- --strict
    uv run --with "{{ kit }}" vz check --links
```

### Figures

A figure is an SVG a page shows. It follows the page's light or dark scheme and font when it is inlined and its elements carry classes, never colours or fonts:

```html
<figure class="vz-figure" markdown="0">
--8<-- "docs/figures/call_path.svg"
<figcaption>What the reader should take from it.</figcaption>
</figure>
```

```xml
<svg class="vz-svg" viewBox="0 0 680 200" width="680" height="200" role="img" aria-label="What it shows, in one sentence" xmlns="http://www.w3.org/2000/svg">
  <rect x="20.5" y="20" width="180" height="60" rx="4" class="tint-blue"/>
  <text x="110" y="54" text-anchor="middle" class="strong">the host</text>
  <path d="M202 50 H250" class="line"/>
</svg>
```

- `vz-figures.css` (`vz prep` and `vz assets` write it; the book lists it in `extra_css`) gives the classes their colours, one set for light and one for dark, and the page's fonts: text `small`, `strong`, `mono`, `soft`; lines `line`, `thin`, `dash`, `accent-line`, with `head` for arrowheads; fills `faint`, `hatch`, `hollow`, `ink`; the colours `blue`, `green`, `purple`, `amber`, `teal`, `red`, `accent` as fills, strokes (`path.blue`) and text, and `tint-<colour>` behind text.
- The accent follows the theme's accent colour. A book sets its own in its stylesheet: `:root { --vz-fig-accent-light: #c8141c; --vz-fig-accent-dark: #f24c44; }`.
- `vz check` fails, for every SVG a page shows by an include (`--8<--`), a Markdown image or an `<img>`, other than the `logos`:
  - an SVG shown as an image instead of inlined;
  - a literal colour: a `fill`, `stroke`, `stop-color` (or another colour property) other than `none`, `currentColor`, `inherit`, `url(...)` or `var(...)`, as an attribute, in a `style` attribute or in a `<style>` element;
  - a font: a `font-family` attribute, or `font-family` or `font` in a style;
  - an inlined SVG without an `aria-label` on its `<svg>`, or a `<title>` and a `<desc>` inside it.
- A golden test that draws a figure writes the same classes; the kit's check reads its output like any other figure.

### Numbered figures, tables and recordings

A figure, table or recording with a label gets a number, shown at the start of its caption: `Figure 2.14`, the fourteenth figure of the book's second top-level nav section, counted in click order. A reference, the label in double brackets as in `[[fig:call-path]]`, shows the number as a link to the item, wherever it is.

The label is the `<figure>`'s `id`: `fig:` for a figure (a drawing, a chart, a diagram), `tbl:` for a table, `cast:` for a recording, then a name of lowercase letters, digits and `-`, at most 64 bytes. A table or a Mermaid diagram goes in a `<figure markdown="1">` with its caption; a recording takes its label in its `/// cast` block, and a board diagram in its `/// board` block:

```text
<figure class="vz-figure" id="fig:call-path" markdown="0">
--8<-- "docs/figures/call_path.svg"
<figcaption>What the reader should take from it.</figcaption>
</figure>

<figure id="tbl:sizes" markdown="1">
<figcaption markdown="span">Bytes per format</figcaption>

| format | bytes |
|---|---|
| a | 12 |

</figure>

/// cast | `pw power watch`
    recording: docs/casts/power-watch.cast
    transcript: docs/casts/power-watch.txt
    label: cast:power-watch
///

The call goes as [[fig:call-path]] shows; [[tbl:sizes]] counts the bytes.
```

The book turns on the extension; `md_in_html` lets a figure hold Markdown:

```toml
[project.markdown_extensions.md_in_html]
[project.markdown_extensions."vhrd_zensical.numbers"]
```

- A label names one item in the book. It must be written on the page itself, not in a file the page includes, and the page must be in the nav.
- A labelled figure needs a `<figcaption>`, which holds its number; a recording with a label always has one.
- `vz check` and the build fail on a malformed label, a label used twice, a labelled figure without a caption or on a page outside the nav, and a reference to a label no item carries. `vz check` also fails a page that uses labels or references while the extension is off.
- The number is `<span class="vz-number">`, bold in `vz-figures.css`; a reference is `<a class="vz-number-ref">`.

## Search highlight

Zensical's `search.highlight` marks a result's words on the page it opens and leaves `?h=` in the URL, with no way to clear either. The kit adds one: Esc, or a small "clear highlight" button at the top of the page, removes the marks and drops `?h=` in one step, so a reload or a copied link is clean. The button shows only when the page has marks. `vz prep` and `vz assets` write the files; the book adds two lines:

```toml
[project]
extra_css = ["stylesheets/vz-search-clear.css"]
extra_javascript = ["javascripts/vz-search-clear.js"]
```

## Copying commands

- The copy button on a `console` block copies only the commands: `vz-code.css` hides the `$ ` prompts and the output lines while the button reads the block, so a paste runs as is.
- A line after a trailing backslash is part of the command and is copied. A block without any prompt copies whole, as every other fence does.
- A block with two or more commands also gets a copy button beside each command's first line, left of the block's own: it copies that command alone, without its prompt or output. A cast's transcript is such a block. The book lists the two files, which `vz prep` and `vz assets` write:

```toml
[project]
extra_css = ["stylesheets/vz-copy.css"]
extra_javascript = ["javascripts/vz-copy.js"]
```

## Terminal recordings

A recording shows a command's live output on the page: a dashboard that updates, a log that scrolls. Each recording comes with a transcript of the same run, the plain text a reader sees when the recording cannot play. The kit shows the transcript first and swaps in the player when it can.

A page names both files in a `/// cast` block, by their paths from the project root. The text after `|` is the caption, shown below the figure like a figure's; it is optional:

```text
/// cast | `pw power watch`: the rails, once a second
    recording: docs/casts/power-watch.cast
    transcript: docs/casts/power-watch.txt
///
```

The book turns on the extension and lists the files that `vz prep` and `vz assets` write:

```toml
[project]
extra_css = ["stylesheets/vz-casts.css"]
extra_javascript = ["javascripts/vz-casts.js"]

[project.markdown_extensions.md_in_html]
[project.markdown_extensions."vhrd_zensical.casts"]
```

- The recording is an asciicast v2 file, as `asciinema rec` writes it. It must lie under the docs folder, so that the site serves it.
- The transcript renders as a `console` block, so it takes the `vz-console` colours like any other shell session on the page.
- The player replaces the transcript once the figure scrolls into view, on a screen at least 40rem wide, with JavaScript on, and only when the reader has not asked for reduced motion. It starts by itself, loops, and cuts any pause longer than 2 seconds.
- The player is asciinema-player 3.18.0, served from the book itself: `vz-asciinema-player.js` and `.css`, with its licence beside them. The script `vz-casts.js` loads them on the first recording that plays, so a page without one loads nothing.
- The terminal takes the page's code background, text colour, and code font, and its 16 terminal colours have one set for the light scheme and one for the dark. When the reader switches scheme, a playing recording starts again where it was, in the new colours.
- The transcript keeps the tool's colours: write it with the tool's escapes, as the terminal received them. Its output shows the 16 terminal colours, foreground and background, in the same two sets as the player, and bold, faint, italic, underline and strike. The extension does the same for every code block of a page, so a transcript that a snippet includes in a `console` fence keeps its colours too.
- A page cannot show every escape. A 256-colour index past 15, a 24-bit colour, a sequence that moves the cursor or erases text, and a control character that rewrites a line (a lone carriage return, a backspace) are refused. So is an escape in a command line (`$ ` and the lines it continues): only output carries colour.
- `vz check` fails a block that does not read, a recording or transcript that is missing or empty, a recording outside the docs folder, a recording whose first line is no asciicast v2 header, and a transcript with an escape the page cannot show, by its line and column. The build fails on the same problems.

## Proofread display

The review extension shows how much of each page has been proofread, from the book's `glossator book export`:

```mermaid
flowchart LR
  G["glossator book export"] --> J["target/vz/review.json"]
  J --> E["vhrd_zensical.review<br/>(Zensical build)"]
  E --> B["badge under the title"]
  E --> M["data-vz-review marks<br/>on headings and blocks"]
  K["button or r key"] --> S["vz-review.js"]
  S --> C["vz-review-on class<br/>shows the marks"]
  M --> C
```

The book turns it on:

```toml
[project]
extra_css = ["stylesheets/vz-review.css"]
extra_javascript = ["javascripts/vz-review.js"]

[project.markdown_extensions]
toc = {}                                                  # gives the headings the ids the file names
"vhrd_zensical.review" = { file = "target/vz/review.json" } # the default; written by the book before its build
```

```just
book:
    mkdir -p target/vz
    glossator book export > target/vz/review.json
    uv run --with "{{ kit }}" vz build
```

- A badge above the page's table of contents (at the right end of the first line where that sidebar is hidden): `Read 82%`, the percent green only at 100%, amber with `· changed since` when read lines changed since. Its tooltip names the last day: `Last read and signed 26 Nov 2026`. No badge when no line is read. Hovering a section's mark says when it was read.
- Review marks, hidden by default: a thin bright-green bar at the text column's left edge beside each block read, amber when changed since, dashed when only part of the block is read, none unread. Hovering a bar says when it was read. Clicking the badge or the `r` key turns them on and off (not while a text field has focus); the choice is kept in the browser's localStorage.
- A block takes the state of its own source lines, from the export's `runs`; a snippet line counts the blocks of the file it includes. When the page's Markdown does not split into as many blocks as it rendered, or the export has no runs, each block takes its section's state: a section runs from its heading to the next heading below the title.
- A missing file, or one of a format the kit does not know, shows nothing: a build without glossator passes unchanged. A malformed file fails the build.
- The file holds only counts, states and a day, never names, keys or signatures; the page shows nothing else.
- `vz prep` and `vz assets` write the stylesheet and script. The format's reference: `vz_core::review`; its snapshot `vz_core/tests/fixtures/review/ok.json`.

## Command help

A command's `--help` in clap's layout is a `help` fence. `vz-help` marks the usage line, the section headings, the flags, subcommands and placeholders, and the `[env: X=]`, `[default: x]` and `[possible values: a, b]` notes. Map the fence in `zensical.toml`:

```toml
[project.markdown_extensions.pymdownx.highlight]
extend_pygments_lang = [{ name = "help", lang = "vz-help" }]
```

## The book name links home

Zensical's header shows the book name as plain text, and in the open menu a click on it closes the menu. A book that names a theme `custom_dir` turns the link on in `zensical.toml`:

```toml
[project.extra]
vz_home_link = true
```

`vz prep` then writes `partials/header.html` and `partials/nav.html` under the `custom_dir`: the templates of the Zensical release the kit is tested against, with the name linked to `extra.homepage`, else the first page. The copies the patch starts from are in `vz_cli/templates`; a test fails when the pinned release changes them.

## Link previews

A link to a book page sent in Telegram, Slack, LinkedIn or Mastodon shows a preview only when the page carries Open Graph tags. A book that names a theme `custom_dir` and a `site_url` turns them on:

```toml
[project]
site_url = "https://books.example/demo/"

[project.extra]
vz_social = { image = "assets/images/social.jpg", twitter_image = "assets/images/social.png", alt = "The demo book" }
```

`image` and `alt` are required, `twitter_image` is optional (the `.jpg` is used without it). Paths are relative to the docs folder. `vz prep` writes the tags as `partials/vz-social.html` under the `custom_dir` (gitignore it like the other generated overrides). The partial adds `og:title` (page title and site name), `og:description` (the page's `description:` front matter, else `site_description`), `og:url`, `og:type`, `og:site_name`, `og:locale`, `og:image` with `secure_url`, `type`, `width`, `height` and `alt`, and `twitter:card` and `twitter:image`. Addresses are absolute from `site_url` and end in `?v=` and the first digits of the image's hash, so a changed image gets a new address.

A book without a `main.html` gets one from `vz prep` that includes the partial; it carries a `vz-generated:social` marker, which lets a later run rewrite it. A book with its own `main.html` (a level badge, say) is never touched: add the line to its `extrahead` block, and `vz check` fails with that line until it is there.

```jinja
{% block extrahead %}
  {{ super() }}
  {% include "partials/vz-social.html" %}
{% endblock %}
```

`vz check` fails when `vz_social` is set without `site_url`, when an image is missing, or when it is not exactly 1200 × 627 px. That is 1.91:1; 1200 × 630 is just under it and drops LinkedIn to its small thumbnail.

- `og:image`: a `.jpg` on white. LinkedIn and Facebook fill transparency with grey.
- `twitter:image`: a transparent PNG; X shows it on its own light or dark theme.
- Keep the subject inside the centre 627 × 627 square: LinkedIn and WhatsApp crop to it.
- Telegram caches a preview. After a change, refresh it with @WebpageBot.

## Comments and suggestions on a selection

Readers can point at a passage and say what is wrong with it, without leaving the book. Selecting text shows two buttons below it. **Comment** adds the selection to the review, a list of comments that the browser keeps for the book, and **Suggest a change** opens the file that holds the text in the repository's editor. The review collects comments from any page of the book, and one press of Send opens a new GitHub issue or Discourse topic with all of them, filled in for the reader to submit. The kit sends nothing itself and runs no server, and the page makes no request until the reader acts.

```mermaid
flowchart LR
  S["selected text"] -->|Comment| R["review<br/>(the browser's localStorage)"]
  S -->|Suggest a change| E["source file in the<br/>repository's editor"]
  R -->|Send| T["new GitHub issue or<br/>Discourse topic, filled in"]
  R -->|Download| D["review as a .md file"]
```

The book names where the review goes, turns on the extension, and lists the files that `vz prep` and `vz assets` write:

```toml
[project]
site_url = "https://books.example/demo/"
repo_url = "https://github.com/OWNER/REPO"
edit_uri = "edit/main/docs/"
extra_css = ["stylesheets/vz-comments.css"]
extra_javascript = ["javascripts/vz-comments.js"]

[project.extra]
vz_comments = { github = "OWNER/REPO", labels = ["docs"] }

[project.markdown_extensions."vhrd_zensical.comments"]
```

A book names one target in `vz_comments`, a GitHub repository or a Discourse forum:

| Key | Value | Required |
|---|---|---|
| `github` | The repository that receives the issue, as `OWNER/REPO` | Yes, for GitHub |
| `labels` | Labels for the issue, as a list of names | No |
| `discourse` | The forum, as `{ url = "https://forum.example.org", category = "docs" }`; the category is optional | Yes, for Discourse |

A book with an `edit_uri` but no `vz_comments` gets only Suggest a change.

### How the review works

- The review lives in the browser's localStorage under the book's `site_url`, so books on one site keep separate reviews. Every change of a note is saved at once, and closing the tab or the browser loses nothing.
- The counter at the bottom right of each page opens the review's panel. Each comment there shows its quote, a link back to its spot, its source file and line, and its note, which the reader can edit or remove.
- Send opens the form in the same tab. The title names the book and the number of comments. For each comment, the body holds the page link with a text fragment (`#:~:text=`), the nearest heading, the quote, the source file and line, and the note.
- Sending deletes nothing. The panel marks the review as sent, and as changed after a later edit; Send again opens a new form. Clear removes the review after asking first.
- A review longer than an address can hold (8000 characters) goes to the clipboard, and the form opens with a line that says to paste it. Where the page may not use the clipboard, the panel shows the text to copy.
- Download saves the review as a Markdown file at any time.
- Where the browser keeps nothing (storage turned off, blocked, or full), the panel says so as soon as it opens, before the reader writes a note. The comments then last until the reader leaves or reloads the page.
- After a selection made with the keyboard, Tab reaches the buttons and Escape hides them. On a touch screen the buttons sit below the selection, so the selection's own menu above it stays usable.
- GitHub applies the labels only when the person who submits the issue may set labels in the repository.

### Where the source line comes from

The extension marks each block with its source, and the script reads the mark:

- Each top-level block carries the file that holds its Markdown, from the project root, and its first line: `data-vz-src="docs/usage.md:12"`. A block that a snippet line (`--8<--`) includes names the included file and its own line there.
- A selection in a code block gets its code line, in a table its row, and in a paragraph its line. A selection elsewhere gets the block's first line.
- Suggest a change opens the editor at the address that `repo_url` and `edit_uri` give, at the top of the file. The button shows only when the book has an `edit_uri`.

`vz check` also fails a book that turns on comments, casts, the review or `search.highlight` without listing that feature's two files in `extra_css` and `extra_javascript`, and names the missing entries; a book that sets `vz_comments` but lists neither file would otherwise ship pages no script loads. `vz check` fails on a malformed `vz_comments`, on a `vz_comments` without the extension or without `site_url`, and on a GitHub book that uses the extension without its own `edit_uri` (Zensical's default names the `master` branch). A malformed `vz_comments` also fails the build.

## Board diagrams

A board diagram is a figure of a circuit board drawn from its KiCad layout: the board's shape, its connectors, the parts the text talks about, and the functional blocks marked on the board. Three files describe one diagram. Each file has one owner, so a change to the board, to the book's wording, or to one page touches one file.

| File | Written by | Holds |
|---|---|---|
| `b153.board.toml`, the snapshot | `vz board pull`, from the `.kicad_pcb` | the board's outline, holes, footprints, connector pads, and the labelled polygons of its Rooms and Blocks layers |
| `b153.diagram.toml`, the diagram file | you | the snapshot it draws, a book label and note for each element, groups, sides, and named views |
| a `/// board` block in a page | you | the diagram and view a figure shows, what it hides, dims, and highlights, its caption and label |

### The snapshot

The book's build never reads the board file. The board may live in a private repository, and a KiCad board file is large and changes format between KiCad versions. Instead, `vz board pull` writes a snapshot of what a diagram draws, and the book keeps the snapshot in git next to the diagram file. The snapshot records the board file's SHA-256 hash, so `vz board pull --check` can tell whether the snapshot is older than the board.

Lengths are in millimetres from the board's place origin, the drill and place file origin that KiCad's fabrication outputs measure from. x points to the right and y points down, as KiCad shows the board from the top. Angles are in degrees, counterclockwise as seen from the top.

```toml
format = 1
board = "b153b/b153b_portwright.kicad_pcb"   # the board file that pull read
sha256 = "9f86d081...0f00a08"                # its SHA-256 hash, 64 hex digits
origin = [143.6175, 124.7]                   # the place origin in the board file's coordinates; [0, 0] if absent

[outline]                                    # the board's edge, one closed loop
start = [0.0, 0.0]
edges = [{ to = [40.0, 0.0] }, { to = [40.0, 20.0] }, { to = [0.0, 20.0] }, { to = [0.0, 0.0] }]

[[cutout]]                                   # a loop cut out of the board; an arc passes through mid
start = [10.0, 8.0]
edges = [{ to = [14.0, 8.0], mid = [12.0, 6.0] }, { to = [10.0, 8.0], mid = [12.0, 10.0] }]

[[hole]]                                     # a drilled hole that is not a connector's pad
at = [3.0, 3.0]
diameter = 3.2

[[footprint]]
ref = "J401"                                 # unique
value = "USB4105-GF-A"
library = "Connector_USB:USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal"
side = "back"                                # front if absent
at = [20.0, 18.5]
rotation = 180.0
body = [[-4.47, -3.6], [4.47, 3.6]]          # the body's box
outline = [[-4.47, -3.6], [4.47, -3.6], [4.2, 3.6], [-4.2, 3.6]]  # the body's outline, when it is not the box
connector = true                             # only a connector has pads
pads = [{ number = "A1", at = [-3.2, -2.7], size = [0.6, 1.15], shape = "roundrect" }]

[[region]]                                   # a labelled polygon of the Rooms or Blocks layers
layer = "blocks"                             # rooms or blocks
side = "back"                                # front if absent
label = "USB Hub"                            # several polygons may share a label
points = [[5.0, 5.0], [15.0, 5.0], [15.0, 12.0], [5.0, 12.0]]
```

- A footprint's body and pads are in the footprint's own coordinates. A local point `(u, v)` of a footprint at `at` with rotation `r` lies on the board at `at + (u cos r + v sin r, -u sin r + v cos r)`. The local points of a footprint on the back are already mirrored, as the board file holds them.
- A circular loop, such as a round cutout, is two arcs.
- `vz board pull` writes every snapshot in the same layout, so a pull of an unchanged board changes no line, and a diff shows only what moved.
- A pad's shape is `circle`, `rect`, `oval`, `roundrect`, or `custom`. A through-hole pad has a `drill`, the smaller diameter of its hole.
- The Rooms layers (`Rooms.F` and `Rooms.B`) mark the area of each schematic sheet. The Blocks layers (`Blocks.F` and `Blocks.B`) mark each functional block. A label is a text placed inside the polygon.

### Pulling the snapshot

```console
$ vz board pull ../hw/b153b/b153b_portwright.kicad_pcb --to docs/figures/b153.board.toml
$ vz board pull --check --to docs/figures/b153.board.toml
```

`vz board pull` reads a KiCad 8, 9, or 10 board and writes its snapshot. The snapshot names the board by its path from the snapshot's folder.

- The outline and cutouts are the shapes of `Edge.Cuts`, including those of footprints, joined end to end into closed loops. The loop with the largest box is the outline. An edge whose end meets no other fails the pull, and the message names the point.
- A footprint's body is its drawing on a layer named `Body.F` or `Body.B`, else its fab drawing, else its courtyard. The snapshot keeps its largest closed loop as the `outline`, without notches and pin teeth under 0.5 mm, unless that loop is the box itself, with or without one corner cut, or the body's shorter side is under 3 mm; the box is that loop's, with whatever the drawing has outside it.
- A connector is a footprint from a library whose nickname contains `Connector`, or whose reference letters are `J` or `P`. Only connectors keep their pads.
- A hole is a drilled pad of a footprint whose name contains `MountingHole`, or an unplated pad of a footprint that is not a connector.
- A region is a polygon or rectangle on a layer named `Rooms.F`, `Rooms.B`, `Blocks.F`, or `Blocks.B`. Its label is the one text on the same layer inside it; a text inside nested polygons labels the smallest. A label on several lines becomes one line.
- The pull prints a `note` for each thing it leaves out: a footprint without a reference (`REF**`) or with a reference taken twice, a polygon with no label or with several, a label inside no polygon, and a shape on a region layer that is not a polygon.

`--check` writes nothing. It compares the snapshot's hash with the board that the snapshot names, or with the board given. It fails when the board changed. A board that is not there, as on a machine without the board's repository, is reported and does not fail the check.

### The diagram file

The diagram file says how the book draws the board. It names the elements the text talks about, in the book's own words, and declares the views that pages show. Its `board` is the snapshot's path from the diagram file's folder.

```toml
format = 1
board = "b153.board.toml"
sides = ["front", "back"]           # the sides drawn; both by default

[elements]                          # a footprint by its reference, or a region by its label
J401 = { label = "USB-C receptacle", note = "to your computer" }
SW1 = { label = "Reset", shape = "button" }
D1 = { label = "Power", colour = "green" }
hub = { block = "USB Hub", label = "USB hub" }
power = { room = "Power" }

[groups]                            # elements and footprint references
usb = ["J401", "J101", "hub"]

[views.power]                       # a named view; every key is optional
sides = ["front"]
show = ["power", "connectors"]      # only these
hide = ["J101"]
dim = ["usb"]
highlight = ["Q201"]
```

An element without `room` or `block` is the footprint that its key names. A region element names every polygon with that label on its layer, on both sides.

A footprint element's `shape` says how the figure draws its part: `box`, `shell` (its outline), `pads` (a dot per pad inside its body), `led` (its body filled), or `button` (a circle). Without it, the figure tells the shape from the footprint, and draws a button from its outline. Its `colour` fills the part, as an LED's light: `red`, `green`, `blue`, `amber`, `purple`, or `teal`. A name in a group, a view, or a page block is one of these:

- An element.
- A group. A group holds elements and footprint references, not other groups.
- One of the sets `connectors`, `rooms`, and `blocks`: every connector, every room, and every block.
- The reference of any footprint on the board, such as a resistor that has no element of its own.

Names are ASCII letters, digits, and `_.-`, so a list never needs quotes. A region element or a group may not take a footprint's reference as its name, because the name would then mean two things.

### The board block

A page shows a diagram with a `/// board` block. The text after `|` is the diagram's name: `b153` reads `b153.diagram.toml`. The options are indented `key: value` lines, each optional and given once:

```text
/// board | b153
    view: power
    show: power, connectors
    hide: J101
    dim: usb, header
    highlight: Q201
    caption: VBUS runs from the plug to the receptacle through the switch.
    label: fig:vbus-path
///
```

The figure draws the board's outline on each side, then the items that the view and the block select:

1. Without a `view`, the figure starts from the diagram's default: every element, or every connector when the diagram has no elements.
2. A `show` list replaces that start with only the items it names. The block's `show` wins over the view's.
3. The `dim` and `highlight` lists of the view and the block add their items. A dimmed item is drawn faint and without its label, and a highlighted item is drawn in the accent colour. An item in both lists is highlighted.
4. The `hide` lists of the view and the block remove their items, whatever the other lists say.

The `caption` is one line under the figure. The `label` is a figure label such as `fig:vbus-path`: it numbers the board as a figure, and `[[fig:vbus-path]]` in the text refers to it, as described in [Numbered figures, tables and recordings](#numbered-figures-tables-and-recordings).

The kit refuses a snapshot or a diagram file that does not read, a diagram file whose names the snapshot does not resolve, and a block that names an unknown view or name. The formats' reference is `vz_core::board`, and the files in `vz_core/tests/fixtures/board` show every key.

### Turning on board blocks

The `vhrd_zensical.boards` extension replaces each `/// board` block with its figure, an SVG inside the page. The book turns it on and lists the stylesheet that `vz prep` and `vz assets` write:

```toml
[project]
extra_css = ["stylesheets/vz-figures.css"]
watch = ["docs/figures"]             # `vz serve` draws the pages again when a diagram changes

[project.markdown_extensions.md_in_html]
[project.markdown_extensions."vhrd_zensical.boards"]
folder = "docs/figures"              # where the diagram files are, from the project root; this is the default
```

- Without the `watch` line, `vz serve` shows a changed diagram or snapshot only after the page itself changes. `vz build` always reads the files again.
- A label needs the numbers extension too, as described in [Numbered figures, tables and recordings](#numbered-figures-tables-and-recordings).
- Write the block on the page itself. The build also draws a block in a file that the page includes, but `vz check` does not see it.

### Checking board blocks

`vz check` draws every block of the pages in the nav, in the same way as the build. It fails:

- A block that does not read, or that names an unknown diagram, view, or element
- A snapshot or a diagram file that is missing or does not read
- A part named by itself, such as `J101`, that lies on a side the view does not draw
- A drawing that breaks a layout rule, such as two captions over each other or two leaders too close together
- A page with a block while the extension is off

A layout finding names the page, the line of the block, and what the block draws. To keep a drawing as it is, add the finding without its line and its measure to `book_checks.toml`, with the reason:

```toml
[figure_layout_waivers]
"guide/power.md: board b153, view power: leader-near the leader of 'USB hub' / the leader of 'Reset'" = "both are short"
```

When a page shows the same view more than once, the name of the second drawing ends in `(2)`. A waiver that matches no finding fails the check, so the list only shrinks.

## Layout

| Crate | What |
|---|---|
| `vz_core` | the book formats: types and parsers, no I/O |
| `vz_refs` | the code index, the code cards, the proofread badge and marks, the recordings' figures, and their assets |
| `vz_stamp` | the footer build stamp |
| `vz_links` | `vz check --links`: the built site's links and anchors, and with `--external` its outside links |
| `vz_cli` | the `vz` command |
| `vz_py` | the extension module `vhrd_zensical._vz` and the Python package (`vz_py/python/vhrd_zensical`) |

## Licence

Either of [`LICENSE-MIT`](LICENSE-MIT) or [`LICENSE-APACHE`](LICENSE-APACHE), at your option.

The vendored asciinema-player in `vz_refs/assets/asciinema-player` keeps its own licence, Apache-2.0, in the `LICENSE` file beside it.
