//! Port of CountTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CountTest.php

use php2rs_rustfony_validator::constraints::count::Count;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("CountDummy");

    let a: Count = property_constraint(&metadata, "a");
    assert_eq!(a.min, Some(42));
    assert_eq!(a.max, Some(42));
    assert_eq!(a.divisible_by, None);

    let b: Count = property_constraint(&metadata, "b");
    assert_eq!(b.min, Some(1));
    assert_eq!(b.max, Some(4711));
    assert_eq!(b.divisible_by, None);
    assert_eq!(b.min_message, "myMinMessage");
    assert_eq!(b.max_message, "myMaxMessage");
    assert_eq!(b.base.groups(), default_groups("CountDummy"));

    let c: Count = property_constraint(&metadata, "c");
    assert_eq!(c.min, None);
    assert_eq!(c.max, None);
    assert_eq!(c.divisible_by, Some(10));
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
