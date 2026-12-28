//! QpContentEncoderTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/Encoder/QpContentEncoderTest.php

use php2rs_rustfony_mime::encoder::{EncoderInterface, QpContentEncoder};
use rstest::rstest;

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
