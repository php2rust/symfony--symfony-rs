//! Port of IsbnTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsbnTest.php

use php2rs_rustfony_validator::constraints::isbn::Isbn;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("IsbnDummy");

    let a: Isbn = property_constraint(&metadata, "a");
    assert_eq!(a.r#type, None);

    let b: Isbn = property_constraint(&metadata, "b");
    assert_eq!(b.r#type.as_deref(), Some(Isbn::ISBN_13));
    assert_eq!(b.message.as_deref(), Some("myMessage"));
    assert_eq!(b.base.groups(), default_groups("IsbnDummy"));

    let c: Isbn = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
