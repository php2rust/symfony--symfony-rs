//! Port of CompoundValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CompoundValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::compound::CompoundValidator;
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::fixtures::dummy_compound_constraint;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CompoundValidator))
}

#[test]
fn testValidValue() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("foo"), &dummy_compound_constraint()?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidateWithConstraints() -> Result<(), Error> {
    let mut test = test_case();
    let value = Value::from("foo");
    let constraint = dummy_compound_constraint()?;

    test.expect_validate_value(0, value.clone(), constraint.constraints.clone(), None);

    test.validate(&value, &constraint)?;

    test.assert_no_violation();
    Ok(())
}
