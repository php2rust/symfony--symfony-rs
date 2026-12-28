//! `PropertyAccessorNonTraversableArrayObjectTest.php` at symfony/property-access: the tests of
//! `PropertyAccessorArrayAccessTestCase` with
//! `new NonTraversableArrayObject($array)` as the container. Names and assertions are
//! PHPUnit's; the test bodies are in `array_access_cases.rs`.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorNonTraversableArrayObjectTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::fixtures::{array_object_contents, non_traversable_array_object};

const CONTAINER: Container = Container {
    make: |array| non_traversable_array_object().value(&[Value::Array(array)]),
    contents: |value| match value {
        Value::Object(o) => array_object_contents(o),
        _ => PhpArray::new(),
    },
};

use crate::array_access_cases::{self as cases, Container};

#[test]
fn testGetValue() {
    cases::get_value(CONTAINER);
}

#[test]
fn testGetValueFailsIfNoSuchIndex() {
    cases::get_value_fails_if_no_such_index(CONTAINER);
}

#[test]
fn testSetValue() {
    cases::set_value(CONTAINER);
}

#[test]
fn testIsReadable() {
    cases::is_readable(CONTAINER);
}

#[test]
fn testIsWritable() {
    cases::is_writable(CONTAINER);
}

#[test]
fn testIsNotWritable() {
    cases::is_not_writable(CONTAINER);
}
