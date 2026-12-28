//! Port of ConstraintValidatorTestCaseTest.php.
//!
//! Upstream: symfony/validator Tests/Test/ConstraintValidatorTestCaseTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintRef};
use php2rs_rustfony_validator::constraint_validator::ConstraintValidatorInterface;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::date_time::DateTime;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validator::Constraints;

/// `TestCustomValidator`: validates the value with `NotNull` at `k1`.
struct TestCustomValidator;

impl ConstraintValidatorInterface for TestCustomValidator {
    fn validate(
        &self,
        value: &Value,
        _constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), php2rs_rustfony_validator::Error> {
        let validator = context.get_validator();
        let mut validator = validator.in_context(context);

        validator.at_path("k1")?;
        let not_null: ConstraintRef = Arc::new(NotNull::new(None, Common::default()));
        validator.validate(value, Some(Constraints::List(vec![not_null])), None)
    }
}

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(TestCustomValidator))
}

#[test]
fn testSetGroupAllowsNull() {
    let mut test = test_case();
    test.set_group(Some("Other"));
    test.set_group(None);

    assert_eq!(test.group, "Other");
    assert_eq!(test.context.get_group(), None);
}

#[test]
fn testAssertingContextualValidatorRemainingExpectationsThrow()
-> Result<(), php2rs_rustfony_validator::Error> {
    let mut test = test_case();
    let not_null: ConstraintRef = Arc::new(NotNull::new(None, Common::default()));
    let date_time = || -> ConstraintRef { Arc::new(DateTime::default()) };
    test.expect_validate_value_at(
        0,
        "k1",
        Value::from("ccc"),
        Constraints::List(vec![not_null]),
        None,
    );
    test.expect_validate_value_at(
        1,
        "k2",
        Value::from("ccc"),
        Constraints::List(vec![date_time()]),
        None,
    );

    let constraint = test.constraint.clone();
    test.validate(&Value::from("ccc"), &*constraint)?;

    // Simulate __destruct to assert it throws
    assert_eq!(
        test.verify_expectations(),
        Err("Some expected validation calls for paths were not done.".to_owned())
    );

    // Actually fulfill expectations so real __destruct doesn't throw
    let validator = test.context.get_validator();
    let mut contextual = validator.in_context(&mut test.context);
    contextual.at_path("k2")?;
    contextual.validate(
        &Value::from("ccc"),
        Some(Constraints::List(vec![date_time()])),
        None,
    )?;
    Ok(())
}
