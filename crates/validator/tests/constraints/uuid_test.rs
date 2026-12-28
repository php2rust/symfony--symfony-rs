//! Port of UuidTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UuidTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::uuid::{Uuid, UuidOptions};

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

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("UuidDummy");

    let a: Uuid = property_constraint(&metadata, "a");
    assert_eq!(a.versions, Uuid::ALL_VERSIONS);
    assert!(a.strict);
    assert_eq!(a.normalizer, None);

    let b: Uuid = property_constraint(&metadata, "b");
    assert_eq!(b.versions, [Uuid::V4_RANDOM, Uuid::V6_SORTABLE]);
    assert!(!b.strict);
    assert_eq!(
        b.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("UuidDummy"));

    let c: Uuid = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
