//! Port of NotNullValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotNullValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::not_null::{NotNull, NotNullValidator};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(NotNullValidator))
}

#[test]
fn testValidValues() {
    for value in [
        Value::Int(0),
        Value::Bool(false),
        Value::Bool(true),
        Value::from(""),
    ] {
        let mut test = test_case();
        test.validate(&value, &NotNull::default_constraint())
            .unwrap();
        test.assert_no_violation();
    }
}

#[test]
fn testNullIsInvalid() {
    let mut test = test_case();
    test.validate(
        &Value::Null,
        &NotNull::new(Some("myMessage"), Common::default()),
    )
    .unwrap();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "null")
        .set_code(NotNull::IS_NULL_ERROR)
        .assert_raised();
}
