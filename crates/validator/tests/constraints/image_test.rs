//! Port of ImageTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ImageTest.php

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_rustfony_validator::constraints::image::Image;

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("ImageDummy");

    let a: Image = property_constraint(&metadata, "a");
    assert_eq!(a.min_width, None);
    assert_eq!(a.max_width, None);
    assert_eq!(a.min_height, None);
    assert_eq!(a.max_height, None);

    let b: Image = property_constraint(&metadata, "b");
    assert_eq!(b.min_width, Some(50));
    assert_eq!(b.max_width, Some(200));
    assert_eq!(b.min_height, Some(50));
    assert_eq!(b.max_height, Some(200));
    assert_eq!(b.file.base.groups(), default_groups("ImageDummy"));

    let c: Image = property_constraint(&metadata, "c");
    assert_eq!(c.file.max_size(), Some(Number::Int(100_000)));
    assert_eq!(c.file.base.groups(), my_group());
    assert_eq!(c.file.base.payload, attached_data());
}
