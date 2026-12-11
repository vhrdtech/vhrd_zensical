//! `extra.vz_comments`: where a reader's comment on a selection goes (COMMENT-1).
//!
//! ```toml
//! [project.extra]
//! vz_comments = { github = "OWNER/REPO", labels = ["docs"] }
//! # or
//! vz_comments = { discourse = { url = "https://forum.example", category = "docs" } }
//! ```
//!
//! One target per book. The kit sends nothing: the page's script opens the target's own form, prefilled, and the
//! reader submits it there. `vz` reads the setting from `zensical.toml`, the comments extension from Zensical's
//! configuration as JSON; both go through [`Comments::from_json`].

use serde::Deserialize;
use std::fmt;

/// The comments extension's id in `markdown_extensions`: it marks each block with its source file and line and
/// hands the page's script this setting
pub const EXTENSION: &str = "vhrd_zensical.comments";

/// The setting's key under `extra`
pub const KEY: &str = "vz_comments";

/// Labels a GitHub target names at most
pub const LABELS_MAX: usize = 10;

/// Characters of a label, a repository or a category at most
pub const NAME_CHARS_MAX: usize = 100;

/// Where comments go
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A new issue in a GitHub repository
    Github {
        /// `OWNER/REPO`
        repo: String,
        /// Labels the new issue carries
        labels: Vec<String>,
    },
    /// A new topic on a Discourse forum
    Discourse {
        /// The forum's address, `https://forum.example`, without a trailing slash
        url: String,
        /// The category the topic goes in, by slug or name
        category: Option<String>,
    },
}

/// The book's `extra.vz_comments`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comments {
    /// Where comments go
    pub target: Target,
}

/// The setting as written
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    github: Option<String>,
    labels: Option<Vec<String>>,
    discourse: Option<RawDiscourse>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDiscourse {
    url: String,
    category: Option<String>,
}

/// Why `extra.vz_comments` cannot be used
#[derive(Debug)]
pub enum CommentsError {
    /// It is no table of the known keys and types
    Shape(serde_json::Error),
    /// It names both targets
    Both,
    /// It names no target
    Neither,
    /// `github` is not `OWNER/REPO`
    Repo(String),
    /// A label is empty, too long, or holds a comma
    Label(String),
    /// More than [`LABELS_MAX`] labels
    TooManyLabels,
    /// `labels` without `github`
    LabelsWithoutGithub,
    /// The forum's address is not an `https://` or `http://` address without a query or fragment
    Url(String),
    /// The category is empty or too long
    Category(String),
}

impl fmt::Display for CommentsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shape(e) => write!(f, "extra.{KEY}: {e}"),
            Self::Both => write!(
                f,
                "extra.{KEY} names both github and discourse: one target per book"
            ),
            Self::Neither => write!(f, "extra.{KEY} names no target: set github or discourse"),
            Self::Repo(r) => write!(f, "extra.{KEY}.github {r:?} is not OWNER/REPO"),
            Self::Label(l) => write!(
                f,
                "extra.{KEY}.labels: {l:?} is empty, longer than {NAME_CHARS_MAX} characters, or holds a comma"
            ),
            Self::TooManyLabels => write!(f, "extra.{KEY}.labels: more than {LABELS_MAX}"),
            Self::LabelsWithoutGithub => write!(f, "extra.{KEY}.labels needs github"),
            Self::Url(u) => write!(
                f,
                "extra.{KEY}.discourse.url {u:?} is not an https:// address without a query or fragment"
            ),
            Self::Category(c) => write!(
                f,
                "extra.{KEY}.discourse.category {c:?} is empty or longer than {NAME_CHARS_MAX} characters"
            ),
        }
    }
}

impl std::error::Error for CommentsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Shape(e) => Some(e),
            _ => None,
        }
    }
}

/// A GitHub owner or repository name: letters, digits, `-`, `_` and `.`, not `.` or `..`
fn github_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_CHARS_MAX
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn plain_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= NAME_CHARS_MAX
}

/// The forum's address without a trailing slash, when it is an `https://` or `http://` address with a host and no
/// query, fragment or whitespace
fn forum_url(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split('/').next().unwrap_or_default();
    let clean = !host.is_empty()
        && !url.contains(['?', '#'])
        && !url.chars().any(char::is_whitespace)
        && url.len() <= 2 * NAME_CHARS_MAX;
    clean.then(|| url.trim_end_matches('/').to_owned())
}

impl Comments {
    /// The setting from its JSON form; `vz` turns the TOML table into it first
    ///
    /// # Errors
    ///
    /// The value is no table of the known keys, names no target or both, or a value is malformed.
    pub fn from_json(value: serde_json::Value) -> Result<Self, CommentsError> {
        let raw: Raw = serde_json::from_value(value).map_err(CommentsError::Shape)?;
        let target = match (raw.github, raw.discourse) {
            (Some(_), Some(_)) => return Err(CommentsError::Both),
            (None, None) => return Err(CommentsError::Neither),
            (Some(repo), None) => {
                let ok = repo
                    .split_once('/')
                    .is_some_and(|(o, r)| github_name(o) && github_name(r));
                if !ok {
                    return Err(CommentsError::Repo(repo));
                }
                let labels = raw.labels.unwrap_or_default();
                if labels.len() > LABELS_MAX {
                    return Err(CommentsError::TooManyLabels);
                }
                if let Some(bad) = labels.iter().find(|l| !plain_name(l) || l.contains(',')) {
                    return Err(CommentsError::Label(bad.clone()));
                }
                Target::Github { repo, labels }
            }
            (None, Some(d)) => {
                if raw.labels.is_some() {
                    return Err(CommentsError::LabelsWithoutGithub);
                }
                let url = forum_url(&d.url).ok_or(CommentsError::Url(d.url))?;
                if let Some(c) = d.category.as_ref().filter(|c| !plain_name(c)) {
                    return Err(CommentsError::Category(c.clone()));
                }
                Target::Discourse {
                    url,
                    category: d.category,
                }
            }
        };
        Ok(Self { target })
    }

    /// The setting from its JSON text
    ///
    /// # Errors
    ///
    /// As [`Comments::from_json`], and text that is no JSON.
    pub fn from_json_text(text: &str) -> Result<Self, CommentsError> {
        Self::from_json(serde_json::from_str(text).map_err(CommentsError::Shape)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn github_with_labels() {
        let c = Comments::from_json(json!({"github": "o-1/r.x", "labels": ["docs", "from book"]}))
            .unwrap();
        assert_eq!(
            c.target,
            Target::Github {
                repo: "o-1/r.x".into(),
                labels: vec!["docs".into(), "from book".into()]
            }
        );
    }

    #[test]
    fn discourse_loses_its_trailing_slash() {
        let c = Comments::from_json(
            json!({"discourse": {"url": "https://forum.example/", "category": "docs"}}),
        )
        .unwrap();
        assert_eq!(
            c.target,
            Target::Discourse {
                url: "https://forum.example".into(),
                category: Some("docs".into())
            }
        );
    }

    #[test]
    fn malformed_settings_are_refused() {
        let refused = [
            (json!("o/r"), "extra.vz_comments: invalid type"),
            (
                json!({"github": "o/r", "label": []}),
                "unknown field `label`",
            ),
            (json!({}), "names no target"),
            (
                json!({"github": "o/r", "discourse": {"url": "https://f.x"}}),
                "both",
            ),
            (json!({"github": "o"}), "not OWNER/REPO"),
            (json!({"github": "o/r/x"}), "not OWNER/REPO"),
            (json!({"github": "o/.."}), "not OWNER/REPO"),
            (json!({"github": "o/r", "labels": ["a,b"]}), "comma"),
            (json!({"github": "o/r", "labels": [""]}), "empty"),
            (
                json!({"github": "o/r", "labels": vec!["a"; 11]}),
                "more than 10",
            ),
            (
                json!({"discourse": {"url": "https://f.x"}, "labels": ["a"]}),
                "needs github",
            ),
            (json!({"discourse": {"url": "ftp://f.x"}}), "https://"),
            (json!({"discourse": {"url": "https://f.x/?a=1"}}), "query"),
            (json!({"discourse": {"url": "https://"}}), "https://"),
            (
                json!({"discourse": {"url": "https://f.x", "category": " "}}),
                "category",
            ),
        ];
        for (value, says) in refused {
            let e = Comments::from_json(value.clone()).unwrap_err().to_string();
            assert!(e.contains(says), "{value}: {e}");
        }
    }

    #[test]
    fn json_text_that_does_not_parse_is_refused() {
        assert!(matches!(
            Comments::from_json_text("{"),
            Err(CommentsError::Shape(_))
        ));
    }
}
