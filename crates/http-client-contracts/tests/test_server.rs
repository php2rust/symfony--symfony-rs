//! The Rust test server against `php -S` on the contracts' `index.php`:
//! each recorded raw request is sent again, and the answers must match.
//!
//! The comparison leaves out what changes from run to run: the `Date`
//! header, `REMOTE_PORT`, the script path in PHP's warnings, and the
//! compressed bytes (gzip and deflate bodies are compared decoded). An
//! answer arrives in pieces (bytes 100 ms apart); the pieces' count and
//! times (within 0.2 s) must match too. Answers that never end are
//! compared on their first 300 bytes.
//!
//! Upstream: none

#![cfg(feature = "test-server")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a panic is a test failure"
)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::read::{GzDecoder, ZlibDecoder};
use php2rs_rustfony_http_client_contracts::test::TestHttpServer;
use php2rs_rustfony_http_client_contracts::test::server::reason_phrase;
use php2rs_rustfony_http_client_contracts::test::web::FILE;

const PORT: i32 = 8157;

fn decode(text: &serde_json::Value) -> Vec<u8> {
    STANDARD.decode(text.as_str().unwrap()).unwrap()
}

/// Sends `request` and reads the answer as PHP's recorder does.
fn send(request: &[u8]) -> (Vec<(i64, Vec<u8>)>, bool) {
    let mut socket = TcpStream::connect(("127.0.0.1", 8157)).unwrap();
    let start = Instant::now();
    socket.write_all(request).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    let mut pieces: Vec<(i64, Vec<u8>)> = Vec::new();
    let mut last: Option<Instant> = None;
    let mut buffer = vec![0; 65536];
    loop {
        if start.elapsed() > Duration::from_millis(1500) {
            return (pieces, false);
        }
        match socket.read(&mut buffer) {
            Ok(0) => return (pieces, true),
            Ok(n) => {
                let now = Instant::now();
                if last.is_some_and(|l| now - l < Duration::from_millis(100)) {
                    pieces.last_mut().unwrap().1.extend_from_slice(&buffer[..n]);
                } else {
                    let tenths = i64::try_from((now - start).as_millis() / 100).unwrap();
                    pieces.push((tenths, buffer[..n].to_vec()));
                }
                last = Some(now);
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => panic!("{e}"),
        }
    }
}

/// The answer with what changes between runs taken out.
fn normalize(answer: &[u8], recorded_file: &str) -> String {
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |p| p + 4);
    let (head, body) = answer.split_at(end);
    let head = String::from_utf8_lossy(head);
    let gzip = head.contains("Content-Encoding: gzip") && body.starts_with(&[0x1f, 0x8b]);
    let deflate = head.contains("Content-Encoding: deflate");
    let mut decoded = Vec::new();
    let body = if gzip {
        GzDecoder::new(body).read_to_end(&mut decoded).unwrap();
        decoded
    } else if deflate {
        ZlibDecoder::new(body).read_to_end(&mut decoded).unwrap();
        decoded
    } else {
        body.to_vec()
    };
    let head: String = head
        .split("\r\n")
        .filter(|line| !line.starts_with("Date: "))
        .collect::<Vec<_>>()
        .join("\r\n");
    let text = head + &String::from_utf8_lossy(&body);
    let text = text.replace(recorded_file, FILE);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("REMOTE_PORT") {
        let tail = &rest[at..];
        let digits_start = tail.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        let digits_end = tail[digits_start..]
            .find(|c: char| !c.is_ascii_digit())
            .map_or(tail.len(), |e| digits_start + e);
        out.push_str(&rest[..at]);
        out.push_str(&tail[..digits_start]);
        out.push('N');
        rest = &tail[digits_end..];
    }
    out.push_str(rest);
    out
}

#[test]
fn answers_as_php_cli_server() {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("data/test_server.json")).unwrap();
    let recorded_file = "/work/upstream/symfony/http-client-contracts/Test/Fixtures/web/index.php";
    let process = TestHttpServer::start(PORT).unwrap();

    let mut failures = Vec::new();
    for answer in data["answers"].as_array().unwrap() {
        let name = answer["name"].as_str().unwrap();
        let request = decode(&answer["request"]);
        let expected: Vec<(i64, Vec<u8>)> = answer["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_i64().unwrap(), decode(&p[1])))
            .collect();
        let complete = answer["complete"].as_bool().unwrap();

        let (mut pieces, done) = send(&request);
        if !complete {
            pieces.truncate(1);
            if let Some(first) = pieces.first_mut() {
                first.1.truncate(300);
            }
        }
        let expected_text = normalize(
            &expected
                .iter()
                .flat_map(|p| p.1.clone())
                .collect::<Vec<_>>(),
            recorded_file,
        );
        let actual_text = normalize(
            &pieces.iter().flat_map(|p| p.1.clone()).collect::<Vec<_>>(),
            recorded_file,
        );
        if expected_text != actual_text {
            failures.push(format!(
                "{name}:\n  php:  {expected_text:?}\n  rust: {actual_text:?}"
            ));
            continue;
        }
        if done != complete {
            failures.push(format!("{name}: complete {done}, php {complete}"));
        }
        let times = |p: &[(i64, Vec<u8>)]| p.iter().map(|(t, _)| *t).collect::<Vec<_>>();
        let (expected_times, times) = (times(&expected), times(&pieces));
        if expected_times.len() != times.len()
            || expected_times
                .iter()
                .zip(&times)
                .any(|(a, b)| (a - b).abs() > 2)
        {
            failures.push(format!(
                "{name}: pieces at {times:?}, php {expected_times:?}"
            ));
        }
    }
    process.stop();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn status_lines_as_php_cli_server() {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("data/test_server.json")).unwrap();
    for (code, line) in data["status_lines"].as_object().unwrap() {
        let code: i64 = code.parse().unwrap();
        assert_eq!(
            line.as_str().unwrap(),
            format!("HTTP/1.1 {code} {}", reason_phrase(code))
        );
    }
}
