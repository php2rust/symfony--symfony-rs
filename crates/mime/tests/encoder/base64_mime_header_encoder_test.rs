//! Base64MimeHeaderEncoderTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Encoder/Base64MimeHeaderEncoderTest.php

use symfony_mime::encoder::{Base64MimeHeaderEncoder, MimeHeaderEncoderInterface};

#[test]
fn testNameIsB() {
    assert_eq!("B", Base64MimeHeaderEncoder.get_name());
}
