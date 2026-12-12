//! Terminal escapes in a page's HTML written as styled spans ([`vz_core::ansi`]).
//!
//! A transcript's output keeps its escapes through its `console` fence: Pygments writes them into the code block
//! as text. [`html`] replaces each SGR sequence with the style it sets: the text after it sits in a `span` whose
//! classes name the style (`vz-ansi-fg1`, `vz-ansi-bg4`, `vz-ansi-bold`, ...). The style carries over the tags
//! Pygments writes between tokens and lines, a span closed before each tag and opened again after it, and it ends
//! with its `code` or `pre` element. `vz-casts.css` colours the classes in the page's code colours, light and dark.

use vz_core::ansi::{self, Piece, Refusal, Style};

/// The page's HTML with its escapes written as spans; `None` when it has no escape.
///
/// # Errors
///
/// An escape the page cannot show.
pub fn html(page: &str) -> Result<Option<String>, Refusal> {
    if !page.contains(ansi::ESC) {
        return Ok(None);
    }
    let mut out = String::with_capacity(page.len() + page.len() / 8);
    let mut style = Style::default();
    let mut rest = page;
    while !rest.is_empty() {
        let text_len = rest.find('<').unwrap_or(rest.len());
        let (text, after) = rest.split_at(text_len);
        text_run(text, &mut style, &mut out)?;
        let tag_len = after.find('>').map_or(after.len(), |i| i + 1);
        let (tag, after) = after.split_at(tag_len);
        out.push_str(tag);
        if ends_code(tag) {
            style = Style::default();
        }
        rest = after;
    }
    Ok(Some(out))
}

/// Writes the text between two tags, its escapes applied to `style` and its text in spans of the style
fn text_run(text: &str, style: &mut Style, out: &mut String) -> Result<(), Refusal> {
    for piece in ansi::pieces(text) {
        match piece {
            Piece::Escape(escape) => ansi::apply(style, escape)?,
            Piece::Text(t) if style.is_plain() => out.push_str(t),
            Piece::Text(t) => {
                out.push_str("<span class=\"");
                out.push_str(&classes(style));
                out.push_str("\">");
                out.push_str(t);
                out.push_str("</span>");
            }
        }
    }
    Ok(())
}

/// Whether `tag` closes a code or pre element, where a style ends
fn ends_code(tag: &str) -> bool {
    let name = tag
        .strip_prefix("</")
        .unwrap_or("")
        .trim_end_matches('>')
        .trim();
    name.eq_ignore_ascii_case("code") || name.eq_ignore_ascii_case("pre")
}

/// The classes of a span in `style`
fn classes(style: &Style) -> String {
    let mut out = String::from("vz-ansi");
    if let Some(c) = style.fg {
        out.push_str(" vz-ansi-fg");
        out.push_str(&c.index().to_string());
    }
    if let Some(c) = style.bg {
        out.push_str(" vz-ansi-bg");
        out.push_str(&c.index().to_string());
    }
    for (on, name) in [
        (style.bold, "bold"),
        (style.faint, "faint"),
        (style.italic, "italic"),
        (style.underline, "underline"),
        (style.strike, "strike"),
    ] {
        if on {
            out.push_str(" vz-ansi-");
            out.push_str(name);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_without_escapes_is_left_alone() {
        assert_eq!(html("<pre><code>plain</code></pre>"), Ok(None));
    }

    #[test]
    fn escapes_become_spans_of_their_style() {
        let page = "<pre><span></span><code><span class=\"go\">\x1b[1;32mok\x1b[0m 3.31 \x1b[2mV\x1b[22m\n</span></code></pre>";
        assert_eq!(
            html(page).unwrap().unwrap(),
            "<pre><span></span><code><span class=\"go\"><span class=\"vz-ansi vz-ansi-fg2 vz-ansi-bold\">ok</span> 3.31 <span class=\"vz-ansi vz-ansi-faint\">V</span>\n</span></code></pre>"
        );
    }

    #[test]
    fn a_style_carries_over_tags_and_ends_with_its_block() {
        let page = "<pre><code><span class=\"go\">\x1b[41;97ma\n</span><span class=\"go\">b\x1b[49m c\n</span></code></pre><p>after</p><pre><code>\x1b[3;4;9mx</code></pre><code>y</code>";
        assert_eq!(
            html(page).unwrap().unwrap(),
            "<pre><code><span class=\"go\"><span class=\"vz-ansi vz-ansi-fg15 vz-ansi-bg1\">a\n</span></span><span class=\"go\"><span class=\"vz-ansi vz-ansi-fg15 vz-ansi-bg1\">b</span><span class=\"vz-ansi vz-ansi-fg15\"> c\n</span></span></code></pre><p>after</p><pre><code><span class=\"vz-ansi vz-ansi-italic vz-ansi-underline vz-ansi-strike\">x</span></code></pre><code>y</code>"
        );
    }

    #[test]
    fn an_escape_the_page_cannot_show_is_refused() {
        let e = html("<pre><code>\x1b[2Jx</code></pre>").unwrap_err();
        assert_eq!(
            e.to_string(),
            "`ESC[2J`: no colour or style: a page shows only SGR sequences (`ESC[...m`)"
        );
        let e = html("<pre><code>\x1b[31</code></pre>").unwrap_err();
        assert_eq!(e.to_string(), "`ESC[31`: an unfinished escape sequence");
    }
}
