//! QpContentEncoderTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Encoder/QpContentEncoderTest.php

use symfony_mime::encoder::{EncoderInterface, QpContentEncoder};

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
