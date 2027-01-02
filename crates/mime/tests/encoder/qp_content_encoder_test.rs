//! QpContentEncoderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Encoder/QpContentEncoderTest.php

use std::io::{self, Read};

use php2rs_rustfony_mime::Class;
use php2rs_rustfony_mime::encoder::{ContentEncoderInterface, EncoderInterface, QpContentEncoder};
use rstest::rstest;

use crate::common::failing_stream;

#[test]
fn testReplaceLastChar() {
    let encoder = QpContentEncoder;

    assert_eq!(
        b"message=09".to_vec(),
        encoder
            .encode_string(b"message\x09", Some("utf-8"), 0, 0)
            .unwrap()
    );
    assert_eq!(
        b"message=20".to_vec(),
        encoder
            .encode_string(b"message\x20", Some("utf-8"), 0, 0)
            .unwrap()
    );
}

#[rstest]
#[case("a\r\nb", "a\nb")]
#[case("a\r\nb", "a\rb")]
#[case("a\r\nb", "a\r\nb")]
#[case("a=20\r\nb", "a \nb")]
#[case("a=20\r\nb", "a \rb")]
#[case("a=20\r\nb", "a \r\nb")]
#[case("a=09\r\nb", "a\t\nb")]
#[case("a=09\r\nb", "a\t\r\nb")]
#[case("a\r\n\r\nb", "a\n\nb")]
#[case("a\r\n\r\nb", "a\n\rb")]
#[case("a\r\n\r\nb", "a\r\r\nb")]
#[case("a =20\r\n b=20\r\n", "a  \n b \n")]
#[case("\r\n", "\n")]
fn testLineBreaksAreTransformedIntoCrlf(#[case] expected: &str, #[case] string: &str) {
    assert_eq!(
        expected.as_bytes(),
        QpContentEncoder
            .encode_string(string.as_bytes(), Some("utf-8"), 0, 0)
            .unwrap()
    );
}

#[test]
fn testFailedReadDoesNotProduceAnEmptyBody() {
    let error = failing_stream()
        .with_reader(|reader| QpContentEncoder.encode_byte_stream(reader, 0))
        .unwrap()
        .unwrap_err();

    assert_eq!(Class::Runtime, error.class());
    assert_eq!("Unable to read the content stream.", error.message());
}

/// PHP's `fread()` gives `''` without the end of the stream; that is a read
/// that would block here.
#[test]
fn testEmptyReadBeforeTheEndDoesNotCutTheContent() {
    struct Paused(Vec<&'static [u8]>);
    impl Read for Paused {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            match self.0.pop() {
                None => Ok(0),
                Some(b"") => Err(io::ErrorKind::WouldBlock.into()),
                Some(mut chunk) => chunk.read(buffer),
            }
        }
    }

    let chunks = QpContentEncoder
        .encode_byte_stream(&mut Paused(vec![b"last", b"", b"first ", b""]), 0)
        .unwrap();

    assert_eq!(b"first last".to_vec(), chunks.concat());
}

fn encode(string: &str) -> String {
    let encoded = QpContentEncoder
        .encode_string(string.as_bytes(), Some("utf-8"), 0, 0)
        .unwrap();
    String::from_utf8(encoded).unwrap()
}

#[rstest]
#[case::end("", "")]
#[case::lf("\nend", "\r\nend")]
#[case::crlf("\r\nend", "\r\nend")]
fn testLinesEndingWithASpaceAreNotLongerThan76Characters(
    #[case] end: &str,
    #[case] encoded_end: &str,
) {
    let line = "word ".repeat(15);
    let encoded_line = format!("{}=\r\n=20", line.trim_end());

    assert_eq!(
        format!("{encoded_line}{encoded_end}"),
        encode(&format!("{line}{end}"))
    );
}

#[rstest]
#[case::lf("\n")]
#[case::cr("\r")]
#[case::crlf("\r\n")]
fn testLineLengthIsCountedFromTheLastLineEnding(#[case] line_ending: &str) {
    let lines = ["A short line"; 10];

    assert_eq!(lines.join("\r\n"), encode(&lines.join(line_ending)));
}

#[test]
fn testMixedLineEndings() {
    assert_eq!("a\r\n\r\nb\r\n\r\nc=09\r\n", encode("a\n\r\nb\r\rc\t\n"));
}
