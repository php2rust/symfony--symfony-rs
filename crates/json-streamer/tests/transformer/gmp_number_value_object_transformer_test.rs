//! Port of symfony/json-streamer Tests/Transformer/GmpNumberValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/GmpNumberValueObjectTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    GmpNumberValueObjectTransformer, ValueObjectTransformerInterface,
};
use symfony_php_classes::gmp::Gmp;

use crate::support::{INVALID_ARGUMENT, assert_invalid_argument, std_class};

/// `new \GMP($number)`.
fn number(number: impl Into<Value>) -> Value {
    Value::new_object(Gmp::new(&number.into()).unwrap())
}

/// `$this->assertEquals($expected, $actual)` of two numbers.
fn assert_number_equals(expected: &Value, actual: &Value) {
    let shown = |value: &Value| {
        let object = value.as_object().unwrap();
        (object.class().to_owned(), object.to_php_string().unwrap())
    };
    assert_eq!(shown(expected), shown(actual));
}

#[test]
fn testTransform() {
    for (expected, number) in [
        ("42", number(42)),
        ("16", number("0x10")),
        ("0", number(0)),
        ("-123", number(-123)),
        ("99999999999999999999", number("99999999999999999999")),
    ] {
        let transformed = GmpNumberValueObjectTransformer
            .transform(&number, &PhpArray::new())
            .unwrap();
        assert_eq!(Value::from(expected), transformed);
    }
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = GmpNumberValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The native value must be an instance of \"\\GMP\".");
}

#[test]
fn testReverseTransform() {
    for (expected, scalar) in [
        (number(42), Value::from(42)),
        (number("123"), Value::from("123")),
        (
            number("9223372036854775808"),
            Value::from("9223372036854775808"),
        ),
        (number(0), Value::from(0)),
        (number("-123"), Value::from("-123")),
    ] {
        let actual = GmpNumberValueObjectTransformer
            .reverse_transform(&scalar, &PhpArray::new())
            .unwrap();
        assert_number_equals(&expected, &actual);
    }
}

#[test]
#[expect(clippy::approx_constant, reason = "the value of the upstream test")]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = GmpNumberValueObjectTransformer
        .reverse_transform(&Value::from(3.14), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The JSON value must be a string or an integer.");
}

#[test]
fn testReverseTransformThrowWhenInvalidGmpString() {
    let error = GmpNumberValueObjectTransformer
        .reverse_transform(&Value::from("not-a-number"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT), "{error}");
}
