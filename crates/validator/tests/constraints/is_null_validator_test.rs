//! Port of IsNullValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsNullValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::is_null::{IsNull, IsNullValidator};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::common::{TestResult, empty_array, now, std_class};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IsNullValidator))
}

/// `getInvalidValues()`.
fn invalid_values() -> Vec<(Value, &'static str)> {
    vec![
        (Value::Int(0), "0"),
        (Value::Bool(false), "false"),
        (Value::Bool(true), "true"),
        (Value::from(""), "\"\""),
        (Value::from("foo bar"), "\"foo bar\""),
        (now(), "object"),
        (std_class(), "object"),
        (empty_array(), "array"),
    ]
}

#[test]
fn testNullIsValid() {
    let mut test = test_case();
    test.validate(&Value::Null, &IsNull::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

fn check_invalid_values() -> TestResult {
    for (value, value_as_string) in invalid_values() {
        let mut test = test_case();
        let constraint = IsNull::new(Some("myMessage"), Common::default());
        test.validate(&value, &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", value_as_string)
            .set_code(IsNull::NOT_NULL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidValues() -> TestResult {
    check_invalid_values()
}

#[test]
fn testInvalidValuesNamed() -> TestResult {
    check_invalid_values()
}
