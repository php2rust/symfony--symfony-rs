//! Port of ChoiceTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ChoiceTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::choice::Choice;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("ChoiceDummy");

    let a: Choice = property_constraint(&metadata, "a");
    assert_eq!(
        a.choices,
        Some(PhpArray::list([Value::Int(1), Value::Int(2)]))
    );
    assert_eq!(a.base.groups(), default_groups("ChoiceDummy"));

    let b: Choice = property_constraint(&metadata, "b");
    assert_eq!(
        b.choices,
        Some(PhpArray::list([Value::string("foo"), Value::string("bar")]))
    );
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("ChoiceDummy"));

    let c: Choice = property_constraint(&metadata, "c");
    assert_eq!(
        a.choices,
        Some(PhpArray::list([Value::Int(1), Value::Int(2)]))
    );
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());

    let string_indexed: Choice = property_constraint(&metadata, "stringIndexed");
    let mut expected = PhpArray::new();
    expected.insert("one", Value::Int(1));
    expected.insert("two", Value::Int(2));
    assert_eq!(string_indexed.choices, Some(expected));
}
