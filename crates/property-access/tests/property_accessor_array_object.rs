//! `PropertyAccessorArrayObjectTest.php` at symfony/property-access: the tests of
//! `PropertyAccessorCollectionTestCase` (and `PropertyAccessorArrayAccessTestCase`) with
//! `new \\ArrayObject($array)` as the container. Names and assertions are
//! PHPUnit's; the test bodies are in `array_access_cases.rs`.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorArrayObjectTest.php

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

const CONTAINER: Container = Container {
    make: |array| Value::new_object(ArrayObject::new(array)),
    contents: |value| match value {
        Value::Object(o) => o
            .downcast_ref::<ArrayObject>()
            .map_or_else(PhpArray::new, ArrayObject::storage),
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

#[test]
fn testSetValueCallsAdderAndRemoverForCollections() {
    cases::set_value_calls_adder_and_remover_for_collections(CONTAINER);
}

#[test]
fn testSetValueCallsAdderAndRemoverForNestedCollections() {
    cases::set_value_calls_adder_and_remover_for_nested_collections(CONTAINER);
}

#[test]
fn testSetValueFailsIfNoAdderNorRemoverFound() {
    cases::set_value_fails_if_no_adder_nor_remover_found(CONTAINER);
}

#[test]
fn testIsWritableReturnsTrueIfAdderAndRemoverExists() {
    cases::is_writable_returns_true_if_adder_and_remover_exists();
}

#[test]
fn testIsWritableReturnsFalseIfOnlyAdderExists() {
    cases::is_writable_returns_false_if_only_adder_exists();
}

#[test]
fn testIsWritableReturnsFalseIfOnlyRemoverExists() {
    cases::is_writable_returns_false_if_only_remover_exists();
}

#[test]
fn testIsWritableReturnsFalseIfNoAdderNorRemoverExists() {
    cases::is_writable_returns_false_if_no_adder_nor_remover_exists();
}

#[test]
fn testSetValueFailsIfAdderAndRemoverExistButValueIsNotTraversable() {
    cases::set_value_fails_if_adder_and_remover_exist_but_value_is_not_traversable();
}
