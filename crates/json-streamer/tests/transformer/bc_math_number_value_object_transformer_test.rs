//! Port of symfony/json-streamer Tests/Transformer/BcMathNumberValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/BcMathNumberValueObjectTransformerTest.php

use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    BcMathNumberValueObjectTransformer, ValueObjectTransformerInterface,
};

use crate::support::{INVALID_ARGUMENT, assert_invalid_argument, std_class};

/// `new BcMath\Number($number)`.
fn number(number: impl Into<Value>) -> Value {
    Value::new_object(BcNumber::new(&number.into()).unwrap())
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
        ("3.14", number("3.14")),
        ("0", number(0)),
        ("-123", number(-123)),
    ] {
        let transformed = BcMathNumberValueObjectTransformer
            .transform(&number, &PhpArray::new())
            .unwrap();
        assert_eq!(Value::from(expected), transformed);
    }
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = BcMathNumberValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must be an instance of \"BcMath\\Number\".",
    );
}

#[test]
fn testReverseTransform() {
    for (expected, scalar) in [
        (number(42), Value::from(42)),
        (number("3.14"), Value::from("3.14")),
        (number("123"), Value::from("123")),
        (number(0), Value::from(0)),
        (number("-123"), Value::from("-123")),
    ] {
        let actual = BcMathNumberValueObjectTransformer
            .reverse_transform(&scalar, &PhpArray::new())
            .unwrap();
        assert_number_equals(&expected, &actual);
    }
}

#[test]
#[expect(clippy::approx_constant, reason = "the value of the upstream test")]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = BcMathNumberValueObjectTransformer
        .reverse_transform(&Value::from(3.14), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The JSON value must be a string or an integer.");
}

#[test]
fn testReverseTransformThrowWhenInvalidNumberString() {
    let error = BcMathNumberValueObjectTransformer
        .reverse_transform(&Value::from("not-a-number"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT), "{error}");
}
