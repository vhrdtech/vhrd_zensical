//! The outside links tried against a local HTTP server.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use vz_links::external::{Cache, Outcome, Settings, check};

/// Serves on a local port until the test ends: `/ok` 200, `/gone` 404, `/robots` 403, `/busy` 429 every time,
/// `/flaky` 503 on its first request and 200 after, `/down` 503 every time
fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
    let addr = listener.local_addr().expect("the listener has an address");
    std::thread::spawn(move || {
        let flaky = AtomicUsize::new(0);
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut line = String::new();
            let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                header.clear();
            }
            let path = line.split_whitespace().nth(1).unwrap_or_default();
            let status = match path {
                "/ok" => "200 OK",
                "/robots" => "403 Forbidden",
                "/busy" => "429 Too Many Requests",
                "/flaky" if flaky.fetch_add(1, Ordering::SeqCst) > 0 => "200 OK",
                "/down" | "/flaky" => "503 Service Unavailable",
                _ => "404 Not Found",
            };
            stream
                .write_all(
                    format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .as_bytes(),
                )
                .ok();
        }
    });
    format!("http://{addr}")
}

fn settings() -> Settings {
    let mut s = Settings::new(Duration::from_secs(1_000_000));
    s.retry_delay = Duration::ZERO;
    s.timeout = Duration::from_secs(10);
    s
}

#[test]
fn each_address_answers_is_refused_or_is_broken() {
    let base = server();
    let urls: Vec<String> = ["/ok", "/gone", "/robots", "/busy", "/flaky", "/down"]
        .iter()
        .map(|p| format!("{base}{p}"))
        .collect();
    let mut cache = Cache::default();
    let done = AtomicUsize::new(0);
    let out = check(&urls, &mut cache, &settings(), &|_, total| {
        assert_eq!(total, 6);
        done.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(
        out,
        [
            Outcome::Answered,
            Outcome::Status(404),
            Outcome::Refused(403),
            Outcome::Refused(429),
            Outcome::Answered,
            Outcome::Status(503),
        ]
    );
    assert_eq!(done.load(Ordering::SeqCst), 6);
    assert!(out[1].is_broken() && out[5].is_broken());
    assert!(!out[2].is_broken());

    let again = check(&urls[..1], &mut cache, &settings(), &|_, _| {
        panic!("an address that answered is not fetched again")
    });
    assert_eq!(again, [Outcome::Cached]);
}

#[test]
fn no_server_is_a_failure_after_the_last_try() {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("a local port is free")
        .local_addr()
        .expect("the listener has an address")
        .port();
    let out = check(
        &[format!("http://127.0.0.1:{port}/x")],
        &mut Cache::default(),
        &settings(),
        &|_, _| {},
    );
    assert!(matches!(&out[..], [Outcome::Failed(_)]), "{out:?}");
}
