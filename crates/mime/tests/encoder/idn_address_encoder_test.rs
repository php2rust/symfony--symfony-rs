//! IdnAddressEncoderTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Encoder/IdnAddressEncoderTest.php

use symfony_mime::encoder::{AddressEncoderInterface, IdnAddressEncoder};

#[test]
fn testEncodeString() {
    assert_eq!(
        b"test@xn--fuball-cta.test".to_vec(),
        IdnAddressEncoder
            .encode_string("test@fußball.test".as_bytes())
            .unwrap()
    );
}
