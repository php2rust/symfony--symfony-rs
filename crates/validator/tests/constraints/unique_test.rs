//! Port of UniqueTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UniqueTest.php

use php2rs_rustfony_validator::constraints::unique::{Unique, ValueNormalizer};

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("UniqueDummy");

    let b: Unique = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("UniqueDummy"));

    let c: Unique = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());

    let d: Unique = property_constraint(&metadata, "d");
    assert_eq!(
        d.normalizer.as_ref().and_then(ValueNormalizer::name),
        Some("intval")
    );
}
