//! Port of symfony/json-streamer Tests/Read/DecoderTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Read/DecoderTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::json::decode_object;
use php2rs_rustfony_json_streamer::read::decoder;
use php2rs_rustfony_json_streamer::stream::Stream;
use rstest::rstest;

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
    assert!(error.is_a("Symfony\\Component\\JsonStreamer\\Exception\\InvalidStreamException"));
    assert_eq!("JSON is not valid: Syntax error", error.message());
}

#[rstest]
#[case(false, "1")]
#[case(false, "[]")]
#[case(false, "{}")]
#[case(false, "{\"\":1}")]
#[case(false, "{\"id\":1,\"name\":\"foo\"}")]
#[case(false, "{ \"id\" : 1 , \"name\" : \"a:b\" }")]
#[case(false, "{\"a\":\"x\",\":b\":1}")]
#[case(false, "{\"a\":\"\\\":\",\"b\\\"\":\":\"}")]
#[case(false, "[{\"id\":1},{\"id\":1}]")]
#[case(false, "{\"a\":{\"id\":1},\"b\":[{\"id\":1,\"name\":{\"id\":1}}]}")]
#[case(false, "{\"a\\\\\":1,\"b\":\"\\\\\"}")]
#[case(false, "{\"1\":1,\"01\":2}")]
#[case(true, "{\"id\":1,\"id\":2}")]
#[case(true, "{\"id\":1,\"\\u0069d\":2}")]
#[case(true, "{\"1\":1,\"1\":2}")]
#[case(true, "{\"1\":1,\"\\u0031\":2}")]
#[case(true, "{\"\":1,\"\":2}")]
#[case(true, "{\"a\":{\"id\":1,\"id\":2}}")]
#[case(true, "[[{\"id\":1,\"id\":2}]]")]
#[case(true, "{\"a\":{\"id\":1},\"a\":{\"id\":2}}")]
fn testHasDuplicateKeys(#[case] has_duplicate_keys: bool, #[case] encoded: &str) {
    let decoded = decode_object(encoded.as_bytes(), 512, false).unwrap();
    let resource = stream(&format!("  {encoded}"));
    assert_eq!(
        has_duplicate_keys,
        decoder::has_duplicate_keys(&resource, 2, encoded.len(), &decoded).unwrap()
    );
}

#[test]
fn testIsNull() {
    let resource = stream("[null,\"null\",{\"n\":1},[null]]");
    assert!(decoder::is_null(&resource, 1));
    assert!(!decoder::is_null(&resource, 6));
    assert!(!decoder::is_null(&resource, 13));
    assert!(!decoder::is_null(&resource, 21));
}
