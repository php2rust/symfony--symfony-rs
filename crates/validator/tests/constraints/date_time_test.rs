//! Port of DateTimeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DateTimeTest.php

use php2rs_rustfony_validator::constraints::date_time::DateTime;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("DateTimeDummy");

    let a: DateTime = property_constraint(&metadata, "a");
    assert_eq!(a.format, "Y-m-d H:i:s");

    let b: DateTime = property_constraint(&metadata, "b");
    assert_eq!(b.format, "d.m.Y");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("DateTimeDummy"));

    let c: DateTime = property_constraint(&metadata, "c");
    assert_eq!(c.format, "m/d/Y");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
