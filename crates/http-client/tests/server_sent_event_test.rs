//! Port of Symfony\Component\HttpClient\Tests\Chunk\ServerSentEventTest.php.
//!
//! Upstream: symfony/http-client Tests/Chunk/ServerSentEventTest.php

use std::time::{Duration, Instant};

use php2rs_rustfony_http_client::chunk::ServerSentEvent;

use crate::http_client_test_case::expect_exception;
use crate::php::{assoc, s};

const JSON_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\JsonException";

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParse() {
    let raw_data = "data: test\ndata:test\nid: 12\nevent: testEvent\n";

    let sse = ServerSentEvent::new(raw_data);
    assert_eq!(b"test\ntest", sse.get_data());
    assert_eq!(b"12", sse.get_id());
    assert_eq!(b"testEvent", sse.get_type());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParseValid() {
    let raw_data = "event: testEvent\ndata\n";

    let sse = ServerSentEvent::new(raw_data);
    assert_eq!(b"", sse.get_data());
    assert_eq!(b"", sse.get_id());
    assert_eq!(b"testEvent", sse.get_type());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParseRetry() {
    let raw_data = "retry: 12";
    let sse = ServerSentEvent::new(raw_data);
    assert_eq!(b"", sse.get_data());
    assert_eq!(b"", sse.get_id());
    assert_eq!(b"message", sse.get_type());
    assert_eq!(0.012_f64.to_bits(), sse.get_retry().to_bits());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParseNewLine() {
    let raw_data = "\n\ndata: <tag>\ndata\ndata:   <foo />\ndata:\ndata: \ndata: </tag>";
    let sse = ServerSentEvent::new(raw_data);
    assert_eq!(b"<tag>\n\n  <foo />\n\n\n</tag>", sse.get_data());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParseEmptyEventType() {
    let sse = ServerSentEvent::new("event:\ndata: test\n");
    assert_eq!(b"message", sse.get_type());
    assert_eq!(b"test", sse.get_data());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParseEmptyFirstDataLine() {
    let sse = ServerSentEvent::new("data:\ndata: test\n");
    assert_eq!(b"\ntest", sse.get_data());
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testParseManyDataLines() {
    let start = Instant::now();
    let sse = ServerSentEvent::new("data: 123456789\n".repeat(200_000));

    let data = "123456789\n".repeat(200_000);
    assert!(data.trim_end().as_bytes() == sse.get_data());
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testGetArrayData() {
    assert_eq!(
        assoc([("foo", s("bar"))]),
        ServerSentEvent::new("id: 33\ndata: {\"foo\": \"bar\"}")
            .get_array_data()
            .unwrap()
    );
}

/// `expectExceptionMessage()`: the message contains the text.
#[track_caller]
fn expect_message(e: &php2rs_rustfony_http_client::Exception, message: &str) {
    let text = String::from_utf8_lossy(e.message().as_bytes()).into_owned();
    assert!(
        text.contains(message),
        "{text:?} does not contain {message:?}"
    );
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testGetArrayDataWithNoContent() {
    let e = expect_exception(ServerSentEvent::new("").get_array_data(), JSON_EXCEPTION);
    expect_message(&e, "Server-Sent Event data is empty.");
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testGetArrayDataWithInvalidJson() {
    let e = expect_exception(
        ServerSentEvent::new("id: 33\ndata: foobarccc").get_array_data(),
        JSON_EXCEPTION,
    );
    expect_message(&e, "Decoding Server-Sent Event \"33\" failed: Syntax error");
}

#[test]
#[expect(non_snake_case, reason = "upstream's test name")]
fn testGetArrayDataWithNonArrayJson() {
    let e = expect_exception(
        ServerSentEvent::new("id: 33\ndata: \"ccc\"").get_array_data(),
        JSON_EXCEPTION,
    );
    expect_message(
        &e,
        "JSON content was expected to decode to an array, \"string\" returned in Server-Sent Event \"33\".",
    );
}
