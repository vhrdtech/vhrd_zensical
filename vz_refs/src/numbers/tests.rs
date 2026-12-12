use super::*;

/// A scratch book with `zensical.toml` and the pages given, under the docs folder `docs`
fn book(name: &str, pages: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vz_refs_numbers_{}_{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("docs/guide")).unwrap();
    std::fs::write(
        dir.join("zensical.toml"),
        "[project]\nnav = [{ \"Intro\" = [\"index.md\"] }, { \"Guide\" = [\"guide/a.md\", \"guide/b.md\", \"guide/gone.md\"] }]\n",
    )
    .unwrap();
    for (page, text) in pages {
        std::fs::write(dir.join("docs").join(page), text).unwrap();
    }
    dir
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

const A: &str = "# A\n\n<figure id=\"fig:first\" markdown=\"0\">\n<svg></svg>\n<figcaption>The first.</figcaption>\n</figure>\n\n/// cast | A run\n    recording: docs/w.cast\n    transcript: docs/w.txt\n    label: cast:run\n///\n\nSee [[fig:second]].\n";
const B: &str = "<figure id=\"fig:second\"><figcaption></figcaption></figure>\n<figure id=\"tbl:t\" markdown=\"1\">\n<figcaption markdown=\"span\">Rows</figcaption>\n</figure>\n";

#[test]
fn captions_get_their_numbers_counted_per_section() {
    let dir = book(
        "captions",
        &[
            ("index.md", "# Home\n"),
            ("guide/a.md", A),
            ("guide/b.md", B),
        ],
    );
    let numbers = BookNumbers::read(&dir, "zensical.toml").unwrap();
    let rendered = A.replace(
        "/// cast | A run\n    recording: docs/w.cast\n    transcript: docs/w.txt\n    label: cast:run\n///",
        "<figure class=\"vz-figure vz-cast\" id=\"cast:run\" markdown=\"1\">\n<figcaption markdown=\"span\">A run</figcaption>\n</figure>",
    );
    let out = numbers.expand(lines(&rendered), "guide/a.md").unwrap();
    assert_eq!(
        out[4],
        "<figcaption><span class=\"vz-number\">Figure 2.1:</span> The first.</figcaption>"
    );
    assert_eq!(
        out[8],
        "<figcaption markdown=\"span\"><span class=\"vz-number\">Recording 2.1:</span> A run</figcaption>"
    );
    let out = numbers.expand(lines(B), "guide/b.md").unwrap();
    assert_eq!(
        out[0],
        "<figure id=\"fig:second\"><figcaption><span class=\"vz-number\">Figure 2.2</span> </figcaption></figure>"
    );
    assert_eq!(
        out[2],
        "<figcaption markdown=\"span\"><span class=\"vz-number\">Table 2.1:</span> Rows</figcaption>"
    );
    assert_eq!(
        numbers.expand(lines("# Home"), "index.md").unwrap(),
        ["# Home"]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn references_link_to_the_item_from_the_page_s_source_folder() {
    let dir = book(
        "refs",
        &[
            ("index.md", "# Home\n"),
            ("guide/a.md", A),
            ("guide/b.md", B),
        ],
    );
    let numbers = BookNumbers::read(&dir, "zensical.toml").unwrap();
    let found = |label: &str, page: Option<&str>| numbers.find(label, page).unwrap();
    assert_eq!(
        found("fig:second", Some("guide/a.md")),
        NumberRef {
            text: "Figure 2.2".to_owned(),
            href: "b.md#fig:second".to_owned(),
        }
    );
    assert_eq!(found("fig:second", Some("guide/b.md")).href, "#fig:second");
    assert_eq!(found("tbl:t", Some("index.md")).href, "guide/b.md#tbl:t");
    assert_eq!(found("cast:run", None).text, "Recording 2.1");
    assert_eq!(
        numbers.find("fig:none", None).unwrap_err().to_string(),
        "no figure, table or recording of the book is labelled `fig:none`"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_label_off_the_nav_from_an_include_or_twice_fails_the_page() {
    let twice = "<figure id=\"fig:first\"><figcaption>x</figcaption></figure>\n";
    let dir = book(
        "fails",
        &[
            ("index.md", "# Home\n"),
            ("guide/a.md", A),
            ("guide/b.md", twice),
        ],
    );
    let numbers = BookNumbers::read(&dir, "zensical.toml").unwrap();
    let fails = |text: &str, page: &str| numbers.expand(lines(text), page).unwrap_err().to_string();
    assert_eq!(
        fails(twice, "guide/b.md"),
        "guide/b.md:1: label `fig:first` is already on guide/a.md:3; a label names one item in the book"
    );
    let figure = "<figure id=\"fig:other\"><figcaption>x</figcaption></figure>";
    assert_eq!(
        fails(figure, "index.md"),
        "`fig:other` comes from an included file; write the labelled `<figure>` on the page itself"
    );
    assert_eq!(
        fails(figure, "extra.md"),
        "`fig:other` is on a page the nav does not list, so it has no chapter to number it in"
    );
    assert_eq!(
        fails("<figure id=\"fig:x\">\n</figure>", "index.md"),
        "line 1: figure `fig:x` has no `<figcaption>` to show its number"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_change_to_a_page_or_the_configuration_is_seen() {
    let dir = book("fresh", &[("index.md", "# Home\n")]);
    let numbers = BookNumbers::read(&dir, "zensical.toml").unwrap();
    assert!(numbers.fresh());
    std::fs::write(dir.join("docs/guide/a.md"), A).unwrap();
    assert!(!numbers.fresh());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_book_that_does_not_read_names_its_file() {
    let dir = book("bad", &[]);
    std::fs::write(dir.join("zensical.toml"), "x = 1\n").unwrap();
    assert_eq!(
        BookNumbers::read(&dir, "zensical.toml")
            .unwrap_err()
            .to_string(),
        "zensical.toml: no [project] table"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
