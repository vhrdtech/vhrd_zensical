//! The anchors and links of one HTML page, read by a tag scanner: no tree, no script run.
//!
//! The scanner reads start tags and their attributes; it skips comments, declarations, end tags and the text of
//! `script`, `style`, `textarea` and `title`, so an address written in code or script is no link. Entities in an
//! attribute's value are decoded.

/// One address a page loads or links to
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The address as the attribute holds it, entities decoded
    pub url: String,
    /// The line of the tag that holds it, from 1
    pub line: usize,
}

/// What a page holds of anchors and links
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// Every `id`, and every `name` of an `a`, in page order
    pub anchors: Vec<String>,
    /// Every address a tag loads or links to, in page order
    pub links: Vec<Link>,
}

/// Elements whose content is text up to their end tag, never tags
const RAW_TEXT: [&str; 4] = ["script", "style", "textarea", "title"];

/// `meta` properties whose `content` is an address of the site: link previews
const META_ADDRESSES: [&str; 4] = ["og:url", "og:image", "og:image:secure_url", "twitter:image"];

/// `link` relations that name a host to connect to, not a file to load
const LINK_HINTS: [&str; 2] = ["preconnect", "dns-prefetch"];

/// The attribute the kit's terminal recordings name their file in
const CAST_ATTRIBUTE: &str = "data-vz-cast";

/// One start tag: its name and attributes, names in lower case
struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// The anchors and links of the page `html`
pub fn scan(html: &str) -> Scan {
    let mut out = Scan::default();
    let mut lines = Lines {
        html,
        pos: 0,
        line: 1,
    };
    let mut i = 0;
    while let Some(off) = html[i..].find('<') {
        let at = i + off;
        let rest = &html[at..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(html.len(), |e| at + e + 3);
        } else if rest.starts_with("<!") || rest.starts_with("<?") || rest.starts_with("</") {
            i = rest.find('>').map_or(html.len(), |e| at + e + 1);
        } else if rest.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) {
            let (tag, end) = start_tag(html, at + 1);
            record(&tag, lines.at(at), &mut out);
            i = if RAW_TEXT.contains(&tag.name.as_str()) {
                end_tag(html, end, &tag.name)
            } else {
                end
            };
        } else {
            i = at + 1;
        }
    }
    out
}

/// The line numbers of a page, counted forward as the scan goes
struct Lines<'a> {
    html: &'a str,
    pos: usize,
    line: usize,
}

impl Lines<'_> {
    /// The line of the byte `at`, which is not before the last one asked for
    fn at(&mut self, at: usize) -> usize {
        debug_assert!(at >= self.pos, "lines are asked for in page order");
        self.line += self.html[self.pos..at].matches('\n').count();
        self.pos = at;
        self.line
    }
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

/// The start tag whose name begins at `from`, and the byte after its `>`
fn start_tag(html: &str, from: usize) -> (Tag, usize) {
    let b = html.as_bytes();
    let mut i = skip(b, from, |c| !is_space(c) && !matches!(c, b'>' | b'/'));
    let mut tag = Tag {
        name: html[from..i].to_ascii_lowercase(),
        attrs: Vec::new(),
    };
    loop {
        i = skip(b, i, |c| is_space(c) || c == b'/');
        match b.get(i) {
            None => return (tag, i),
            Some(b'>') => return (tag, i + 1),
            Some(_) => {}
        }
        let (key, value, next) = attribute(html, i);
        if !key.is_empty() {
            tag.attrs.push((key, value));
        }
        i = next;
    }
}

/// The first byte at or after `from` that `while_` does not take
fn skip(b: &[u8], from: usize, while_: impl Fn(u8) -> bool) -> usize {
    b[from..]
        .iter()
        .position(|&c| !while_(c))
        .map_or(b.len(), |n| from + n)
}

/// The attribute that starts at `from`: its name in lower case, its decoded value (empty without one), and the byte
/// after it
fn attribute(html: &str, from: usize) -> (String, String, usize) {
    let b = html.as_bytes();
    let mut i = skip(b, from, |c| {
        !is_space(c) && !matches!(c, b'=' | b'>' | b'/')
    });
    let key = html[from..i].to_ascii_lowercase();
    i = skip(b, i, is_space);
    if b.get(i) != Some(&b'=') {
        return (key, String::new(), i);
    }
    i = skip(b, i + 1, is_space);
    if let Some(&q) = b.get(i).filter(|&&c| matches!(c, b'"' | b'\'')) {
        let from = i + 1;
        let to = html[from..]
            .find(char::from(q))
            .map_or(b.len(), |e| from + e);
        (key, decode(&html[from..to]), (to + 1).min(b.len()))
    } else {
        let to = skip(b, i, |c| !is_space(c) && c != b'>');
        (key, decode(&html[i..to]), to)
    }
}

/// Where the end tag of the raw text element `name` starts, at or after `from`; the page's end without one
fn end_tag(html: &str, from: usize, name: &str) -> usize {
    let b = html.as_bytes();
    let mut i = from;
    while let Some(off) = html[i..].find("</") {
        let at = i + off;
        let after = at + 2 + name.len();
        if b.len() >= after
            && b[at + 2..after].eq_ignore_ascii_case(name.as_bytes())
            && b.get(after)
                .is_none_or(|&c| is_space(c) || matches!(c, b'>' | b'/'))
        {
            return at;
        }
        i = at + 2;
    }
    html.len()
}

/// The attributes that hold an address, by tag; `link`, `srcset` and `meta` are read apart ([`addresses`])
const ADDRESS_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("a", &["href"]),
    ("area", &["href"]),
    ("img", &["src"]),
    ("source", &["src"]),
    ("script", &["src"]),
    ("iframe", &["src"]),
    ("embed", &["src"]),
    ("track", &["src"]),
    ("audio", &["src"]),
    ("video", &["src", "poster"]),
    ("object", &["data"]),
    ("use", &["href", "xlink:href"]),
    ("image", &["href", "xlink:href"]),
];

/// Adds the tag's anchors and links to `out`
fn record(tag: &Tag, line: usize, out: &mut Scan) {
    for (key, value) in &tag.attrs {
        if key == "id" || (key == "name" && tag.name == "a") {
            out.anchors.push(value.clone());
        }
    }
    for url in addresses(tag) {
        let url = url.trim();
        if !url.is_empty() {
            out.links.push(Link {
                url: url.to_owned(),
                line,
            });
        }
    }
}

/// Every address the tag loads or links to
fn addresses(tag: &Tag) -> Vec<&str> {
    let mut out: Vec<&str> = ADDRESS_ATTRIBUTES
        .iter()
        .filter(|(name, _)| *name == tag.name)
        .flat_map(|(_, attrs)| attrs.iter().filter_map(|a| tag.attr(a)))
        .collect();
    match tag.name.as_str() {
        "link" => {
            let rel = tag.attr("rel").unwrap_or_default().to_ascii_lowercase();
            if !rel
                .split_ascii_whitespace()
                .any(|r| LINK_HINTS.contains(&r))
            {
                out.extend(tag.attr("href"));
            }
        }
        "img" | "source" => out.extend(
            tag.attr("srcset")
                .unwrap_or_default()
                .split(',')
                .filter_map(|c| c.split_ascii_whitespace().next()),
        ),
        "meta" => out.extend(meta_address(tag)),
        _ => {}
    }
    out.extend(tag.attr(CAST_ATTRIBUTE));
    out
}

/// The address a `meta` tag names: a preview's page or image, or a refresh's target
fn meta_address(tag: &Tag) -> Option<&str> {
    let property = tag.attr("property").or_else(|| tag.attr("name"));
    if property.is_some_and(|p| META_ADDRESSES.contains(&p)) {
        return tag.attr("content");
    }
    tag.attr("http-equiv")
        .filter(|h| h.eq_ignore_ascii_case("refresh"))
        .and(tag.attr("content"))
        .and_then(refresh_url)
}

/// The address of a refresh's `content`: `0; url=../new/`
fn refresh_url(content: &str) -> Option<&str> {
    let (_, rest) = content.split_once(';')?;
    let rest = rest.trim_start();
    let (key, url) = rest.split_once('=')?;
    key.trim()
        .eq_ignore_ascii_case("url")
        .then(|| url.trim().trim_matches(['"', '\'']))
}

/// `text` with its character references decoded: the named ones an address holds, and every numeric one
fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name.strip_prefix('#').and_then(|n| {
                let code = match n.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => n.parse().ok(),
                };
                code.and_then(char::from_u32)
            }),
        };
        if let Some(c) = decoded {
            out.push(c);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(html: &str) -> Vec<String> {
        scan(html).links.into_iter().map(|l| l.url).collect()
    }

    #[test]
    fn links_and_anchors_come_with_their_lines() {
        let s = scan(
            "<!doctype html>\n<h2 id=\"power\">P</h2>\n<p>See <a\nhref=\"../usb/#ports\" class=x>usb</a>\n<a name=old></a>",
        );
        assert_eq!(s.anchors, ["power", "old"]);
        assert_eq!(
            s.links,
            [Link {
                url: "../usb/#ports".to_owned(),
                line: 3
            }]
        );
    }

    #[test]
    fn every_loading_attribute_counts() {
        let html = r##"<link rel="stylesheet" href="a.css"><link rel="preconnect" href="https://fonts.example">
<img src="i.png" srcset="i-2x.png 2x, i-3x.png 3x"><script src="s.js"></script>
<video src="v.mp4" poster="p.jpg"></video><svg><use href="#icon"></use><use xlink:href="sprite.svg#x"></use></svg>
<meta property="og:image" content="https://example.org/book/social.jpg"><meta name="description" content="not/a/link">
<meta http-equiv="refresh" content="0; url=../moved/"><figure data-vz-cast="../casts/w.cast"></figure>"##;
        assert_eq!(
            urls(html),
            [
                "a.css",
                "i.png",
                "i-2x.png",
                "i-3x.png",
                "s.js",
                "v.mp4",
                "p.jpg",
                "#icon",
                "sprite.svg#x",
                "https://example.org/book/social.jpg",
                "../moved/",
                "../casts/w.cast",
            ]
        );
    }

    #[test]
    fn comments_scripts_and_code_hold_no_links() {
        let html = "<!-- <a href=\"c\"> --><script>let a = '<a href=\"s\">';</script>\
            <pre><code>&lt;a href=\"t\"&gt;</code></pre><style>a{}</style><a href=\"real\">x</a>";
        assert_eq!(urls(html), ["real"]);
    }

    #[test]
    fn entities_in_a_value_are_decoded_and_odd_markup_does_not_stop_the_scan() {
        assert_eq!(
            urls("<a href=\"?a=1&amp;b=2&#x23;x&#35;y&bogus;\">x</a>"),
            ["?a=1&b=2#x#y&bogus;"]
        );
        assert_eq!(
            urls("< a> <3 <a href='q' / > <a href=u>x</a> <a href=\"open"),
            ["q", "u", "open"]
        );
        assert_eq!(urls("<a href=\"\">self</a><a href=\" x \">"), ["x"]);
    }

    #[test]
    fn a_raw_text_element_ends_at_its_own_end_tag_only() {
        assert_eq!(urls("<script>'</scripts>'</SCRIPT ><a href=a>"), ["a"]);
        assert_eq!(urls("<title>x"), Vec::<String>::new());
    }
}
