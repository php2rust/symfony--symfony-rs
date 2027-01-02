//! Base64ContentEncoderTest.php at symfony/mime v8.2.3. The generator of
//! `encodeByteStream()` is a list, so testEncodeByteStreamAgainAfterPartialRead
//! reads the stream two times from its start.
//!
//! Upstream: symfony/mime Tests/Encoder/Base64ContentEncoderTest.php

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_mime::encoder::{
    Base64ContentEncoder, ContentEncoderInterface, EncoderInterface,
};
use php2rs_rustfony_mime::stream::Stream;
use rstest::rstest;

fn encode(stream: &Stream, max_line_length: i64) -> Vec<Vec<u8>> {
    stream.rewind().unwrap();
    stream
        .with_reader(|reader| Base64ContentEncoder.encode_byte_stream(reader, max_line_length))
        .unwrap()
        .unwrap()
}

#[test]
fn testEncodeByteStreamAgainAfterPartialRead() {
    let content = "content ".repeat(10000);
    let stream = Stream::memory(content.as_bytes());

    encode(&stream, 0);

    assert_eq!(
        Base64ContentEncoder
            .encode_string(content.as_bytes(), Some("utf-8"), 0, 0)
            .unwrap(),
        encode(&stream, 0).concat()
    );
    assert_eq!(content.as_bytes(), stream.read_all().unwrap());
}

#[rstest]
#[case::empty("", 0, 76)]
#[case::one_byte("a", 0, 76)]
#[case::one_full_line(&"a".repeat(57), 0, 76)]
#[case::full_lines_only(&"a".repeat(57 * 1000), 0, 76)]
#[case::several_chunks(&"0123456789".repeat(10000), 0, 76)]
#[case::negative_line_length(&"0123456789".repeat(10000), -10, 76)]
#[case::too_long_line_length(&"0123456789".repeat(10000), 100, 76)]
#[case::short_line_length(&"0123456789".repeat(10000), 40, 40)]
fn testEncodeByteStream(
    #[case] content: &str,
    #[case] max_line_length: i64,
    #[case] expected_line_length: usize,
) {
    let encoded = base64::encode(content.as_bytes()).into_bytes();
    let lines: Vec<&[u8]> = encoded.chunks(expected_line_length).collect();

    assert_eq!(
        lines.join(&b"\r\n"[..]),
        encode(&Stream::memory(content), max_line_length).concat()
    );
}
