//! Port of IsTrueValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsTrueValidatorTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::is_true::{IsTrue, IsTrueValidator};
use symfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IsTrueValidator))
}

#[test]
fn testNullIsValid() {
    let mut test = test_case();
    test.validate(&Value::Null, &IsTrue::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testTrueIsValid() {
    let mut test = test_case();
    test.validate(&Value::Bool(true), &IsTrue::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testFalseIsInvalid() {
    let mut test = test_case();
    test.validate(
        &Value::Bool(false),
        &IsTrue::new(Some("myMessage"), Common::default()),
    )
    .unwrap();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "false")
        .set_code(IsTrue::NOT_TRUE_ERROR)
        .assert_raised();
}
