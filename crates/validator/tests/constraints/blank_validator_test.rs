//! Port of BlankValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/BlankValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::blank::{Blank, BlankValidator};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(BlankValidator))
}

#[test]
fn testNullIsValid() {
    let mut test = test_case();
    test.validate(&Value::Null, &Blank::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testBlankIsValid() {
    let mut test = test_case();
    test.validate(&Value::from(""), &Blank::default_constraint())
        .unwrap();
    test.assert_no_violation();
}

#[test]
fn testInvalidValues() {
    let rows = [
        (Value::from("foobar"), "\"foobar\""),
        (Value::Int(0), "0"),
        (Value::Bool(false), "false"),
        (Value::Int(1234), "1234"),
    ];
    for (value, value_as_string) in rows {
        let mut test = test_case();
        let constraint = Blank::new(Some("myMessage"), Common::default());
        test.validate(&value, &constraint).unwrap();
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", value_as_string)
            .set_code(Blank::NOT_BLANK_ERROR)
            .assert_raised();
    }
}
