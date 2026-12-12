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
