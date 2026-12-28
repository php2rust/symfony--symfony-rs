//! NumberNormalizerTest.php at symfony/serializer, with `\GMP` objects
//! of `php2rs_rustfony_serializer::php::gmp` (as PHP with the gmp extension).
//!
//! Upstream: symfony/serializer Tests/Normalizer/NumberNormalizerTest.php

use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, NumberNormalizer,
};
use php2rs_rustfony_serializer::php::gmp::Gmp;

const NUMBER: &str = "BcMath\\Number";
const GMP: &str = "GMP";
const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";
const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException";

fn number(num: impl Into<Value>) -> Value {
    Value::new_object(BcNumber::new(&num.into()).unwrap())
}

/// `new \GMP($num)`.
fn gmp(num: impl Into<Value>) -> Value {
    Gmp::new(&num.into()).unwrap().value()
}

#[test]
fn testSupportsNormalization() {
    let normalizer = NumberNormalizer;
    let cases: Vec<(&str, Value, bool)> = vec![
        ("GMP object", gmp("0b111"), true),
        ("Number object", number("1.23"), true),
        (
            "object with similar properties as Number",
            StdClass::object(php_array!["value" => "1.23", "scale" => 2]),
            false,
        ),
        ("stdClass", StdClass::object(PhpArray::new()), false),
        ("string", Value::from("1.23"), false),
        ("float", Value::Float(1.23), false),
        ("null", Value::Null, false),
    ];
    for (name, data, expected) in cases {
        assert_eq!(
            normalizer
                .supports_normalization(&data, None, &PhpArray::new())
                .unwrap(),
            expected,
            "data set \"{name}\""
        );
    }
}

#[test]
fn testNormalizeBcMathNumber() {
    let cases = [
        ("Number with scale=2", number("1.23"), "1.23"),
        ("Number with scale=0", number("1"), "1"),
        ("Number with integer", number(123), "123"),
    ];
    for (name, data, expected) in cases {
        assert_eq!(
            NumberNormalizer
                .normalize(&data, None, &PhpArray::new())
                .unwrap(),
            Value::from(expected),
            "data set \"{name}\""
        );
    }
}

#[test]
fn testNormalizeBadValueThrows() {
    let cases = [
        ("stdClass", StdClass::object(PhpArray::new())),
        ("string", Value::from("1.23")),
        ("null", Value::Null),
    ];
    for (name, data) in cases {
        let error = NumberNormalizer
            .normalize(&data, None, &PhpArray::new())
            .unwrap_err();
        assert!(error.is_a(INVALID_ARGUMENT), "data set \"{name}\"");
        assert_eq!(
            error.get_message(),
            "The data must be an instance of \"BcMath\\Number\" or \"GMP\".",
            "data set \"{name}\""
        );
    }
}

#[test]
fn testSupportsBcMathNumberDenormalization() {
    assert!(
        !NumberNormalizer
            .supports_denormalization(&Value::Null, NUMBER, None, &PhpArray::new())
            .unwrap()
    );
}

#[test]
fn testDoesNotSupportOtherValuesDenormalization() {
    assert!(
        !NumberNormalizer
            .supports_denormalization(&Value::Null, "stdClass", None, &PhpArray::new())
            .unwrap()
    );
}

#[test]
fn testDenormalizeBcMathNumber() {
    let cases = [
        (
            "Number, string with decimal point",
            Value::from("1.23"),
            number("1.23"),
        ),
        (
            "Number, integer as string",
            Value::from("123"),
            number("123"),
        ),
        ("Number, integer", Value::Int(123), number("123")),
    ];
    for (name, data, expected) in cases {
        let actual = NumberNormalizer
            .denormalize(data, NUMBER, None, &PhpArray::new())
            .unwrap();
        let actual = actual
            .as_object()
            .unwrap()
            .downcast_ref::<BcNumber>()
            .unwrap();
        let expected = expected
            .as_object()
            .unwrap()
            .downcast_ref::<BcNumber>()
            .unwrap();
        assert_eq!(actual, expected, "data set \"{name}\"");
    }
}

#[test]
fn testDenormalizeBadBcMathNumberValueThrows() {
    let message = "The data must be a \"string\" representing a decimal number, or an \"int\".";
    let cases = [
        ("Number, null", Value::Null),
        ("Number, boolean", Value::Bool(true)),
        ("Number, object", StdClass::object(PhpArray::new())),
        ("Number, non-numeric string", Value::from("foobar")),
        ("Number, float", Value::Float(1.23)),
    ];
    for (name, data) in cases {
        let error = NumberNormalizer
            .denormalize(data, NUMBER, None, &PhpArray::new())
            .unwrap_err();
        assert!(error.is_a(NOT_NORMALIZABLE), "data set \"{name}\"");
        assert_eq!(error.get_message(), message, "data set \"{name}\"");
    }
}

#[test]
fn testDenormalizeBadValueThrows() {
    let error = NumberNormalizer
        .denormalize(Value::from("1.23"), "stdClass", None, &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert_eq!(
        error.get_message(),
        "Only \"BcMath\\Number\" and \"GMP\" types are supported."
    );
}

#[test]
fn testDenormalizeUnsupportedTypeThrows() {
    let cases = [
        ("null", Value::Null),
        ("array", Value::Array(PhpArray::new())),
        ("boolean", Value::Bool(true)),
        ("float", Value::Float(1.23)),
    ];
    for (name, data) in cases {
        let error = NumberNormalizer
            .denormalize(data, "stdClass", None, &PhpArray::new())
            .unwrap_err();
        assert!(error.is_a(INVALID_ARGUMENT), "data set \"{name}\"");
        assert_eq!(
            error.get_message(),
            "Only \"BcMath\\Number\" and \"GMP\" types are supported.",
            "data set \"{name}\""
        );
    }
}

#[test]
fn testNormalizeGmp() {
    let cases = [
        ("GMP hex", gmp("0x10"), "16"),
        ("GMP base=10", gmp("10"), "10"),
    ];
    for (name, data, expected) in cases {
        assert_eq!(
            NumberNormalizer
                .normalize(&data, None, &PhpArray::new())
                .unwrap(),
            Value::from(expected),
            "data set \"{name}\""
        );
    }
}

#[test]
fn testSupportsGmpDenormalization() {
    assert!(
        !NumberNormalizer
            .supports_denormalization(&Value::Null, GMP, None, &PhpArray::new())
            .unwrap()
    );
}

#[test]
fn testDenormalizeGmp() {
    let cases = [
        (
            "GMP, large number",
            Value::from("9223372036854775808"),
            gmp("9223372036854775808"),
        ),
        ("GMP, integer", Value::Int(123), gmp("123")),
    ];
    for (name, data, expected) in cases {
        let actual = NumberNormalizer
            .denormalize(data, GMP, None, &PhpArray::new())
            .unwrap();
        let downcast = |value: &Value| {
            value
                .as_object()
                .unwrap()
                .downcast_ref::<Gmp>()
                .unwrap()
                .clone()
        };
        assert_eq!(
            downcast(&actual),
            downcast(&expected),
            "data set \"{name}\""
        );
    }
}

#[test]
fn testDenormalizeBadGmpValueThrows() {
    let message = "The data must be a \"string\" representing an integer, or an \"int\".";
    let cases = [
        ("GMP, null", Value::Null),
        ("GMP, boolean", Value::Bool(true)),
        ("GMP, object", StdClass::object(PhpArray::new())),
        ("GMP, non-numeric string", Value::from("foobar")),
        ("GMP, scale > 0", Value::from("1.23")),
        ("GMP, float", Value::Float(1.23)),
    ];
    for (name, data) in cases {
        let error = NumberNormalizer
            .denormalize(data, GMP, None, &PhpArray::new())
            .unwrap_err();
        assert!(error.is_a(NOT_NORMALIZABLE), "data set \"{name}\"");
        assert_eq!(error.get_message(), message, "data set \"{name}\"");
    }
}
