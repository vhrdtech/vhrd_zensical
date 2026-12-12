//! Figures: the SVGs a page shows, and what keeps one from taking the page's light or dark scheme.
//!
//! A figure follows the page when it is inlined (`--8<-- "docs/figures/x.svg"` inside a `<figure>`) and its
//! elements carry classes, never colours or fonts: the kit's `vz-figures.css` gives the classes their colours,
//! one set for light and one for dark, and the page's font. An inlined figure is part of the page, so it names
//! itself to a screen reader: an `aria-label` on its `<svg>`, or a `<title>` and a `<desc>` inside it.
//!
//! [`shown`] finds the SVGs a page shows; [`read`] finds what in one SVG keeps it from following the page.
//! Types and parsers over texts the caller reads; no I/O.

use std::fmt;

/// The attributes and style properties that paint a colour
const COLOUR_PROPERTIES: [&str; 6] = [
    "fill",
    "stroke",
    "stop-color",
    "color",
    "flood-color",
    "lighting-color",
];

/// The properties that name a font: the family, or the shorthand that holds it
const FONT_PROPERTIES: [&str; 2] = ["font-family", "font"];

/// Elements an SVG nests at most
pub const DEPTH_MAX: usize = 64;

/// How a page shows a figure
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shown {
    /// Its text inlined into the page with `--8<--`
    Inlined,
    /// As an image: `![...](x.svg)` or `<img src="x.svg">`
    Image,
}

/// One SVG a page shows
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownFigure {
    /// Its path from the project root, `/` separators: `docs/figures/x.svg`
    pub path: String,
    /// How the page shows it
    pub shown: Shown,
}

/// The SVGs `text`, the page `page` under the docs folder `docs`, shows, in page order.
///
/// An include (`--8<-- "path"`) names its file from the project root, as written. An image names it relative to
/// the page, or from the docs folder when it starts with `/`; its `#fragment` and `?query` are dropped, and an
/// image of another site or a `data:` URL is left out. Images inside a fence are the fence's text.
pub fn shown(page: &str, text: &str, docs: &str) -> Vec<ShownFigure> {
    let page_dir = page.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(path) = include(trimmed)
            && is_svg(path)
        {
            out.push(ShownFigure {
                path: path.to_owned(),
                shown: Shown::Inlined,
            });
            continue;
        }
        if let Some((ch, len)) = fence {
            if trimmed.len() >= len && trimmed.chars().all(|c| c == ch) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = fence_opening(trimmed) {
            fence = Some(open);
            continue;
        }
        for url in image_urls(line) {
            if let Some(path) = image_path(url, page_dir, docs) {
                out.push(ShownFigure {
                    path,
                    shown: Shown::Image,
                });
            }
        }
    }
    out
}

/// The file an include line names, its `:section` dropped
fn include(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix("--8<--")?.trim();
    let quoted = rest.strip_prefix('"')?;
    let path = &quoted[..quoted.find('"')?];
    Some(path.split_once(':').map_or(path, |(path, _)| path))
}

fn is_svg(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("svg"))
}

/// The character and length of the fence `trimmed` opens
pub(crate) fn fence_opening(trimmed: &str) -> Option<(char, usize)> {
    let ch = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = trimmed.chars().take_while(|c| *c == ch).count();
    let info = &trimmed[len..];
    (len >= 3 && !(ch == '`' && info.contains('`'))).then_some((ch, len))
}

/// The URLs of a line's images: `![alt](url "title")` and `<img src="url">`
fn image_urls(line: &str) -> Vec<&str> {
    let mut urls = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find("![") {
        rest = &rest[at + 2..];
        let Some(close) = rest.find("](") else { break };
        let target = &rest[close + 2..];
        let end = target
            .find(|c: char| c == ')' || c.is_whitespace())
            .unwrap_or(target.len());
        urls.push(target[..end].trim_matches(['<', '>']));
        rest = &target[end..];
    }
    let mut rest = line;
    while let Some(at) = rest.find("<img") {
        rest = &rest[at + 4..];
        let tag = &rest[..rest.find('>').unwrap_or(rest.len())];
        if let Some(value) = attribute_in(tag, "src") {
            urls.push(value);
        }
    }
    urls
}

/// The value of attribute `name` in a tag's text, quoted with `"` or `'`
pub(crate) fn attribute_in<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before_ok = rest[..at]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
        rest = &rest[at + name.len()..];
        let Some(after) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let after = after.trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let value = &after[1..];
        let end = value.find(quote)?;
        if before_ok {
            return Some(&value[..end]);
        }
    }
}

/// An image URL as a path from the project root, when it names an SVG of the book
fn image_path(url: &str, page_dir: &str, docs: &str) -> Option<String> {
    if url.contains("://") || url.starts_with("data:") || url.starts_with('#') {
        return None;
    }
    let url = url.split(['#', '?']).next().unwrap_or_default();
    if !is_svg(url) {
        return None;
    }
    let (base, rel) = match url.strip_prefix('/') {
        Some(rel) => ("", rel),
        None => (page_dir, url),
    };
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let docs = docs.trim_start_matches("./").trim_end_matches('/');
    Some(if docs.is_empty() || docs == "." {
        parts.join("/")
    } else {
        format!("{docs}/{}", parts.join("/"))
    })
}

/// A literal colour in an SVG
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Literal {
    /// Its line, counted from 1
    pub line: usize,
    /// The attribute or style property: `fill`, `stop-color`
    pub property: String,
    /// The colour as written: `#fff`, `black`
    pub value: String,
}

/// What in an SVG keeps it from following the page's scheme and font, and whether it names itself
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawing {
    /// Its literal colours: a `fill`, `stroke`, `stop-color` (and the other colour properties) other than
    /// `none`, `currentColor`, `inherit`, a `url(...)` or a `var(...)`, as an attribute, in a `style` attribute or
    /// in a `<style>` element
    pub colours: Vec<Literal>,
    /// The lines that name a font: a `font-family` attribute, or `font-family` or `font` in a style
    pub fonts: Vec<usize>,
    /// Whether its `<svg>` carries a non-empty `aria-label`, or holds a non-empty `<title>` and `<desc>`
    pub labelled: bool,
}

/// Why a text is no SVG
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgError {
    /// The line, counted from 1
    pub line: usize,
    /// What is wrong
    pub what: &'static str,
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

impl std::error::Error for SvgError {}

/// One tag of an SVG being read
pub(crate) struct Tag<'a> {
    pub(crate) name: &'a str,
    pub(crate) attributes: Vec<(&'a str, &'a str, usize)>,
    pub(crate) closes: bool,
    pub(crate) empty: bool,
}

/// Reads an SVG's colours, fonts and label (see [`Drawing`])
///
/// # Errors
///
/// A comment, tag or attribute is not closed, the first element is no `<svg>`, or elements nest deeper than
/// [`DEPTH_MAX`].
pub fn read(text: &str) -> Result<Drawing, SvgError> {
    let mut reader = Reader {
        lines: LineIndex::new(text),
        drawing: Drawing::default(),
        stack: Vec::new(),
        root_seen: false,
        title: false,
        desc: false,
        child_text: String::new(),
    };
    let mut at = 0;
    while at < text.len() {
        at += reader.step(&text[at..], at)?;
    }
    if !reader.root_seen {
        return Err(SvgError {
            line: 1,
            what: "no <svg> element",
        });
    }
    reader.drawing.labelled |= reader.title && reader.desc;
    Ok(reader.drawing)
}

/// The state of [`read`] between the parts of an SVG
struct Reader<'a> {
    lines: LineIndex,
    drawing: Drawing,
    /// The open elements, by local name
    stack: Vec<&'a str>,
    root_seen: bool,
    /// Whether the root holds a non-empty `<title>`, and a non-empty `<desc>`
    title: bool,
    desc: bool,
    /// The text of the root's open direct child
    child_text: String,
}

impl<'a> Reader<'a> {
    /// Reads the part at the start of `rest` (byte `at` of the SVG); returns its length
    fn step(&mut self, rest: &'a str, at: usize) -> Result<usize, SvgError> {
        let line = self.lines.line(at);
        let err = |what| SvgError { line, what };
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            self.text(&rest[..end], at);
            return Ok(end);
        }
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let end = body
                .find("]]>")
                .ok_or_else(|| err("a CDATA section is not closed"))?;
            self.text(&body[..end], at + 9);
            return Ok(9 + end + 3);
        }
        let skip = [("<!--", "-->"), ("<?", "?>"), ("<!", ">")]
            .into_iter()
            .find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = skip {
            let end = rest[open.len()..]
                .find(close)
                .ok_or_else(|| err("a comment or declaration is not closed"))?;
            return Ok(open.len() + end + close.len());
        }
        let (tag, len) =
            parse_tag(rest, at, &self.lines).ok_or_else(|| err("a tag is not closed"))?;
        if tag.closes {
            self.close();
        } else {
            self.open(&tag).map_err(err)?;
        }
        Ok(len)
    }

    /// An element's end tag
    fn close(&mut self) {
        if self.stack.len() == 2 {
            let filled = !self.child_text.trim().is_empty();
            match self.stack[1] {
                "title" => self.title |= filled,
                "desc" => self.desc |= filled,
                _ => {}
            }
        }
        self.stack.pop();
    }

    /// An element's start tag, or an empty element
    fn open(&mut self, tag: &Tag<'a>) -> Result<(), &'static str> {
        let local = tag.name.rsplit(':').next().unwrap_or(tag.name);
        if !self.root_seen {
            if local != "svg" {
                return Err("the first element is no <svg>");
            }
            self.root_seen = true;
            self.drawing.labelled = tag
                .attributes
                .iter()
                .any(|(name, value, _)| *name == "aria-label" && !value.trim().is_empty());
        }
        if self.stack.len() == 1 {
            self.child_text.clear();
        }
        for (name, value, line) in &tag.attributes {
            if *name == "style" {
                declarations(value, *line, &mut self.drawing);
            } else {
                property(name, value, *line, &mut self.drawing);
            }
        }
        if !tag.empty {
            if self.stack.len() >= DEPTH_MAX {
                return Err("elements nest too deep");
            }
            self.stack.push(local);
        }
        Ok(())
    }

    /// Text between tags (byte `at` of the SVG): a `<style>` element's rules, or the text of a direct child of
    /// the root
    fn text(&mut self, text: &str, at: usize) {
        if self.stack.last() == Some(&"style") {
            let text = blank_comments(text);
            let mut offset = 0;
            for block in text.split_inclusive(['{', '}']) {
                if let Some(body) = block.strip_suffix('}') {
                    let lead = body.len() - body.trim_start().len();
                    declarations(body, self.lines.line(at + offset + lead), &mut self.drawing);
                }
                offset += block.len();
            }
        } else if self.stack.len() >= 2 {
            self.child_text.push_str(text);
        }
    }
}

/// A CSS text with its `/* ... */` comments blanked, its line breaks kept so offsets keep their lines
fn blank_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let end = rest[start + 2..]
            .find("*/")
            .map_or(rest.len(), |e| start + 2 + e + 2);
        out.extend(
            rest[start..end]
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' }),
        );
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The declarations of a style (`fill: #fff; stroke: none`)
fn declarations(style: &str, line: usize, drawing: &mut Drawing) {
    for declaration in style.split(';') {
        if let Some((name, value)) = declaration.split_once(':') {
            property(name.trim(), value.trim(), line, drawing);
        }
    }
}

/// One attribute or style property
fn property(name: &str, value: &str, line: usize, drawing: &mut Drawing) {
    let name = name.to_ascii_lowercase();
    if FONT_PROPERTIES.contains(&name.as_str()) {
        drawing.fonts.push(line);
    } else if COLOUR_PROPERTIES.contains(&name.as_str()) && is_literal_colour(value) {
        drawing.colours.push(Literal {
            line,
            property: name,
            value: value.to_owned(),
        });
    }
}

/// Whether a colour value names a colour rather than the page's (`none`, `currentColor`, a variable)
fn is_literal_colour(value: &str) -> bool {
    let value = value
        .trim()
        .trim_end_matches("!important")
        .trim()
        .to_ascii_lowercase();
    let neutral = [
        "none",
        "currentcolor",
        "inherit",
        "context-fill",
        "context-stroke",
    ];
    !(value.is_empty()
        || neutral.contains(&value.as_str())
        || value.starts_with("url(")
        || value.starts_with("var("))
}

/// A tag at the start of `text` (which starts with `<`), and its length; `None` when it is not closed
pub(crate) fn parse_tag<'a>(
    text: &'a str,
    at: usize,
    lines: &LineIndex,
) -> Option<(Tag<'a>, usize)> {
    let closes = text[1..].starts_with('/');
    let mut i = if closes { 2 } else { 1 };
    let name_len = text[i..]
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(text.len() - i);
    let name = &text[i..i + name_len];
    i += name_len;
    let mut attributes = Vec::new();
    loop {
        let rest = &text[i..];
        let skipped = rest.len() - rest.trim_start().len();
        i += skipped;
        let rest = &text[i..];
        if rest.starts_with("/>") {
            let tag = Tag {
                name,
                attributes,
                closes,
                empty: true,
            };
            return Some((tag, i + 2));
        }
        if rest.starts_with('>') {
            let tag = Tag {
                name,
                attributes,
                closes,
                empty: false,
            };
            return Some((tag, i + 1));
        }
        let name_len =
            rest.find(|c: char| c == '=' || c.is_whitespace() || c == '>' || c == '/')?;
        if name_len == 0 {
            return None;
        }
        let attr = &rest[..name_len];
        let line = lines.line(at + i);
        i += name_len;
        let rest = &text[i..];
        let after = rest.trim_start();
        let Some(value_part) = after.strip_prefix('=') else {
            attributes.push((attr, "", line));
            continue;
        };
        i += rest.len() - after.len() + 1;
        let value_part_trimmed = value_part.trim_start();
        i += value_part.len() - value_part_trimmed.len();
        let quote = value_part_trimmed
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'')?;
        let end = value_part_trimmed[1..].find(quote)?;
        attributes.push((attr, &value_part_trimmed[1..=end], line));
        i += end + 2;
    }
}

/// The line of each byte offset of a text
pub(crate) struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub(crate) fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Self { starts }
    }

    /// The line, counted from 1, of byte `offset`
    pub(crate) fn line(&self, offset: usize) -> usize {
        self.starts.partition_point(|start| *start <= offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown_paths(page: &str, text: &str) -> Vec<(String, Shown)> {
        shown(page, text, "docs")
            .into_iter()
            .map(|f| (f.path, f.shown))
            .collect()
    }

    #[test]
    fn includes_and_images_are_found_from_the_root() {
        let text = "Text.\n\n<figure class=\"vz-figure\" markdown=\"0\">\n--8<-- \"docs/figures/a.svg\"\n</figure>\n\n\
                    ![A drawing](../assets/b.svg){ width=\"300\" } and ![logo](/assets/logo.svg#only-light)\n\
                    <img alt=\"c\" src='img/c.svg'> ![png](x.png) ![web](https://example.com/w.svg)\n\
                    --8<-- \"docs/generated/t.txt\"\n";
        assert_eq!(
            shown_paths("basic/methods.md", text),
            [
                ("docs/figures/a.svg".to_owned(), Shown::Inlined),
                ("docs/assets/b.svg".to_owned(), Shown::Image),
                ("docs/assets/logo.svg".to_owned(), Shown::Image),
                ("docs/basic/img/c.svg".to_owned(), Shown::Image),
            ]
        );
    }

    #[test]
    fn an_image_inside_a_fence_is_its_text_but_an_include_is_not() {
        let text = "````markdown\n![x](a.svg)\n```text\n--8<-- \"docs/b.svg\"\n```\n````\n";
        assert_eq!(
            shown_paths("index.md", text),
            [("docs/b.svg".to_owned(), Shown::Inlined)]
        );
    }

    #[test]
    fn a_figure_of_classes_with_a_label_passes() {
        let svg = "<?xml version=\"1.0\"?>\n<!-- a comment with <tags> -->\n\
                   <svg class=\"vz-svg\" viewBox=\"0 0 10 10\" role=\"img\" aria-label=\"A box\" xmlns=\"http://www.w3.org/2000/svg\">\n\
                   <rect class=\"tint-blue\" fill=\"none\"/><path d=\"M0 0\" stroke=\"currentColor\"/>\n\
                   <path fill=\"url(#g)\" style=\"stroke: var(--x)\"/></svg>\n";
        assert_eq!(
            read(svg),
            Ok(Drawing {
                colours: vec![],
                fonts: vec![],
                labelled: true
            })
        );
    }

    #[test]
    fn literal_colours_and_fonts_are_found_with_their_lines() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n\
                   <style>/* fill: red */ .a { fill: #c00; stroke:none }\n text { font-family: Helvetica }</style>\n\
                   <rect fill=\"white\"\n stroke=\"#333\"/>\n\
                   <text font-family=\"Helvetica\" style=\"fill:black;stroke:none\">x</text>\n\
                   <linearGradient><stop stop-color=\"#fff\"/></linearGradient></svg>";
        let d = read(svg).unwrap();
        let colours: Vec<(usize, &str, &str)> = d
            .colours
            .iter()
            .map(|l| (l.line, l.property.as_str(), l.value.as_str()))
            .collect();
        assert_eq!(
            colours,
            [
                (2, "fill", "#c00"),
                (4, "fill", "white"),
                (5, "stroke", "#333"),
                (6, "fill", "black"),
                (7, "stop-color", "#fff"),
            ]
        );
        assert_eq!(d.fonts, [3, 6]);
        assert!(!d.labelled);
    }

    #[test]
    fn a_title_and_a_desc_label_a_figure_but_one_alone_does_not() {
        let both = "<svg><title>Box</title><desc>A <tspan>box</tspan>.</desc><g><title>inner</title></g></svg>";
        assert!(read(both).unwrap().labelled);
        let title = "<svg><title>Box</title><g><desc>not the root's</desc></g></svg>";
        assert!(!read(title).unwrap().labelled);
        let empty = "<svg aria-label=\" \"><title> </title><desc>x</desc></svg>";
        assert!(!read(empty).unwrap().labelled);
    }

    #[test]
    fn a_malformed_svg_is_refused_with_its_line() {
        let error = |text: &str| read(text).unwrap_err().to_string();
        assert_eq!(
            error("<svg>\n<rect fill=\"red/></svg>"),
            "line 2: a tag is not closed"
        );
        assert_eq!(
            error("<html></html>"),
            "line 1: the first element is no <svg>"
        );
        assert_eq!(
            error("<svg><!-- open"),
            "line 1: a comment or declaration is not closed"
        );
        assert_eq!(error("just text"), "line 1: no <svg> element");
        let deep = format!("<svg>{}", "<g>".repeat(DEPTH_MAX));
        assert_eq!(error(&deep), "line 1: elements nest too deep");
    }
}
