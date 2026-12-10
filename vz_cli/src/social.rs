//! Link previews: Open Graph and Twitter card tags with a site image (SOCIAL-1).
//!
//! A book that sets `extra.vz_social` gets the tags from `vz prep` as a partial under the theme's `custom_dir`:
//! `partials/vz-social.html`. A book without a `main.html` gets one that includes it, marked as written by the kit
//! so a later run may rewrite it; a book's own `main.html` is never touched and must include the partial itself
//! in its `extrahead` block. The image's address carries `?v=` and the first digits of
//! the file's SHA-1, so a changed image gets a new address and the platforms' caches fetch it again. `vz check`
//! fails a setting that cannot work: no `site_url`, a missing image, one that is not 1200 × 627 px, or a own
//! `main.html` that does not include the partial.

use crate::book::{Book, Social};
use crate::written::{Written, write_checked};
use std::error::Error;
use std::fmt;
use std::path::Path;

/// The size every platform's large card wants: 1.91:1 (1200 × 630 is 1.905:1 and drops the large card to a thumbnail)
pub(crate) const SIZE: (u32, u32) = (1200, 627);

/// The largest image read, in bytes
// spirit-level: allow(exact-units-quantity) a byte count passed to the bounded reader, next to std's u64 sizes
const IMAGE_BYTES_MAX: u64 = 8 * 1024 * 1024;

/// Hex digits of the content hash in `?v=`
const HASH_DIGITS: usize = 8;

/// The partial's template: `@name@` is filled in by `vz prep`, the rest is Jinja
const TEMPLATE: &str = include_str!("../templates/social.html");

/// The `main.html` the kit writes when the book has none; `@marker@` is [`MARKER`]
const MAIN_TEMPLATE: &str = include_str!("../templates/social_main.html");

/// Where the partial goes under the theme's `custom_dir`
const PARTIAL: &str = "partials/vz-social.html";

/// What the kit's own `main.html` carries, so a later run knows it may rewrite it
const MARKER: &str = "vz-generated:social";

/// The line a book's own `main.html` needs in its `extrahead` block
const INCLUDE: &str = "{% include \"partials/vz-social.html\" %}";

/// A social image on disk
#[derive(Debug, PartialEq, Eq)]
struct Image {
    /// Its address as the page names it, `https://site/path.jpg?v=0123abcd`
    url: String,
    /// Its media type
    mime: &'static str,
    /// Pixels
    width: u32,
    /// Pixels
    height: u32,
}

/// Why the tags cannot be written
#[derive(Debug)]
enum SocialError {
    /// `extra.vz_social` lacks a key
    Missing(&'static str),
    /// `site_url` is not set
    NoSiteUrl,
    /// No theme `custom_dir` to put the override in
    NoCustomDir,
    /// An image cannot be read or is not a JPEG or PNG
    Image {
        /// Its path as the book names it
        path: String,
        /// Why
        why: String,
    },
}

impl fmt::Display for SocialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(key) => write!(f, "extra.vz_social has no `{key}`"),
            Self::NoSiteUrl => write!(f, "extra.vz_social is on but the book sets no site_url"),
            Self::NoCustomDir => write!(
                f,
                "extra.vz_social is on but the book sets no theme.custom_dir: the override has nowhere to go"
            ),
            Self::Image { path, why } => write!(f, "extra.vz_social image {path}: {why}"),
        }
    }
}

impl Error for SocialError {}

/// `n` bytes of `bytes` from `at`, read as a big-endian number
fn be(data: &[u8], at: usize, n: usize) -> Option<u32> {
    data.get(at..at + n)?
        .iter()
        .try_fold(0u32, |acc, b| Some(acc << 8 | u32::from(*b)))
}

/// The width and height of a JPEG: the first start-of-frame segment past the other segments
fn jpeg_size(data: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        while *data.get(at)? != 0xFF {
            at += 1;
        }
        while *data.get(at)? == 0xFF {
            at += 1;
        }
        let marker = *data.get(at)?;
        at += 1;
        match marker {
            // a start-of-frame marker: not DHT (C4), JPG (C8) or DAC (CC)
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                return Some((be(data, at + 5, 2)?, be(data, at + 3, 2)?));
            }
            // markers without a length
            0x01 | 0xD0..=0xD9 => {}
            _ => at += usize::try_from(be(data, at, 2)?).ok()?,
        }
    }
}

/// The media type, width and height of a PNG or JPEG; `None` when `bytes` is neither
fn dimensions(data: &[u8]) -> Option<(&'static str, u32, u32)> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(("image/png", be(data, 16, 4)?, be(data, 20, 4)?));
    }
    if !data.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let (width, height) = jpeg_size(data)?;
    Some(("image/jpeg", width, height))
}

/// The address of `rel` (relative to the docs folder) on the site, without a query
fn address(site_url: &str, rel: &str) -> String {
    format!(
        "{}/{}",
        site_url.trim_end_matches('/'),
        rel.trim_start_matches('/')
    )
}

/// Reads `rel` from the docs folder
fn image(book: &Book, site_url: &str, rel: &str) -> Result<Image, SocialError> {
    let fail = |why: String| SocialError::Image {
        path: rel.to_owned(),
        why,
    };
    let path = book.docs(rel);
    let bytes = vz_refs::read::bytes(&path, IMAGE_BYTES_MAX).map_err(|e| fail(e.to_string()))?;
    let (mime, width, height) =
        dimensions(&bytes).ok_or_else(|| fail("not a PNG or JPEG file".to_owned()))?;
    let hash = sha1_smol::Sha1::from(&bytes).digest().to_string();
    Ok(Image {
        url: format!("{}?v={}", address(site_url, rel), &hash[..HASH_DIGITS]),
        mime,
        width,
        height,
    })
}

/// The setting, with the keys the tags cannot do without
fn setting(book: &Book) -> Result<Option<(&Social, &str, &str)>, SocialError> {
    let Some(social) = &book.social else {
        return Ok(None);
    };
    let image = social
        .image
        .as_deref()
        .ok_or(SocialError::Missing("image"))?;
    let alt = social.alt.as_deref().ok_or(SocialError::Missing("alt"))?;
    book.site_url.as_deref().ok_or(SocialError::NoSiteUrl)?;
    Ok(Some((social, image, alt)))
}

/// Escapes `text` for a double-quoted HTML attribute
fn attr(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The partial's text for `book`
fn render(book: &Book) -> Result<Option<String>, SocialError> {
    let Some((social, rel, alt)) = setting(book)? else {
        return Ok(None);
    };
    let site_url = book.site_url.as_deref().ok_or(SocialError::NoSiteUrl)?;
    let og = image(book, site_url, rel)?;
    let twitter = match &social.twitter_image {
        Some(t) => image(book, site_url, t)?,
        None => image(book, site_url, rel)?,
    };
    Ok(Some(
        TEMPLATE
            .replace("@og_image@", &attr(&og.url))
            .replace("@og_type@", og.mime)
            .replace("@og_width@", &og.width.to_string())
            .replace("@og_height@", &og.height.to_string())
            .replace("@twitter_image@", &attr(&twitter.url))
            .replace("@alt@", &attr(alt)),
    ))
}

/// Writes (or, with `check`, compares) the partial and, when the book has no `main.html` of its own, the kit's
/// `main.html`; nothing when the book does not turn link previews on
///
/// # Errors
///
/// The setting lacks a key, the book has no `site_url` or theme `custom_dir`, an image does not read, or a
/// file cannot be written.
pub(crate) fn write(book: &Book, check: bool) -> Result<Vec<Written>, Box<dyn Error>> {
    let Some(text) = render(book)? else {
        return Ok(Vec::new());
    };
    let partial = book.custom(PARTIAL).ok_or(SocialError::NoCustomDir)?;
    let mut out = vec![write_checked(
        &partial,
        &text,
        "the link previews' tags".to_owned(),
        check,
    )?];
    let main = book.custom("main.html").ok_or(SocialError::NoCustomDir)?;
    if main.exists() && !is_ours(&main) {
        return Ok(out);
    }
    out.push(write_checked(
        &main,
        &MAIN_TEMPLATE.replace("@marker@", MARKER),
        "includes the link previews' tags".to_owned(),
        check,
    )?);
    Ok(out)
}

/// Whether the kit wrote `main.html`
fn is_ours(main: &Path) -> bool {
    std::fs::read_to_string(main).is_ok_and(|t| t.contains(MARKER))
}

/// What keeps the book's link previews from working, one line each; none when the book does not turn them on
pub(crate) fn problems(book: &Book) -> Vec<String> {
    let Some(social) = &book.social else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if book.site_url.is_none() {
        out.push("extra.vz_social needs site_url: the tags' addresses are absolute".to_owned());
    }
    if social.image.is_none() {
        out.push("extra.vz_social has no `image`".to_owned());
    }
    if social.alt.is_none() {
        out.push("extra.vz_social has no `alt`".to_owned());
    }
    for rel in [&social.image, &social.twitter_image].into_iter().flatten() {
        out.extend(size_problem(&book.docs(rel), rel));
    }
    out.extend(include_problem(book));
    out
}

/// The book's own `main.html` lacks the partial: the line to add, as one line
fn include_problem(book: &Book) -> Option<String> {
    let main = book.custom("main.html")?;
    let text = std::fs::read_to_string(&main).ok()?;
    if text.contains(MARKER) || text.contains(PARTIAL) {
        return None;
    }
    Some(format!(
        "{}: the book's own main.html does not include the link previews' tags: add `{INCLUDE}` to its `extrahead` block, after `{{{{ super() }}}}`",
        main.display()
    ))
}

/// A missing, unreadable or wrongly sized image, as one line
fn size_problem(path: &Path, rel: &str) -> Option<String> {
    let bytes = match vz_refs::read::bytes(path, IMAGE_BYTES_MAX) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Some(format!("{}: social image is missing", path.display()));
        }
        Err(e) => return Some(format!("{}: {e}", path.display())),
    };
    let Some((_, w, h)) = dimensions(&bytes) else {
        return Some(format!("{rel}: social image is not a PNG or JPEG file"));
    };
    if (w, h) == SIZE {
        return None;
    }
    Some(format!(
        "{rel}: social image is {w} × {h} px, not {} × {} (1.91:1)",
        SIZE.0, SIZE.1
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG header of the given size: signature, IHDR length and name, width, height
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b
    }

    /// A JPEG of the given size: a comment segment, then a baseline frame header
    fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut b = vec![
            0xFF, 0xD8, 0xFF, 0xFE, 0, 4, b'h', b'i', 0xFF, 0xC0, 0, 11, 8,
        ];
        b.extend(h.to_be_bytes());
        b.extend(w.to_be_bytes());
        b
    }

    #[test]
    fn a_png_gives_its_size() {
        assert_eq!(dimensions(&png(1200, 627)), Some(("image/png", 1200, 627)));
    }

    #[test]
    fn a_jpeg_gives_its_size_past_other_segments() {
        assert_eq!(
            dimensions(&jpeg(1200, 627)),
            Some(("image/jpeg", 1200, 627))
        );
    }

    /// A book under a scratch folder: `extra` is the `[project.extra]` text, `image` the JPEG's size
    fn book(name: &str, project: &str, jpeg_size: (u16, u16)) -> Book {
        let dir = std::env::temp_dir().join(format!("vz_cli_social_{}_{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("docs/img")).unwrap();
        std::fs::write(dir.join("zensical.toml"), format!("[project]\n{project}")).unwrap();
        std::fs::write(dir.join("docs/img/s.jpg"), jpeg(jpeg_size.0, jpeg_size.1)).unwrap();
        std::fs::write(dir.join("docs/img/s.png"), png(1200, 627)).unwrap();
        // left in the temp folder: the book reads its images when a test renders it, and the next run clears it
        Book::read(&dir).unwrap()
    }

    const FULL: &str = "site_url = \"https://x.org/b/\"\n[project.theme]\ncustom_dir = \"overrides\"\n[project.extra]\nvz_social = { image = \"img/s.jpg\", twitter_image = \"img/s.png\", alt = \"A \\\"box\\\"\" }\n";

    /// Runs `write` on a book with `main` as its own `main.html` (none when `None`)
    fn written(name: &str, main: Option<&str>) -> (Book, Vec<Written>) {
        let book = book(name, FULL, (1200, 627));
        if let Some(m) = main {
            std::fs::create_dir_all(book.root.join("overrides")).unwrap();
            std::fs::write(book.root.join("overrides/main.html"), m).unwrap();
        }
        let w = write(&book, false).unwrap();
        (book, w)
    }

    #[test]
    fn a_book_without_main_html_gets_a_marked_one_and_the_partial() {
        let (book, w) = written("nomain", None);
        assert_eq!(w.len(), 2);
        let main = std::fs::read_to_string(book.root.join("overrides/main.html")).unwrap();
        assert!(main.contains(MARKER) && main.contains(PARTIAL), "{main}");
        assert!(book.root.join("overrides").join(PARTIAL).is_file());
        assert_eq!(problems(&book), Vec::<String>::new());
        // a second run rewrites the marked file
        std::fs::write(
            book.root.join("overrides/main.html"),
            format!("{MARKER} old"),
        )
        .unwrap();
        assert_eq!(
            write(&book, false).unwrap()[1].did,
            crate::written::Did::Wrote
        );
    }

    #[test]
    fn a_books_own_main_html_is_never_written() {
        let own = "{% extends \"base.html\" %}{% block content %}badge{% endblock %}";
        let (book, w) = written("ownmain", Some(own));
        assert_eq!(w.len(), 1);
        let main = std::fs::read_to_string(book.root.join("overrides/main.html")).unwrap();
        assert_eq!(main, own);
        let p = problems(&book);
        assert_eq!(p.len(), 1);
        assert!(p[0].contains(INCLUDE), "{p:?}");
        let with =
            format!("{own}{{% block extrahead %}}{{{{ super() }}}}{INCLUDE}{{% endblock %}}");
        std::fs::write(book.root.join("overrides/main.html"), with).unwrap();
        assert_eq!(problems(&book), Vec::<String>::new());
    }

    #[test]
    fn the_tags_carry_absolute_versioned_addresses() {
        let text = render(&book("tags", FULL, (1200, 627))).unwrap().unwrap();
        assert!(
            text.contains("content=\"https://x.org/b/img/s.jpg?v="),
            "{text}"
        );
        assert!(text.contains("og:image:type\" content=\"image/jpeg\""));
        assert!(text.contains("og:image:width\" content=\"1200\""));
        assert!(text.contains("twitter:image\" content=\"https://x.org/b/img/s.png?v="));
        assert!(text.contains("og:image:alt\" content=\"A &quot;box&quot;\""));
        assert!(!text.contains('@'), "{text}");
    }

    #[test]
    fn the_address_changes_with_the_image() {
        let a = render(&book("va", FULL, (1200, 627))).unwrap().unwrap();
        let b = render(&book("vb", FULL, (1200, 630))).unwrap().unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn a_book_without_the_setting_gets_nothing() {
        assert_eq!(render(&book("none", "", (1200, 627))).unwrap(), None);
        assert_eq!(
            problems(&book("none2", "", (1200, 627))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn check_names_each_thing_that_cannot_work() {
        let wrong = book("wrong", FULL, (1200, 630));
        assert_eq!(
            problems(&wrong),
            ["img/s.jpg: social image is 1200 × 630 px, not 1200 × 627 (1.91:1)"]
        );
        let no_url = book(
            "nourl",
            "[project.extra]\nvz_social = { image = \"img/s.jpg\", alt = \"A\" }\n",
            (1200, 627),
        );
        assert_eq!(
            problems(&no_url),
            ["extra.vz_social needs site_url: the tags' addresses are absolute"]
        );
        let gone = book(
            "gone",
            "site_url = \"https://x.org\"\n[project.extra]\nvz_social = { image = \"img/none.jpg\", alt = \"A\" }\n",
            (1200, 627),
        );
        assert!(problems(&gone)[0].ends_with("social image is missing"));
    }

    #[test]
    fn anything_else_gives_none() {
        assert_eq!(dimensions(b"GIF89a"), None);
        assert_eq!(dimensions(&[0xFF, 0xD8, 0xFF]), None);
        assert_eq!(dimensions(&[]), None);
    }
}
