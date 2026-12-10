//! Port of MacAddressTest.php. testAttributes waits for the
//! `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/MacAddressTest.php

use symfony_validator::constraints::Normalizer;
use symfony_validator::constraints::mac_address::{MacAddress, MacAddressOptions};
use symfony_validator::exception::Error;

#[test]
fn testNormalizerCanBeSet() -> Result<(), Error> {
    let mac = MacAddress::new(MacAddressOptions {
        normalizer: Some(Normalizer::trim()),
        ..MacAddressOptions::default()
    })?;
    assert_eq!(
        mac.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    Ok(())
}
