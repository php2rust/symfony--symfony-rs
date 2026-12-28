//! Port of ConstraintViolationTest.php.
//!
//! Upstream: symfony/validator Tests/ConstraintViolationTest.php

use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraint_violation::{ConstraintViolation, Message};

fn array_root() -> Value {
    let mut root = PhpArray::new();
    root.insert("some_value", Value::Int(42));
    Value::Array(root)
}

fn violation(
    message: &str,
    template: Option<&str>,
    root: Value,
    property_path: Option<&str>,
) -> ConstraintViolation {
    ConstraintViolation::new(
        message,
        template.map(PhpString::from),
        PhpArray::new(),
        root,
        property_path.map(str::to_owned),
        Value::Null,
    )
}

fn string(violation: &ConstraintViolation) -> String {
    match violation.to_php_string() {
        Ok(text) => text.to_string_lossy().into_owned(),
        Err(thrown) => thrown.to_string(),
    }
}

#[test]
fn testToStringHandlesArrays() {
    let mut parameters = PhpArray::new();
    parameters.insert(
        "{{ value }}",
        Value::Array(PhpArray::list([1, 2, 3].map(Value::Int))),
    );
    let violation = ConstraintViolation::new(
        "Array",
        Some(PhpString::from("{{ value }}")),
        parameters,
        Value::from("Root"),
        Some("property.path".to_owned()),
        Value::Null,
    );
    assert_eq!(string(&violation), "Root.property.path:\n    Array");
}

#[test]
fn testToStringHandlesArrayRoots() {
    let violation = violation(
        "42 cannot be used here",
        Some("this is the message template"),
        array_root(),
        Some("some_value"),
    );
    assert_eq!(
        string(&violation),
        "Array.some_value:\n    42 cannot be used here"
    );
}

#[test]
fn testToStringHandlesCodes() {
    let violation = violation(
        "42 cannot be used here",
        Some("this is the message template"),
        array_root(),
        Some("some_value"),
    )
    .with_code(Some("0".to_owned()));
    assert_eq!(
        string(&violation),
        "Array.some_value:\n    42 cannot be used here (code 0)"
    );
}

#[test]
fn testToStringOmitsEmptyCodes() {
    let expected = "Array.some_value:\n    42 cannot be used here";
    for code in [None, Some(String::new())] {
        let violation = violation(
            "42 cannot be used here",
            Some("this is the message template"),
            array_root(),
            Some("some_value"),
        )
        .with_code(code);
        assert_eq!(string(&violation), expected);
    }
}

#[test]
fn testMessageCanBeStringableObject() {
    // Fixtures\ToString: __toString() returns 'toString'.
    let message = StringableObject::object(
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\ToString",
        "toString",
    );
    let message = Message::from_value(message).unwrap();
    let violation = ConstraintViolation::new(
        message.clone(),
        Some(message.to_php_string()),
        PhpArray::new(),
        Value::from("Root"),
        Some("property.path".to_owned()),
        Value::Null,
    );
    assert_eq!(string(&violation), "Root.property.path:\n    toString");
    assert_eq!(violation.get_message(), &message);
}

#[test]
fn testMessageCannotBeArray() {
    let thrown = Message::from_value(Value::Array(PhpArray::list([Value::from(
        "cannot be an array",
    )])))
    .unwrap_err();
    assert_eq!(thrown.class, "TypeError");
}

#[test]
fn testMessageObjectMustBeStringable() {
    // Fixtures\CustomArrayObject is not \Stringable.
    let object = Value::new_object(php2rs_compatibility_tools::value::object::ArrayObject::new(
        PhpArray::new(),
    ));
    let thrown = Message::from_value(object).unwrap_err();
    assert_eq!(thrown.class, "TypeError");
}

#[test]
fn testRetrievedPropertyPathIsAStringEvenIfNotSet() {
    let violation = violation("irrelevant", Some(""), Value::from("irrelevant"), None);
    assert_eq!(violation.get_property_path(), "");
}

#[test]
fn testRetrievedMessageTemplateIsAStringEvenIfNotSet() {
    let violation = violation(
        "irrelevant",
        None,
        Value::from("irrelevant"),
        Some("irrelevant"),
    );
    assert_eq!(violation.get_message_template(), PhpString::from(""));
}
