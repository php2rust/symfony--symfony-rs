//! Port of symfony/json-streamer Tests/Read/LexerTest.php.
//!
//! nst/json-test-suite (upstream's require-dev) is not installed, so
//! testRfc8259Compliance has the data sets upstream gives without it.
//!
//! Upstream: symfony/json-streamer Tests/Read/LexerTest.php

use rstest::rstest;
use symfony_json_streamer::read::lexer::Lexer;
use symfony_json_streamer::stream::{Stream, Whence};
use symfony_json_streamer::{Error, Result};

const INVALID_STREAM: &str = "Symfony\\Component\\JsonStreamer\\Exception\\InvalidStreamException";

fn stream(content: &[u8]) -> Stream {
    let stream = Stream::temp();
    stream.write(content);
    stream.rewind();
    stream
}

fn tokens(
    resource: &Stream,
    offset: usize,
    length: Option<usize>,
) -> Result<Vec<(Vec<u8>, usize)>> {
    Lexer::new().get_tokens(resource, offset, length).collect()
}

fn assert_tokens(expected: &[(&[u8], usize)], content: &[u8]) {
    assert_tokens_at(expected, content, 0, None);
}

fn assert_tokens_at(
    expected: &[(&[u8], usize)],
    content: &[u8],
    offset: usize,
    length: Option<usize>,
) {
    let expected: Vec<(Vec<u8>, usize)> = expected.iter().map(|(t, p)| (t.to_vec(), *p)).collect();
    assert_eq!(expected, tokens(&stream(content), offset, length).unwrap());
}

fn assert_invalid(error: &Error, message: &str) {
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains(message), "{error}");
}

#[test]
fn testTokens() {
    assert_tokens(&[(b"1", 0)], b"1");
    assert_tokens(&[(b"false", 0)], b"false");
    assert_tokens(&[(b"null", 0)], b"null");
    assert_tokens(&[(b"\"string\"", 0)], b"\"string\"");
    assert_tokens(&[(b"[", 0), (b"]", 1)], b"[]");
    assert_tokens(
        &[(b"[", 0), (b"10", 2), (b",", 4), (b"20", 6), (b"]", 9)],
        b"[ 10, 20 ]",
    );
    assert_tokens(
        &[
            (b"[", 0),
            (b"1", 1),
            (b",", 2),
            (b"[", 4),
            (b"2", 5),
            (b"]", 6),
            (b"]", 8),
        ],
        b"[1, [2] ]",
    );
    assert_tokens(&[(b"{", 0), (b"}", 1)], b"{}");
    assert_tokens(
        &[
            (b"{", 0),
            (b"\"foo\"", 1),
            (b":", 6),
            (b"{", 8),
            (b"\"bar\"", 9),
            (b":", 14),
            (b"\"baz\"", 15),
            (b"}", 20),
            (b"}", 21),
        ],
        b"{\"foo\": {\"bar\":\"baz\"}}",
    );
}

#[test]
fn testTokensSubset() {
    assert_tokens_at(&[(b"false", 7)], b"[1, 2, false]", 7, Some(5));
}

#[test]
fn testTokensSubsetWhenStreamIsConsumedBetweenChunks() {
    let json = format!("[{}1]", "1, ".repeat(4000));
    let resource = Stream::temp();
    resource.write(json.as_bytes());

    let mut last_token = None;
    for token in Lexer::new().get_tokens(&resource, 0, Some(json.len())) {
        resource.seek(0, Whence::End);
        resource.read(1);
        last_token = Some(token.unwrap().0);
    }

    assert_eq!(Some(b"]".to_vec()), last_token);
}

#[test]
fn testRejectsLengthBeyondEndOfStream() {
    let resource = Stream::temp();
    resource.write(b"[1, 2");

    let error = tokens(&resource, 0, Some(100)).unwrap_err();
    assert_invalid(&error, "Unterminated JSON.");
    assert_eq!("Unterminated JSON.", error.message());
}

#[test]
fn testTokenizeOverflowingBuffer() {
    let very_long_string = format!("\"{}\"", ".".repeat(20000));

    assert_tokens(
        &[(very_long_string.as_bytes(), 0)],
        very_long_string.as_bytes(),
    );
}

#[test]
fn testTokensFromNonSeekableStream() {
    // `stream_socket_pair()`: the writer wrote "[1,2]" and was closed.
    let resource = Stream::forward(std::io::Cursor::new(b"[1,2]".to_vec()));

    let expected: Vec<(Vec<u8>, usize)> = vec![
        (b"[".to_vec(), 0),
        (b"1".to_vec(), 1),
        (b",".to_vec(), 2),
        (b"2".to_vec(), 3),
        (b"]".to_vec(), 4),
    ];
    assert_eq!(expected, tokens(&resource, 0, None).unwrap());
}

/// `json_encode(str_repeat('a"b\\c{}[],: ', 10_000))`.
fn long_escaped_json() -> String {
    format!("\"{}\"", "a\\\"b\\\\c{}[],: ".repeat(10_000))
}

#[test]
fn testTokensWithLongEscapedString() {
    let json = long_escaped_json();

    assert_tokens(&[(json.as_bytes(), 0)], json.as_bytes());
}

#[test]
fn testTokensWithLongEscapedKey() {
    let key = long_escaped_json();
    let length = key.len();

    assert_tokens(
        &[
            (b"{", 0),
            (key.as_bytes(), 1),
            (b":", length + 1),
            (b"1", length + 2),
            (b"}", length + 3),
        ],
        format!("{{{key}:1}}").as_bytes(),
    );
}

#[test]
fn testRejectsDeeplyNestedInput() {
    let depth = 600;
    let resource = stream(format!("{}{}", "[".repeat(depth), "]".repeat(depth)).as_bytes());

    assert_invalid(
        &tokens(&resource, 0, None).unwrap_err(),
        "Maximum stack depth",
    );
}

#[test]
fn testAcceptsDepthJustBelowMax() {
    let depth = 511;
    let resource = stream(format!("{}1{}", "[".repeat(depth), "]".repeat(depth)).as_bytes());

    tokens(&resource, 0, None).unwrap();
}

#[test]
fn testRejectsAtMaxDepthBoundary() {
    let depth = 512;
    let resource = stream(format!("{}1{}", "[".repeat(depth), "]".repeat(depth)).as_bytes());

    assert_invalid(
        &tokens(&resource, 0, None).unwrap_err(),
        "Maximum stack depth",
    );
}

#[test]
fn testRejectsAtMaxDepthBoundaryForDicts() {
    let depth = 512;
    let resource = stream(format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth)).as_bytes());

    assert_invalid(
        &tokens(&resource, 0, None).unwrap_err(),
        "Maximum stack depth",
    );
}

#[rstest]
#[case::string_unpaired_high_surrogate("string_unpaired_high_surrogate", "[\"\\uD800\"]", false)]
#[case::string_unpaired_low_surrogate("string_unpaired_low_surrogate", "[\"\\uDC00\"]", false)]
#[case::key_unpaired_high_surrogate("key_unpaired_high_surrogate", "{\"\\uD800\":1}", false)]
#[case::key_unpaired_low_surrogate("key_unpaired_low_surrogate", "{\"\\uDC00\":1}", false)]
#[case::object_duplicated_key("object_duplicated_key", r#"{"a":"b","a":"c"}"#, false)]
#[case::object_duplicated_key_and_value(
    "object_duplicated_key_and_value",
    r#"{"a":"b","a":"b"}"#,
    false
)]
#[case::json_test_suite_missing("JSON Test Suite Missing", "{}", true)]
fn testRfc8259Compliance(#[case] name: &str, #[case] json: &str, #[case] valid: bool) {
    let result = tokens(&stream(json.as_bytes()), 0, None);
    match result {
        Ok(_) => assert!(valid, "\"{name}\" should not be parseable."),
        Err(error) => {
            assert!(error.is_a(INVALID_STREAM), "{error}");
            assert!(!valid, "\"{name}\" should be parseable.");
        }
    }
}

#[test]
fn testTokensSkippingCollection() {
    let resource = stream(b"{\"a\": {\"b\": [1, 2]}, \"c\": [3]}");
    let tokens = |offset, length, skip| {
        Lexer::new()
            .get_tokens_around(&resource, offset, length, Some(skip))
            .collect::<Result<Vec<_>>>()
            .unwrap()
    };
    let expected = |tokens: &[(&str, usize)]| -> Vec<(Vec<u8>, usize)> {
        tokens
            .iter()
            .map(|(token, position)| (token.as_bytes().to_vec(), *position))
            .collect()
    };
    assert_eq!(
        expected(&[
            ("{", 0),
            ("\"a\"", 1),
            (":", 4),
            ("{", 6),
            ("}", 18),
            (",", 19),
            ("\"c\"", 21),
            (":", 24),
            ("[", 26),
            ("3", 27),
            ("]", 28),
            ("}", 29),
        ]),
        tokens(0, None, (6, 13))
    );
    assert_eq!(
        expected(&[("[", 26), ("]", 28)]),
        tokens(26, Some(3), (26, 3))
    );
}
