//! The files a book serves beside its pages.
//!
//! They are the stylesheets and scripts of the cards, code, review marks, figures, search clear button, terminal
//! recordings, comments on a selection and command copy buttons, with the asciinema-player the recordings' script loads. `vz` writes them into the book's docs folder at every build; they never belong in git. The book registers
//! them in `zensical.toml`:
//!
//! ```toml
//! [project]
//! extra_css = ["stylesheets/vz-refs.css", "stylesheets/vz-code.css", "stylesheets/vz-review.css", "stylesheets/vz-figures.css", "stylesheets/vz-search-clear.css", "stylesheets/vz-casts.css", "stylesheets/vz-comments.css", "stylesheets/vz-copy.css"]
//! extra_javascript = ["javascripts/vz-refs.js", "javascripts/vz-review.js", "javascripts/vz-search-clear.js", "javascripts/vz-casts.js", "javascripts/vz-comments.js"]
//! ```
//!
//! The player's script, stylesheet and licence ([`PLAYER_SCRIPT`], [`PLAYER_CSS`], [`PLAYER_LICENSE`]) are not
//! registered: the recordings' script loads the first two on a page that plays a recording.
//!
//! The classes the stylesheet styles are those the cards ([`crate::cards`]) and the Python extensions write: `vz-ref`, `vz-term`, `vz-code`,
//! `vz-file`, `vz-cards`, `vz-card` and its parts, `vz-gloss`; a reference names its card in `data-vz-card`.

/// One file a book serves
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asset {
    /// Where it goes when the book names no other place, relative to the docs folder
    pub path: &'static str,
    /// What it is, for a report: `the cards' stylesheet`
    pub what: &'static str,
    /// Its text
    pub text: &'static str,
}

/// The cards' stylesheet: hidden until the script opens one, colours from the theme's variables
pub const CARD_CSS: Asset = Asset {
    path: "stylesheets/vz-refs.css",
    what: "the cards' stylesheet",
    text: include_str!("../assets/vz-refs.css"),
};

/// The script that opens a reference's card beside it on hover, keyboard focus and a first tap
pub const CARD_SCRIPT: Asset = Asset {
    path: "javascripts/vz-refs.js",
    what: "the cards' script",
    text: include_str!("../assets/vz-refs.js"),
};

/// The code colours: GitHub's palette over Pygments' token classes, light and dark
pub const CODE_CSS: Asset = Asset {
    path: "stylesheets/vz-code.css",
    what: "the code colours",
    text: include_str!("../assets/vz-code.css"),
};

/// The proofreading badge and the review marks ([`crate::review`]): hidden marks, light and dark palettes
pub const REVIEW_CSS: Asset = Asset {
    path: "stylesheets/vz-review.css",
    what: "the review marks' stylesheet",
    text: include_str!("../assets/vz-review.css"),
};

/// The script that turns the review marks on and off: the page's button and the `r` key, kept in localStorage
pub const REVIEW_SCRIPT: Asset = Asset {
    path: "javascripts/vz-review.js",
    what: "the review marks' script",
    text: include_str!("../assets/vz-review.js"),
};

/// The figures' classes and their light and dark tokens: inlined SVGs that carry classes, never colours or fonts
pub const FIGURES_CSS: Asset = Asset {
    path: "stylesheets/vz-figures.css",
    what: "the figures' stylesheet",
    text: include_str!("../assets/vz-figures.css"),
};

/// The button that clears the search highlight: colours from the theme's variables
pub const SEARCH_CLEAR_CSS: Asset = Asset {
    path: "stylesheets/vz-search-clear.css",
    what: "the search clear stylesheet",
    text: include_str!("../assets/vz-search-clear.css"),
};

/// The script that clears the search highlight and `?h=` on Esc or a click on its button
pub const SEARCH_CLEAR_SCRIPT: Asset = Asset {
    path: "javascripts/vz-search-clear.js",
    what: "the search clear script",
    text: include_str!("../assets/vz-search-clear.js"),
};

/// The terminal recordings' stylesheet: the figure, and the player's colours from the page's code colours
pub const CASTS_CSS: Asset = Asset {
    path: "stylesheets/vz-casts.css",
    what: "the recordings' stylesheet",
    text: include_str!("../assets/vz-casts.css"),
};

/// The script that swaps the player in for a recording's transcript once it comes into view
pub const CASTS_SCRIPT: Asset = Asset {
    path: "javascripts/vz-casts.js",
    what: "the recordings' script",
    text: include_str!("../assets/vz-casts.js"),
};

/// The buttons beside a selection, the review's counter and its panel: pills, colours from the theme's variables
pub const COMMENTS_CSS: Asset = Asset {
    path: "stylesheets/vz-comments.css",
    what: "the comments' stylesheet",
    text: include_str!("../assets/vz-comments.css"),
};

/// The script that offers "Comment" and "Suggest a change" on a selection and keeps the review ([`crate::comments`])
pub const COMMENTS_SCRIPT: Asset = Asset {
    path: "javascripts/vz-comments.js",
    what: "the comments' script",
    text: include_str!("../assets/vz-comments.js"),
};

/// The per-command copy buttons of a shell session: the icon, shown on the block's hover
pub const COPY_CSS: Asset = Asset {
    path: "stylesheets/vz-copy.css",
    what: "the command copy buttons' stylesheet",
    text: include_str!("../assets/vz-copy.css"),
};

/// The script that gives each command of a shell session with two or more its own copy button
pub const COPY_SCRIPT: Asset = Asset {
    path: "javascripts/vz-copy.js",
    what: "the command copy buttons' script",
    text: include_str!("../assets/vz-copy.js"),
};

/// The asciinema-player release the kit vendors (`assets/asciinema-player`, Apache-2.0)
pub const PLAYER_VERSION: &str = "3.18.0";

/// The asciinema-player's script, its npm package's `dist/bundle/asciinema-player.min.js`
pub const PLAYER_SCRIPT: Asset = Asset {
    path: "javascripts/vz-asciinema-player.js",
    what: "the asciinema-player's script",
    text: concat!(
        "/* vz: asciinema-player 3.18.0 (Apache-2.0, vz-asciinema-player.LICENSE.txt), written by `vz` (do not edit) */\n",
        include_str!("../assets/asciinema-player/asciinema-player.min.js")
    ),
};

/// The asciinema-player's stylesheet, its npm package's `dist/bundle/asciinema-player.css`
pub const PLAYER_CSS: Asset = Asset {
    path: "stylesheets/vz-asciinema-player.css",
    what: "the asciinema-player's stylesheet",
    text: concat!(
        "/* vz: asciinema-player 3.18.0 (Apache-2.0, ../javascripts/vz-asciinema-player.LICENSE.txt), written by `vz` (do not edit) */\n",
        include_str!("../assets/asciinema-player/asciinema-player.css")
    ),
};

/// The asciinema-player's licence, served beside its script
pub const PLAYER_LICENSE: Asset = Asset {
    path: "javascripts/vz-asciinema-player.LICENSE.txt",
    what: "the asciinema-player's licence",
    text: concat!(
        "vz: the licence of asciinema-player 3.18.0 (vz-asciinema-player.js and .css), written by `vz` (do not edit)\n\n",
        include_str!("../assets/asciinema-player/LICENSE")
    ),
};

/// Every asset, in the order a report lists them
pub const ALL: [Asset; 17] = [
    CARD_CSS,
    CARD_SCRIPT,
    CODE_CSS,
    REVIEW_CSS,
    REVIEW_SCRIPT,
    FIGURES_CSS,
    SEARCH_CLEAR_CSS,
    SEARCH_CLEAR_SCRIPT,
    CASTS_CSS,
    CASTS_SCRIPT,
    COMMENTS_CSS,
    COMMENTS_SCRIPT,
    COPY_CSS,
    COPY_SCRIPT,
    PLAYER_SCRIPT,
    PLAYER_CSS,
    PLAYER_LICENSE,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_asset_says_it_is_written_by_vz() {
        for a in ALL {
            let first = a.text.lines().next().unwrap_or_default();
            assert!(first.contains("vz:"), "{}: {first}", a.path);
            assert!(a.text.contains("(do not edit)"), "{}", a.path);
            for old in ["spl-", "spl_", "`spl", "--sl-"] {
                assert!(!a.text.contains(old), "{} names {old}", a.path);
            }
        }
    }

    #[test]
    fn the_stylesheet_styles_what_the_script_toggles() {
        let script = CARD_SCRIPT.text;
        assert!(script.contains("a.vz-ref[data-vz-card]"));
        assert!(script.contains("\"data-vz-card\""));
        assert!(script.contains("\"vz-open\""));
        assert!(script.contains(".vz-cards"));
        for class in [".vz-ref", ".vz-card.vz-open", ".vz-cards"] {
            assert!(
                CARD_CSS.text.contains(class),
                "the stylesheet lacks {class}"
            );
        }
    }

    #[test]
    fn the_stylesheet_styles_every_class_of_a_card() {
        for class in [
            "vz-ref",
            "vz-term",
            "vz-code",
            "vz-file",
            "vz-cards",
            "vz-card",
            "vz-card-head",
            "vz-card-src",
            "vz-card-doc",
            "vz-card-where",
            "vz-card-links",
            "vz-card-more",
            "vz-gloss",
        ] {
            assert!(
                CARD_CSS.text.contains(&format!(".{class}")),
                "the stylesheet lacks .{class}"
            );
        }
    }

    #[test]
    fn the_review_stylesheet_styles_what_the_script_and_extension_write() {
        let script = REVIEW_SCRIPT.text;
        for name in [
            "\"vz-review-on\"",
            "\"vz-review-ready\"",
            "button.vz-review-toggle",
            "\"aria-pressed\"",
        ] {
            assert!(script.contains(name), "the script lacks {name}");
        }
        for rule in [
            ".vz-review-on .md-typeset .vz-review-bar",
            ".vz-sidebar-badges",
            "[data-vz-review=\"read\"]",
            "[data-vz-review=\"stale\"]",
            "[data-vz-review=\"partial\"]",
            ".vz-review-ready button.vz-review-badge",
            ".vz-review-badge",
            "[data-md-color-scheme=\"slate\"]",
        ] {
            assert!(
                REVIEW_CSS.text.contains(rule),
                "the stylesheet lacks {rule}"
            );
        }
    }

    #[test]
    fn the_figures_stylesheet_styles_both_schemes_and_every_class() {
        let css = FIGURES_CSS.text;
        for rule in [
            "[data-md-color-scheme=\"default\"]",
            "[data-md-color-scheme=\"slate\"]",
            "--vz-fig-accent-light",
            "--vz-fig-accent-dark",
            "figure.vz-figure figcaption",
        ] {
            assert!(css.contains(rule), "the stylesheet lacks {rule}");
        }
        for class in [
            "small",
            "strong",
            "mono",
            "soft",
            "line",
            "thin",
            "dash",
            "accent-line",
            "head",
            "faint",
            "hatch",
            "hollow",
            "ink",
        ] {
            assert!(
                css.contains(&format!(".{class}")),
                "the stylesheet lacks .{class}"
            );
        }
        for colour in [
            "ink", "blue", "green", "purple", "amber", "teal", "red", "accent",
        ] {
            assert!(
                css.contains(&format!(".tint-{colour} ")),
                "the stylesheet lacks .tint-{colour}"
            );
            if colour != "ink" {
                assert!(
                    css.contains(&format!("text.{colour} ")),
                    "the stylesheet lacks text.{colour}"
                );
                assert!(
                    css.contains(&format!("path.{colour} ")),
                    "the stylesheet lacks path.{colour}"
                );
            }
        }
    }

    #[test]
    fn the_search_clear_stylesheet_styles_the_button_the_script_writes() {
        assert!(SEARCH_CLEAR_SCRIPT.text.contains("\"vz-search-clear\""));
        assert!(SEARCH_CLEAR_CSS.text.contains("button.vz-search-clear"));
    }

    #[test]
    fn the_copy_stylesheet_styles_the_button_the_script_writes() {
        assert!(COPY_SCRIPT.text.contains("\"vz-copy\""));
        assert!(COPY_CSS.text.contains("button.vz-copy"));
    }

    #[test]
    fn the_comments_stylesheet_styles_what_the_script_writes() {
        let script = COMMENTS_SCRIPT.text;
        for class in [
            "vz-comments-pill",
            "vz-comments-primary",
            "vz-comments-bar",
            "vz-comments-counter",
            "vz-comments-panel",
            "vz-comments-head",
            "vz-comments-warn",
            "vz-comments-status",
            "vz-comments-list",
            "vz-comments-item",
            "vz-comments-place",
            "vz-comments-quote",
            "vz-comments-src",
            "vz-comments-label",
            "vz-comments-note",
            "vz-comments-empty",
            "vz-comments-actions",
        ] {
            assert!(
                script.contains(&format!("\"{class}")),
                "the script lacks {class}"
            );
            assert!(
                COMMENTS_CSS.text.contains(&format!(".{class}")),
                "the stylesheet lacks .{class}"
            );
        }
        // the settings' holder the extension writes
        assert!(script.contains("div.vz-comments[data-vz-comments]"));
        assert!(script.contains("[data-vz-src]"));
    }

    #[test]
    fn the_recordings_script_loads_the_player_it_names() {
        let script = CASTS_SCRIPT.text;
        for name in [
            "\"vz-asciinema-player.js\"",
            "\"../stylesheets/vz-asciinema-player.css\"",
            "figure.vz-cast[data-vz-cast]",
            ".vz-cast-transcript",
            "\"vz-cast-player\"",
            "theme: \"vz\"",
        ] {
            assert!(script.contains(name), "the script lacks {name}");
        }
        let dir = |a: &Asset| a.path.rsplit_once('/').map(|(d, _)| d.to_owned());
        assert_eq!(dir(&PLAYER_SCRIPT), dir(&CASTS_SCRIPT));
        assert!(PLAYER_SCRIPT.path.ends_with("/vz-asciinema-player.js"));
        assert_eq!(PLAYER_CSS.path, "stylesheets/vz-asciinema-player.css");
        assert!(PLAYER_SCRIPT.text.contains("var AsciinemaPlayer="));
        for a in [PLAYER_SCRIPT, PLAYER_CSS, PLAYER_LICENSE] {
            let first = a.text.lines().next().unwrap_or_default();
            assert!(first.contains(PLAYER_VERSION), "{}: {first}", a.path);
        }
        assert!(PLAYER_LICENSE.text.contains("Apache License"));
        for rule in [
            "[data-md-color-scheme=\"default\"]",
            "[data-md-color-scheme=\"slate\"]",
            ".vz-cast .ap-player",
            "figure.vz-cast",
            ".vz-cast-player",
        ] {
            assert!(CASTS_CSS.text.contains(rule), "the stylesheet lacks {rule}");
        }
        let css = CASTS_CSS.text;
        for i in 0..16 {
            for rule in [
                format!("--term-color-{i}: var(--vz-ansi-{i});"),
                format!(".vz-ansi-fg{i} {{ color: var(--vz-ansi-{i}); }}"),
                format!(".vz-ansi-bg{i} {{ background-color: var(--vz-ansi-{i}); }}"),
            ] {
                assert!(css.contains(&rule), "the stylesheet lacks {rule}");
            }
            for scheme in css.split("[data-md-color-scheme=").skip(1) {
                assert!(scheme.contains(&format!("--vz-ansi-{i}: #")), "colour {i}");
            }
        }
        for style in ["bold", "faint", "italic", "underline", "strike"] {
            assert!(css.contains(&format!(".vz-ansi-{style} {{")), "{style}");
        }
    }

    #[test]
    fn the_paths_are_distinct_and_named_vz() {
        for a in ALL {
            let name = a.path.rsplit('/').next().unwrap_or_default();
            assert!(name.starts_with("vz-"), "{}", a.path);
        }
        for (i, a) in ALL.iter().enumerate() {
            assert!(ALL[..i].iter().all(|b| b.path != a.path), "{}", a.path);
        }
    }
}
