//! NumberNormalizerTest.php at symfony/serializer. This port has no
//! `\GMP` class (as PHP without the gmp extension): the providers' GMP
//! cases are not yielded, and the gmp tests stay pending.
//!
//! Upstream: symfony/serializer Tests/Normalizer/NumberNormalizerTest.php

use php_value::bcmath::BcNumber;
use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, NumberNormalizer,
};

const NUMBER: &str = "BcMath\\Number";
const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";
const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException";

fn number(num: impl Into<Value>) -> Value {
    Value::new_object(BcNumber::new(&num.into()).unwrap())
}

#[test]
fn testSupportsNormalization() {
    let normalizer = NumberNormalizer;
    let cases: Vec<(&str, Value, bool)> = vec![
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
