use super::*;

/// A scratch site of `files` (path, text)
fn site(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vz_links_site_{}_{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for (path, text) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn broken(report: &Report) -> Vec<String> {
    report.broken.iter().map(ToString::to_string).collect()
}

const GLOSSARY: &str = "<h1 id=\"glossary\">G</h1><p id=\"term-plug\">plug</p>";

#[test]
fn relative_links_resolve_from_their_page_with_their_anchor() {
    let dir = site(
        "relative",
        &[
            (
                "index.html",
                "<a href=\"basic/power/\">p</a><a href=\"glossary/#term-plug\">t</a>",
            ),
            (
                "basic/power/index.html",
                "<a href=\"../../glossary/#term-plug\">t</a>\n<a href=\"../../glossary/#term-gone\">t</a>\n\
                 <a href=\"../usb/\">u</a>\n<img src=\"../../img/a.png\">\n<a href=\"#here\">h</a><b id=here></b>\n\
                 <a href=\"../../glossary\">no slash</a><a href=\"../../../up/\">up</a><a href=\"?h=x\">q</a>",
            ),
            ("glossary/index.html", GLOSSARY),
            ("img/a.png", "png"),
        ],
    );
    let report = check(&dir, None).unwrap();
    assert_eq!(report.pages, 3);
    assert_eq!(
        broken(&report),
        [
            "basic/power/index.html:2: ../../glossary/#term-gone: `glossary/index.html` has no anchor `term-gone`",
            "basic/power/index.html:3: ../usb/: no file at `basic/usb/` in the site",
            "basic/power/index.html:6: ../../../up/: climbs above the site's root",
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_root_absolute_link_resolves_under_the_sites_path_only() {
    let dir = site(
        "rooted",
        &[
            (
                "basic/measuring_current/index.html",
                "<a href=\"/glossary/#term-plug\">plug</a>\n<a href=\"/portwright/glossary/#term-plug\">ok</a>\n\
                 <a href=\"/portwright\">home</a>",
            ),
            ("glossary/index.html", GLOSSARY),
            ("index.html", ""),
        ],
    );
    let under = check(&dir, Some("https://vhrdtech.github.io/portwright/")).unwrap();
    assert_eq!(
        broken(&under),
        [
            "basic/measuring_current/index.html:1: /glossary/#term-plug: root-absolute, outside the path `/portwright/` the site is served under"
        ]
    );
    let at_root = check(&dir, Some("https://example.org")).unwrap();
    assert_eq!(
        broken(&at_root),
        [
            "basic/measuring_current/index.html:2: /portwright/glossary/#term-plug: no file at `portwright/glossary/` in the site",
            "basic/measuring_current/index.html:3: /portwright: no file at `portwright` in the site",
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_absolute_address_under_site_url_is_internal_and_others_are_outside() {
    let dir = site(
        "absolute",
        &[
            (
                "index.html",
                "<meta property=\"og:image\" content=\"https://Example.org/book/social.jpg?v=1\">\n\
                 <link rel=\"canonical\" href=\"https://example.org/book/gone/\">\n\
                 <a href=\"https://example.org/other/\">sibling</a><a href=\"https://example.org.evil/book/\">e</a>\n\
                 <a href=\"https://docs.rs/x#y\">d</a><a href=\"//cdn.example/x.js\">c</a>\n\
                 <a href=\"mailto:a@example.org\">m</a><a href=\"javascript:void(0)\">j</a><a href=\"data:,x\">d</a>",
            ),
            ("about/index.html", "<a href=\"https://docs.rs/x#z\">d</a>"),
            ("social.jpg", "jpg"),
        ],
    );
    let report = check(&dir, Some("https://example.org/book/")).unwrap();
    assert_eq!(
        broken(&report),
        ["index.html:2: https://example.org/book/gone/: no file at `gone/` in the site"]
    );
    assert_eq!(
        report.outside.keys().collect::<Vec<_>>(),
        [
            "https://cdn.example/x.js",
            "https://docs.rs/x",
            "https://example.org.evil/book/",
            "https://example.org/other/"
        ]
    );
    assert_eq!(
        report.outside["https://docs.rs/x"]
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        ["about/index.html:1", "index.html:4"]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn escapes_are_decoded_and_a_link_counts_once_per_page() {
    let dir = site(
        "escapes",
        &[
            (
                "index.html",
                "<a href=\"a%20b/#caf%C3%A9\">x</a><a href=\"a%20b/#caf%C3%A9\">again</a>\
                 <a href=\"#top\">top</a><a href=\"#:~:text=x\">text</a><a href=\"f.svg#icon\">svg</a>",
            ),
            ("a b/index.html", "<h2 id=\"café\">c</h2>"),
            ("f.svg", "<svg/>"),
        ],
    );
    let report = check(&dir, None).unwrap();
    assert_eq!(broken(&report), Vec::<String>::new());
    assert_eq!(report.links, 4);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_site_says_to_build_first() {
    let e = check(Path::new("/nonexistent/vz_links/site"), None).unwrap_err();
    assert_eq!(
        e.to_string(),
        "no built site at /nonexistent/vz_links/site: build the book first"
    );
}
