//! The kit's page blocks: an opening line `/// NAME` with an optional ` | ARGUMENT`, indented `key: value` options,
//! and a closing `///`, each at a line's first column. Blocks inside a fence are the fence's text.

/// The line that closes a block
pub(crate) const CLOSER: &str = "///";

/// A page's lines, numbered from 0, as a block reader takes the rest of them
pub(crate) type Lines<'a> = std::iter::Enumerate<std::str::Lines<'a>>;

/// The blocks of `text` opened by `opener`, in page order: `read` gets each opening line's number (from 1), its
/// argument (empty when there is none) and the lines after it, and takes the block's lines through its closer.
///
/// # Errors
///
/// The first error `read` returns.
pub(crate) fn find<'a, T, E>(
    text: &'a str,
    opener: &str,
    mut read: impl FnMut(usize, &'a str, &mut Lines<'a>) -> Result<T, E>,
) -> Result<Vec<T>, E> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let trimmed = line.trim();
        if let Some((ch, len)) = fence {
            if trimmed.len() >= len && trimmed.chars().all(|c| c == ch) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = crate::figures::fence_opening(trimmed) {
            fence = Some(open);
            continue;
        }
        let Some(argument) = opening(line, opener) else {
            continue;
        };
        out.push(read(index + 1, argument, &mut lines)?);
    }
    Ok(out)
}

/// The argument of an opening line, empty when it has none
fn opening<'a>(line: &'a str, opener: &str) -> Option<&'a str> {
    let rest = line.trim_end().strip_prefix(opener)?;
    if rest.is_empty() {
        return Some("");
    }
    rest.trim_start().strip_prefix('|').map(str::trim)
}

/// Whether `line` closes a block
pub(crate) fn is_closer(line: &str) -> bool {
    line.trim_end() == CLOSER
}

/// An indented `key: value` line, both trimmed
pub(crate) fn option(line: &str) -> Option<(&str, &str)> {
    if !line.starts_with([' ', '\t']) {
        return None;
    }
    let (key, value) = line.trim().split_once(':')?;
    let key = key.trim_end();
    (!key.is_empty() && !key.contains(char::is_whitespace)).then_some((key, value.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(text: &str) -> Vec<(usize, String)> {
        find(text, "/// cast", |line, argument, lines| {
            lines.find(|(_, l)| is_closer(l));
            Ok::<_, ()>((line, argument.to_owned()))
        })
        .unwrap()
    }

    #[test]
    fn finds_openers_outside_fences() {
        let text = "/// cast | a\n///\n```\n/// cast\n```\n/// cast\n///\n/// castle\n  /// cast\n";
        assert_eq!(arguments(text), [(1, "a".to_owned()), (6, String::new())]);
    }

    #[test]
    fn an_option_is_an_indented_key_and_value() {
        assert_eq!(option("    view: power"), Some(("view", "power")));
        assert_eq!(option("\tdim:"), Some(("dim", "")));
        assert_eq!(option("view: power"), None);
        assert_eq!(option("    two words: x"), None);
        assert_eq!(option("    : x"), None);
    }
}
