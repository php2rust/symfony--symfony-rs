//! Port of IssnTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IssnTest.php

use php2rs_rustfony_validator::constraints::issn::Issn;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("IssnDummy");

    let a: Issn = property_constraint(&metadata, "a");
    assert!(!a.case_sensitive);
    assert!(!a.require_hyphen);

    let b: Issn = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert!(b.case_sensitive);
    assert!(b.require_hyphen);
    assert_eq!(b.base.groups(), default_groups("IssnDummy"));

    let c: Issn = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
