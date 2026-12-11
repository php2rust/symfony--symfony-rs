//! Port of ConstraintValidatorTestCaseTest.php.
//! `testAssertingContextualValidatorRemainingExpectationsThrow` is
//! pending: it uses the `DateTime` constraint, which is not ported.
//!
//! Upstream: symfony/validator Tests/Test/ConstraintValidatorTestCaseTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_validator::constraint::{Constraint, ConstraintRef};
use symfony_validator::constraint_validator::ConstraintValidatorInterface;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::test::ConstraintValidatorTestCase;
use symfony_validator::validator::Constraints;

/// `TestCustomValidator`: validates the value with `NotNull` at `k1`.
struct TestCustomValidator;

impl ConstraintValidatorInterface for TestCustomValidator {
    fn validate(
        &self,
        value: &Value,
        _constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), symfony_validator::Error> {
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
