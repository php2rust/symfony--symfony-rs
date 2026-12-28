//! Port of TypeValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TypeValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::stream::fopen;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::type_constraint::{Type, TypeNames, TypeValidator};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(TypeValidator))
}

fn constraint(r#type: impl Into<TypeNames>, message: Option<&str>) -> Type {
    match Type::new(
        Some(r#type.into()),
        message.map(str::to_owned),
        Common::default(),
    ) {
        Ok(constraint) => constraint,
        Err(error) => panic!("{error:?}"),
    }
}

fn text(value: &str) -> Value {
    Value::from(value)
}

fn list(values: &[i64]) -> Value {
    Value::Array(
        (0_i64..)
            .zip(values.iter().map(|&v| Value::Int(v)))
            .collect(),
    )
}

fn map(entries: &[(&str, i64)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, Value::Int(*value));
    }
    Value::Array(array)
}

/// `[1 => 1]`.
fn one_at_one() -> Value {
    Value::Array(std::iter::once((1_i64, Value::Int(1))).collect())
}

fn object() -> Value {
    Value::new_object(StdClass::from_array(PhpArray::new()))
}

/// `createFile()`: `fopen(__FILE__, 'r')`.
fn file() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/constraints/type_validator_test.rs"
    );
    match fopen(path.as_bytes(), b"r") {
        Ok(Some(resource)) => Value::Resource(resource),
        other => panic!("{other:?}"),
    }
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &constraint("integer", None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyIsValidIfString() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&text(""), &constraint("string", None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyIsInvalidIfNoString() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&text(""), &constraint("integer", Some("myMessage")))?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"\"")
        .set_parameter("{{ type }}", "integer")
        .set_code(Type::INVALID_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

/// `getValidValues()`.
fn get_valid_values() -> Vec<(Value, &'static str)> {
    let object = object();
    let file = file();
    vec![
        (Value::Bool(true), "Boolean"),
        (Value::Bool(false), "Boolean"),
        (Value::Bool(true), "boolean"),
        (Value::Bool(false), "boolean"),
        (Value::Bool(true), "bool"),
        (Value::Bool(false), "bool"),
        (Value::Int(0), "numeric"),
        (text("0"), "numeric"),
        (Value::Float(1.5), "numeric"),
        (text("1.5"), "numeric"),
        (Value::Int(0), "integer"),
        (Value::Float(1.5), "float"),
        (Value::Float(f64::NAN), "float"),
        (Value::Float(f64::INFINITY), "float"),
        (Value::Float(1.5), "finite-float"),
        (Value::Int(0), "number"),
        (Value::Float(1.5), "number"),
        (Value::Float(f64::INFINITY), "number"),
        (Value::Float(1.5), "finite-number"),
        (text("12345"), "string"),
        (list(&[]), "array"),
        (list(&[]), "list"),
        (list(&[1, 2, 3]), "list"),
        (map(&[("abc", 1)]), "associative_array"),
        (one_at_one(), "associative_array"),
        (object.clone(), "object"),
        (object, "stdClass"),
        (file, "resource"),
        (text("12345"), "digit"),
        (text("12a34"), "alnum"),
        (text("abcde"), "alpha"),
        (text("\n\r\t"), "cntrl"),
        (text("arf12"), "graph"),
        (text("abcde"), "lower"),
        (text("ABCDE"), "upper"),
        (text("arf12"), "print"),
        (text("*&$()"), "punct"),
        (text("\n\r\t"), "space"),
        (text("AB10BC99"), "xdigit"),
    ]
}

#[test]
fn testValidValues() -> Result<(), Error> {
    for (value, r#type) in get_valid_values() {
        let mut test = test_case();
        test.validate(&value, &constraint(r#type, None))?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getInvalidValues()`.
fn get_invalid_values() -> Vec<(Value, &'static str, &'static str)> {
    let object = object();
    let file = file();
    vec![
        (text("foobar"), "numeric", "\"foobar\""),
        (text("foobar"), "boolean", "\"foobar\""),
        (text("0"), "integer", "\"0\""),
        (Value::Float(f64::NAN), "integer", "NAN"),
        (Value::Float(f64::INFINITY), "integer", "INF"),
        (text("1.5"), "float", "\"1.5\""),
        (text("1.5"), "finite-float", "\"1.5\""),
        (Value::Float(f64::NAN), "finite-float", "NAN"),
        (Value::Float(f64::INFINITY), "finite-float", "INF"),
        (text("0"), "number", "\"0\""),
        (Value::Float(f64::NAN), "number", "NAN"),
        (text("0"), "finite-number", "\"0\""),
        (Value::Float(f64::NAN), "finite-number", "NAN"),
        (Value::Float(f64::INFINITY), "finite-number", "INF"),
        (Value::Int(12345), "string", "12345"),
        (object.clone(), "boolean", "object"),
        (object.clone(), "numeric", "object"),
        (object.clone(), "integer", "object"),
        (object.clone(), "float", "object"),
        (object.clone(), "string", "object"),
        (object, "resource", "object"),
        (file.clone(), "boolean", "resource"),
        (file.clone(), "numeric", "resource"),
        (file.clone(), "integer", "resource"),
        (file.clone(), "float", "resource"),
        (file.clone(), "string", "resource"),
        (file, "object", "resource"),
        (one_at_one(), "list", "array"),
        (map(&[("abc", 1)]), "list", "array"),
        (text("abcd1"), "list", "\"abcd1\""),
        (list(&[]), "associative_array", "array"),
        (list(&[1, 2, 3]), "associative_array", "array"),
        (text("abcd1"), "associative_array", "\"abcd1\""),
        (text("12a34"), "digit", "\"12a34\""),
        (text("1a#23"), "alnum", "\"1a#23\""),
        (text("abcd1"), "alpha", "\"abcd1\""),
        (text("\nabc"), "cntrl", "\"\nabc\""),
        (text("abc\n"), "graph", "\"abc\n\""),
        (text("abCDE"), "lower", "\"abCDE\""),
        (text("ABcde"), "upper", "\"ABcde\""),
        (text("\nabc"), "print", "\"\nabc\""),
        (text("abc&$!"), "punct", "\"abc&$!\""),
        (text("\nabc"), "space", "\"\nabc\""),
        (text("AR1012"), "xdigit", "\"AR1012\""),
    ]
}

#[test]
fn testInvalidValues() -> Result<(), Error> {
    for (value, r#type, value_as_string) in get_invalid_values() {
        let mut test = test_case();
        test.validate(&value, &constraint(r#type, Some("myMessage")))?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", value_as_string)
            .set_parameter("{{ type }}", r#type)
            .set_code(Type::INVALID_TYPE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testValidValuesMultipleTypes() -> Result<(), Error> {
    for value in [text("12345"), list(&[])] {
        let mut test = test_case();
        test.validate(&value, &constraint(["array", "string"], None))?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testInvalidValuesMultipleTypes() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &text("12345"),
        &constraint(["boolean", "array"], Some("myMessage")),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"12345\"")
        .set_parameter("{{ type }}", ["boolean", "array"].join("|").as_str())
        .set_code(Type::INVALID_TYPE_ERROR)
        .assert_raised();
    Ok(())
}
