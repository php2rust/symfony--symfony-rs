//! IdnAddressEncoderTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Encoder/IdnAddressEncoderTest.php

use symfony_mime::encoder::{AddressEncoderInterface, IdnAddressEncoder};

#[test]
fn testEncodeString() {
    assert_eq!(
        "test@xn--fuball-cta.test",
        IdnAddressEncoder
            .encode_string("test@fußball.test")
            .unwrap()
    );
}
