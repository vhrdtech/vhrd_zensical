//! Outside links tried: each `http` or `https` address fetched, with retries, and remembered while it answered.
//!
//! An address answers when a GET ends in a 2xx status after redirects. A connection error, a timeout, 429 or a 5xx
//! is tried again, waiting longer each time (`Retry-After` when the server sends one). 401, 403, 429 after the
//! last try and 999 mean the server turns robots away: the address is [`Outcome::Refused`], not broken. The
//! [`Cache`] keeps when each address last answered; one that answered within [`Settings::fresh_for`] is not
//! fetched again.
//!
//! Requests run in [`Settings::workers`] threads, at most [`Settings::per_host`] at a time on one host.

use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Addresses the cache holds at most
const CACHE_ENTRIES_MAX: usize = 100_000;

/// Bytes of the cache file read at most
// spirit-level: allow(exact-units-quantity) a byte count passed to take(), next to std's u64 sizes
const CACHE_BYTES_MAX: u64 = 16 << 20;

/// The longest `Retry-After` waited for
const RETRY_AFTER_MAX: Duration = Duration::from_secs(30);

/// The cache file's format
const CACHE_FORMAT: u64 = 1;

/// How the addresses are tried
#[derive(Clone, Debug)]
pub struct Settings {
    /// Threads at most
    pub workers: usize,
    /// Requests at a time on one host at most
    pub per_host: usize,
    /// Tries of one address at most
    pub tries: u32,
    /// The wait before the second try; it doubles with each try after
    pub retry_delay: Duration,
    /// One request's time at most, redirects included
    pub timeout: Duration,
    /// How long an address that answered is not fetched again
    pub fresh_for: Duration,
    /// The time now, since the Unix epoch
    pub now: Duration,
}

impl Settings {
    /// The settings `vz check --links --external` uses, at the time `now` since the Unix epoch
    pub fn new(now: Duration) -> Self {
        Self {
            workers: 8,
            per_host: 2,
            tries: 3,
            retry_delay: Duration::from_secs(1),
            timeout: Duration::from_secs(20),
            fresh_for: Duration::from_hours(7 * 24),
            now,
        }
    }
}

/// How an address answered
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A 2xx status
    Answered,
    /// It answered within the cache's freshness, so it was not fetched
    Cached,
    /// The server turns robots away: 401, 403, 429 or 999
    Refused(u16),
    /// Another status: 404, 410, a 5xx after the last try
    Status(u16),
    /// No answer: the connection, TLS or a timeout failed on the last try
    Failed(String),
}

impl Outcome {
    /// Whether the address is broken: neither answered nor refused robots
    pub fn is_broken(&self) -> bool {
        matches!(self, Self::Status(_) | Self::Failed(_))
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Answered => write!(f, "answered"),
            Self::Cached => write!(f, "answered before"),
            Self::Refused(code) => write!(f, "status {code}: the server turns robots away"),
            Self::Status(code) => write!(f, "status {code}"),
            Self::Failed(why) => write!(f, "no answer: {why}"),
        }
    }
}

/// When each address last answered
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cache {
    /// Address to the time it answered, since the Unix epoch; the file keeps whole seconds
    answered: BTreeMap<String, Duration>,
}

/// Why the cache file cannot be read or written
#[derive(Debug)]
pub enum CacheError {
    /// The file cannot be read or written
    Io {
        /// The file
        path: PathBuf,
        /// Why
        source: std::io::Error,
    },
    /// The file is no JSON
    Json {
        /// The file
        path: PathBuf,
        /// Why
        source: serde_json::Error,
    },
    /// The file is JSON but no cache of this format
    Format {
        /// The file
        path: PathBuf,
    },
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, .. } => write!(f, "the link cache {}", path.display()),
            Self::Json { path, .. } => write!(f, "the link cache {}: delete it", path.display()),
            Self::Format { path } => write!(
                f,
                "the link cache {} is no cache of format {CACHE_FORMAT}: delete it",
                path.display()
            ),
        }
    }
}

impl std::error::Error for CacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Format { .. } => None,
        }
    }
}

impl Cache {
    /// The cache at `path`; an empty one when there is no file
    ///
    /// # Errors
    ///
    /// The file cannot be read, or is no cache of this format.
    pub fn read(path: &Path) -> Result<Self, CacheError> {
        let io = |source| CacheError::Io {
            path: path.to_path_buf(),
            source,
        };
        let format = || CacheError::Format {
            path: path.to_path_buf(),
        };
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(io(e)),
        };
        let mut text = String::new();
        file.take(CACHE_BYTES_MAX)
            .read_to_string(&mut text)
            .map_err(io)?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|source| CacheError::Json {
                path: path.to_path_buf(),
                source,
            })?;
        if value.get("format").and_then(serde_json::Value::as_u64) != Some(CACHE_FORMAT) {
            return Err(format());
        }
        let mut answered = BTreeMap::new();
        if let Some(map) = value.get("answered").and_then(serde_json::Value::as_object) {
            for (url, at) in map.iter().take(CACHE_ENTRIES_MAX) {
                let at = at.as_u64().ok_or_else(format)?;
                answered.insert(url.clone(), Duration::from_secs(at));
            }
        }
        Ok(Self { answered })
    }

    /// Writes the cache to `path`, its folder made when missing, without the addresses no longer fresh at
    /// `settings.now`
    ///
    /// # Errors
    ///
    /// The folder or file cannot be written.
    pub fn write(&self, path: &Path, settings: &Settings) -> Result<(), CacheError> {
        let io = |source| CacheError::Io {
            path: path.to_path_buf(),
            source,
        };
        let answered: serde_json::Map<String, serde_json::Value> = self
            .answered
            .iter()
            .filter(|(_, at)| is_fresh(**at, settings))
            .take(CACHE_ENTRIES_MAX)
            .map(|(url, at)| (url.clone(), at.as_secs().into()))
            .collect();
        let value = serde_json::json!({ "format": CACHE_FORMAT, "answered": answered });
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        std::fs::write(path, format!("{value:#}\n")).map_err(io)
    }
}

/// Whether an address that answered at `at` since the Unix epoch is not fetched again
fn is_fresh(at: Duration, settings: &Settings) -> bool {
    settings.now.saturating_sub(at) < settings.fresh_for
}

/// The addresses of one host that one thread tries in turn
type Lane = Vec<usize>;

/// Tries each of `urls`, those fresh in `cache` excepted, and records in `cache` those that answer: the outcome of
/// each, in the order of `urls`. `progress(done, total)` is called as each fetched address is done.
///
/// # Panics
///
/// `progress` panics: the panic reaches the caller once every thread is done.
pub fn check(
    urls: &[String],
    cache: &mut Cache,
    settings: &Settings,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Vec<Outcome> {
    let mut outcomes: Vec<Option<Outcome>> = urls
        .iter()
        .map(|u| {
            cache
                .answered
                .get(u)
                .filter(|&&at| is_fresh(at, settings))
                .map(|_| Outcome::Cached)
        })
        .collect();
    let mut by_host: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, url) in urls.iter().enumerate() {
        if outcomes[i].is_none() {
            by_host.entry(host(url)).or_default().push(i);
        }
    }
    let total = by_host.values().map(Vec::len).sum();
    let mut lanes: Vec<Lane> = Vec::new();
    for list in by_host.into_values() {
        let n = settings.per_host.max(1).min(list.len());
        let mut host_lanes = vec![Lane::new(); n];
        for (k, i) in list.into_iter().enumerate() {
            host_lanes[k % n].push(i);
        }
        lanes.extend(host_lanes);
    }
    let agent = agent(settings);
    let queue = Mutex::new(lanes);
    let fetched = Mutex::new(Vec::new());
    let done = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..settings.workers.max(1) {
            scope.spawn(|| {
                loop {
                    let lane = queue
                        .lock()
                        .expect("no thread panics holding the queue")
                        .pop();
                    let Some(lane) = lane else { break };
                    for i in lane {
                        let outcome = fetch(&agent, &urls[i], settings);
                        fetched
                            .lock()
                            .expect("no thread panics holding the outcomes")
                            .push((i, outcome));
                        progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
                    }
                }
            });
        }
    });
    for (i, outcome) in fetched.into_inner().expect("the threads are done") {
        if outcome == Outcome::Answered {
            cache
                .answered
                .insert(urls[i].clone(), Duration::from_secs(settings.now.as_secs()));
        }
        outcomes[i] = Some(outcome);
    }
    outcomes
        .into_iter()
        .map(|o| o.expect("every address is cached or fetched"))
        .collect()
}

/// The host part of `url`, for the per-host limit
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

#[expect(
    deprecated,
    reason = "rustls deprecates ring's provider for its lack of post-quantum key exchange, which checking that a public page answers does not need; the other provider, aws-lc-rs, is a cmake build"
)]
fn agent(settings: &Settings) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(settings.timeout))
        .http_status_as_error(false)
        .user_agent("vz-links (vhrd_zensical link check)")
        .build()
        .into()
}

/// One address tried up to `settings.tries` times
fn fetch(agent: &ureq::Agent, url: &str, settings: &Settings) -> Outcome {
    let mut last = Outcome::Failed("not tried".to_owned());
    let mut wait = settings.retry_delay;
    for attempt in 0..settings.tries.max(1) {
        let mut retry_after = None;
        last = match agent.get(url).call() {
            Ok(response) => {
                let code = response.status().as_u16();
                retry_after = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .map(|s| Duration::from_secs(s).min(RETRY_AFTER_MAX));
                match code {
                    200..=299 => return Outcome::Answered,
                    429 => Outcome::Refused(code),
                    500..=599 => Outcome::Status(code),
                    401 | 403 | 999 => return Outcome::Refused(code),
                    _ => return Outcome::Status(code),
                }
            }
            Err(e) => Outcome::Failed(e.to_string()),
        };
        if attempt + 1 < settings.tries {
            std::thread::sleep(retry_after.unwrap_or(wait));
            wait = wait.saturating_mul(2);
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_told_apart_from_the_path() {
        assert_eq!(host("https://github.com/a/b#L1"), "github.com");
        assert_eq!(host("http://example.org"), "example.org");
        assert_eq!(host("https://example.org?x"), "example.org");
    }

    #[test]
    fn the_cache_keeps_only_fresh_addresses_and_refuses_another_format() {
        let dir = std::env::temp_dir().join(format!("vz_links_cache_{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let path = dir.join("vz/links.json");
        assert_eq!(Cache::read(&path).unwrap(), Cache::default());
        let mut settings = Settings::new(Duration::from_secs(1_000_000));
        settings.fresh_for = Duration::from_secs(100);
        let cache = Cache {
            answered: BTreeMap::from([
                (
                    "https://a.example/".to_owned(),
                    Duration::from_secs(999_950),
                ),
                (
                    "https://old.example/".to_owned(),
                    Duration::from_secs(998_999),
                ),
            ]),
        };
        cache.write(&path, &settings).unwrap();
        let read = Cache::read(&path).unwrap();
        assert_eq!(
            read.answered.keys().collect::<Vec<_>>(),
            ["https://a.example/"]
        );
        std::fs::write(&path, "{\"format\": 9}").unwrap();
        assert!(
            Cache::read(&path)
                .unwrap_err()
                .to_string()
                .ends_with("is no cache of format 1: delete it")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_fresh_address_is_not_fetched() {
        let settings = Settings::new(Duration::from_secs(1_000));
        let mut cache = Cache {
            answered: BTreeMap::from([(
                "http://127.0.0.1:9/".to_owned(),
                Duration::from_secs(999),
            )]),
        };
        let out = check(
            &["http://127.0.0.1:9/".to_owned()],
            &mut cache,
            &settings,
            &|_, _| panic!("nothing is fetched"),
        );
        assert_eq!(out, [Outcome::Cached]);
    }
}
