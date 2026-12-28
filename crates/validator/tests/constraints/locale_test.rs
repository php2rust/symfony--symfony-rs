//! Port of LocaleTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LocaleTest.php

use php2rs_rustfony_validator::constraints::locale::Locale;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("LocaleDummy");

    let a: Locale = property_constraint(&metadata, "a");
    assert!(a.canonicalize);

    let b: Locale = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert!(!b.canonicalize);
    assert_eq!(b.base.groups(), default_groups("LocaleDummy"));

    let c: Locale = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
