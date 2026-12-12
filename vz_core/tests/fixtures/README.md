# Shared fixtures

The book formats' test files, read by the Rust tests of `vz_core` and the Python tests of the package, so both parsers accept and refuse the same files.

| File | Means |
|---|---|
| `glossary/ok.toml`, `abbreviations/ok.toml` | valid; the tests check what each parser reads from it |
| `<format>/err-<kind>[-case].toml` | refused with the error of that kind |
| `code_index.json` | the code index layout's snapshot, `format` 3: the book and one source |
| `sources/ok.toml` | valid; the sources file layout's snapshot |
| `review/ok.json` | valid; the review file layout's snapshot |
| `review/other-format.json` | a review file of another format: skipped, not refused |
| `board/ok.board.toml`, `board/ok.diagram.toml`, `board/ok.md` | valid; a board snapshot, a diagram file drawing it and a page with board blocks, each with every key; Rust tests only |
| `board/err-<kind>[-case].board.toml`, `.diagram.toml`, `.md` | refused with the error of that kind; a diagram or a block that reads is refused when resolved against `ok.board.toml` and `ok.diagram.toml` |
| `geometry/<name>.svg` with `<name>.txt` | an SVG and the dump of what the geometry reader makes of it (one line per item with its box, per unmeasured element); Rust tests only |
| `geometry/err-<kind>.svg` with `.txt` | a text that is no SVG: the dump is the error line |
| `frame/ok.toml` | valid; a frame file (`book_checks.toml`) with every key; Rust tests only, no extension reads it |

Error kinds:

| Format | Kind | Refused for |
|---|---|---|
| glossary | `parse` | TOML syntax, a missing or unknown key, a value of the wrong type |
| glossary | `blank-form` | a name or form that is blank |
| glossary | `chapter` | a chapter that is no relative page link |
| glossary | `two-terms` | a word naming two terms, without regard to case |
| abbreviations | `parse` | TOML syntax, a value that is no string |
| abbreviations | `abbreviation` | an abbreviation that is empty, has surrounding space, spans lines or holds `[` or `]` |
| abbreviations | `long-form` | a long form that is blank or spans lines |
| sources | `parse` | TOML syntax, a missing key, a value of the wrong type |
| sources | `format` | a `format` other than 1 |
| sources | `name` | a name that is empty or holds other than letters, digits and `_.-` |
| sources | `two-sources` | two sources of one name |
| sources | `root` | an empty `root` |
| sources | `repository` | a repository that is no `https://` address |
| sources | `commit` | a commit that is no full hash |
| sources | `no-pages` | a source without pages |
| sources | `page` | a page that is no relative path under the docs folder |
| sources | `page-twice` | a page under two sources |
| review | `parse` | JSON syntax, a missing key, a value of the wrong type, a state other than read, partial, stale, unread |
| review | `page` | a page key that is no relative path under the docs folder |
| review | `counts` | `read` or `stale` above `lines` |
| review | `date` | a `reviewed` that is no `YYYY-MM-DD` day |
| review | `section` | a section id that is empty or holds white space |
| frame | `parse` | TOML syntax, a missing or unknown key, a level other than basic, advanced, nomicon, a negative count |
| frame | `title-twice` | a section title named by two parts, two shelves, or a part and a shelf |
| snapshot | `parse` | TOML syntax, a missing key, a value of the wrong type or an unknown side |
| snapshot | `format` | a `format` other than 1 |
| snapshot | `board` | a blank `board` |
| snapshot | `sha256` | a `sha256` that is no 64 lowercase hex digits |
| snapshot | `number` | a coordinate that is not finite or beyond 10 m, a size not above zero |
| snapshot | `loop` | a loop with fewer than 3 edges (2 with an arc), or whose last edge does not end at its start |
| snapshot | `footprint` | a reference that is no name or given twice, a body's min not below its max, pads on a non-connector |
| snapshot | `region` | a blank label, fewer than 3 points |
| diagram | `parse` | TOML syntax, a missing or unknown key, a value of the wrong type |
| diagram | `format` | a `format` other than 1 |
| diagram | `board` | a `board` that is no relative path to a `.board.toml` file |
| diagram | `name` | an element, group, view or listed name that is no name (letters, digits and `_.-`) |
| diagram | `taken` | an element or group named `connectors`, `rooms` or `blocks`, a group named like an element |
| diagram | `room-and-block` | an element with both `room` and `block` |
| diagram | `text` | a label, note, room or block that is blank or spans lines |
| diagram | `sides` | a side list that is empty or names a side twice |
| diagram | `empty-group` | a group without members |
| diagram | `unknown` | a name in a group or view the snapshot does not resolve |
| diagram | `no-footprint` | a footprint element whose reference the snapshot lacks |
| diagram | `no-region` | a region element whose label no region of its layer has |
| diagram | `shadows` | a region element or group named like a footprint |
| board block | `unclosed` | no closing `///` |
| board block | `diagram` | no `\| NAME`, or a name that is no name |
| board block | `not-an-option` | a line that is no indented `key: value` |
| board block | `unknown-key` | a key other than view, show, hide, dim, highlight, caption, label |
| board block | `twice` | a key given twice |
| board block | `empty` | a key without a value |
| board block | `name` | a view or listed name that is no name |
| board block | `bad-label` | a label that is no `fig:NAME` |
| board block | `no-view` | a view the diagram does not declare |
| board block | `unknown` | a listed name the diagram and snapshot do not resolve |
