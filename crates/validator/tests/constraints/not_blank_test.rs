//! Port of NotBlankTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotBlankTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};

use crate::common::{load_attributes, property_constraint};

#[test]
fn testNormalizerCanBeSet() {
    let not_blank = NotBlank::new(NotBlankOptions {
        normalizer: Some(Normalizer::trim()),
        ..NotBlankOptions::default()
    });
    assert_eq!(
        not_blank.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
}

#[test]
fn testAttributes() {
    let metadata = load_attributes("NotBlankDummy");

    let a: NotBlank = property_constraint(&metadata, "a");
    assert!(!a.allow_null);
    assert_eq!(a.normalizer, None);

    let b: NotBlank = property_constraint(&metadata, "b");
    assert!(b.allow_null);
    assert_eq!(
        b.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    assert_eq!(b.message, "myMessage");
}
