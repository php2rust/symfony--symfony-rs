//! Port of symfony/json-streamer Tests/Read/DecoderTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Read/DecoderTest.php

use php_value::Value;
use symfony_json_streamer::read::decoder;
use symfony_json_streamer::stream::Stream;

fn stream(content: &str) -> Stream {
    let stream = Stream::temp();
    stream.write(content.as_bytes());
    stream.rewind();
    stream
}

fn assert_decoded(decoded: &Value, encoded: &str, offset: usize, length: Option<usize>) {
    if offset == 0 && length.is_none() {
        assert_eq!(
            *decoded,
            decoder::decode_string(encoded.as_bytes()).unwrap()
        );
    }
    assert_eq!(
        *decoded,
        decoder::decode_stream(&stream(encoded), offset, length).unwrap()
    );
}

#[test]
fn testDecode() {
    assert_decoded(&Value::from("foo"), "\"foo\"", 0, None);
}

#[test]
fn testDecodeSubset() {
    assert_decoded(&Value::from("bar"), "[\"foo\",\"bar\",\"baz\"]", 7, Some(5));
}

#[test]
fn testDecodeThrowOnInvalidJsonString() {
    let error = decoder::decode_string(b"foo\"").unwrap_err();
    assert!(error.is_a("Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException"));
    assert_eq!("JSON is not valid: Syntax error", error.message());
}

#[test]
fn testDecodeThrowOnInvalidJsonStream() {
    let error = decoder::decode_stream(&stream("foo\""), 0, None).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException"));
    assert_eq!("JSON is not valid: Syntax error", error.message());
}

#[test]
fn testIsNull() {
    let resource = stream("[null,\"null\",{\"n\":1},[null]]");
    assert!(decoder::is_null(&resource, 1));
    assert!(!decoder::is_null(&resource, 6));
    assert!(!decoder::is_null(&resource, 13));
    assert!(!decoder::is_null(&resource, 21));
}
