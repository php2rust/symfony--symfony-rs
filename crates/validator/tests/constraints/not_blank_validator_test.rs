//! Port of NotBlankValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotBlankValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::not_blank::{
    NotBlank, NotBlankOptions, NotBlankValidator,
};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::common::{TestResult, empty_array};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(NotBlankValidator))
}

fn my_message(allow_null: Option<bool>, normalizer: Option<Normalizer>) -> NotBlank {
    NotBlank::new(NotBlankOptions {
        message: Some("myMessage".to_owned()),
        allow_null,
        normalizer,
        ..NotBlankOptions::default()
    })
}

/// Validates `value` and expects one violation with `value_as_string`.
fn assert_blank(value: &Value, constraint: &NotBlank, value_as_string: &str) -> TestResult {
    let mut test = test_case();
    test.validate(value, constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", value_as_string)
        .set_code(NotBlank::IS_BLANK_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testValidValues() {
    let rows = [
        Value::from("foobar"),
        Value::Int(0),
        Value::Float(0.0),
        Value::from("0"),
        Value::Int(1234),
    ];
    for value in rows {
        let mut test = test_case();
        test.validate(&value, &NotBlank::new(NotBlankOptions::default()))
            .unwrap();
        test.assert_no_violation();
    }
}

#[test]
fn testNullIsInvalid() -> TestResult {
    assert_blank(&Value::Null, &my_message(None, None), "null")
}

#[test]
fn testBlankIsInvalid() -> TestResult {
    assert_blank(&Value::from(""), &my_message(None, None), "\"\"")
}

#[test]
fn testFalseIsInvalid() -> TestResult {
    assert_blank(&Value::Bool(false), &my_message(None, None), "false")
}

#[test]
fn testEmptyArrayIsInvalid() -> TestResult {
    assert_blank(&empty_array(), &my_message(None, None), "array")
}

#[test]
fn testAllowNullTrue() {
    let mut test = test_case();
    test.validate(&Value::Null, &my_message(Some(true), None))
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testAllowNullFalse() -> TestResult {
    assert_blank(&Value::Null, &my_message(Some(false), None), "null")
}

#[test]
fn testNormalizedStringIsInvalid() -> TestResult {
    for value in ["\x20", "\x09\x09", "\x0A", "\x0D\x0D", "\x00", "\x0B\x0B"] {
        assert_blank(
            &Value::from(value),
            &my_message(None, Some(Normalizer::trim())),
            "\"\"",
        )?;
    }
    Ok(())
}
