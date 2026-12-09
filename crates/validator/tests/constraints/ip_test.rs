//! Port of IpTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/IpTest.php

use symfony_validator::constraints::Normalizer;
use symfony_validator::constraints::ip::{Ip, IpOptions};
use symfony_validator::exception::Error;

#[test]
fn testNormalizerCanBeSet() -> Result<(), Error> {
    let ip = Ip::new(IpOptions {
        normalizer: Some(Normalizer::trim()),
        ..IpOptions::default()
    })?;
    assert_eq!(
        ip.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    Ok(())
}
