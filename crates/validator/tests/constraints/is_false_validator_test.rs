//! Port of IsFalseValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsFalseValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::is_false::{IsFalse, IsFalseValidator};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IsFalseValidator))
}

#[test]
fn testNullIsValid() {
    let mut test = test_case();
    test.validate(&Value::Null, &IsFalse::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testFalseIsValid() {
    let mut test = test_case();
    test.validate(&Value::Bool(false), &IsFalse::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testTrueIsInvalid() {
    let mut test = test_case();
    test.validate(
        &Value::Bool(true),
        &IsFalse::new(Some("myMessage"), Common::default()),
    )
    .unwrap();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "true")
        .set_code(IsFalse::NOT_FALSE_ERROR)
        .assert_raised();
}
