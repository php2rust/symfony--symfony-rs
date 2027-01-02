//! IdnAddressEncoderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Encoder/IdnAddressEncoderTest.php

use php2rs_rustfony_mime::encoder::{AddressEncoderInterface, IdnAddressEncoder};
use rstest::rstest;

#[test]
fn testEncodeString() {
    assert_eq!(
        b"test@xn--fuball-cta.test".to_vec(),
        IdnAddressEncoder
            .encode_string("test@fußball.test".as_bytes())
            .unwrap()
    );
}

#[rstest]
#[case("local@-ä.com")]
#[case("local@example.com\u{a0}")]
fn testThrowsOnInvalidAddress(#[case] invalid_address: &str) {
    let error = IdnAddressEncoder
        .encode_string(invalid_address.as_bytes())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\AddressEncoderException"));
}
