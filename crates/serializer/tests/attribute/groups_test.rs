//! GroupsTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Attribute/GroupsTest.php

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use symfony_serializer::attribute::Groups;
use symfony_serializer::exception::Class;

#[test]
fn testEmptyGroupsParameter() {
    let error = Groups::new(&Value::Array(PhpArray::new())).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testInvalidGroupsParameter() {
    let groups = PhpArray::list([
        Value::from("a"),
        Value::Int(1),
        StdClass::object(PhpArray::new()),
    ]);
    let error = Groups::new(&Value::Array(groups)).unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testGroupsParameters() {
    let valid_data = PhpArray::list([Value::from("a"), Value::from("b")]);
    let groups = Groups::new(&Value::Array(valid_data)).unwrap();
    assert_eq!(groups.groups, ["a", "b"]);
}

#[test]
fn testSingleGroup() {
    let groups = Groups::new(&Value::from("a")).unwrap();
    assert_eq!(groups.groups, ["a"]);
}
