//! Port of UuidTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/UuidTest.php

use symfony_validator::constraints::Normalizer;
use symfony_validator::constraints::uuid::{Uuid, UuidOptions};

#[test]
fn testNormalizerCanBeSet() {
    let uuid = Uuid::new(UuidOptions {
        normalizer: Some(Normalizer::trim()),
        ..UuidOptions::default()
    });
    assert_eq!(
        uuid.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
}
