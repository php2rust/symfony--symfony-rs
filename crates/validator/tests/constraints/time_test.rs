//! Port of TimeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TimeTest.php

use php2rs_rustfony_validator::constraints::time::Time;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("TimeDummy");

    let b: Time = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("TimeDummy"));

    let c: Time = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
