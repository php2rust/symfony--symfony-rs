//! Port of CountryTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CountryTest.php

use php2rs_rustfony_validator::constraints::country::Country;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("CountryDummy");

    let a: Country = property_constraint(&metadata, "a");
    assert!(!a.alpha3);

    let b: Country = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert!(b.alpha3);
    assert_eq!(b.base.groups(), default_groups("CountryDummy"));

    let c: Country = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
