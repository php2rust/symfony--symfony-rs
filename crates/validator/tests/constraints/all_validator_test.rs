//! Port of AllValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/AllValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::all::{All, AllValidator};
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validator::Constraints;

use crate::common::TestResult;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(AllValidator))
}

/// `new Range(min: 4)`.
fn range_min_4() -> ConstraintRef {
    match Range::new(RangeOptions {
        min: Value::Int(4),
        ..RangeOptions::default()
    }) {
        Ok(range) => Arc::new(range),
        Err(error) => panic!("{error:?}"),
    }
}

fn all(constraints: &[ConstraintRef]) -> All {
    match All::new(list(constraints.iter().cloned()), Common::default()) {
        Ok(all) => all,
        Err(error) => panic!("{error:?}"),
    }
}

fn five_six_seven() -> PhpArray {
    (0_i64..).zip([5, 6, 7].map(Value::Int)).collect()
}

/// `getValidArguments()`.
fn valid_arguments() -> Vec<Value> {
    vec![
        Value::Array(five_six_seven()),
        Value::new_object(ArrayObject::new(five_six_seven())),
    ]
}

#[test]
fn testNullIsValid() -> TestResult {
    let mut test = test_case();
    test.validate(&Value::Null, &all(&[range_min_4()]))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testThrowsExceptionIfNotTraversable() {
    let mut test = test_case();
    let result = test.validate(&Value::from("foo.barbar"), &all(&[range_min_4()]));
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

fn assert_walks(constraints: &[ConstraintRef]) -> TestResult {
    for array in valid_arguments() {
        let mut test = test_case();
        for (i, (_, value)) in five_six_seven().iter().enumerate() {
            test.expect_validate_value_at(
                i64::try_from(i)?,
                &format!("[{i}]"),
                value.clone(),
                Constraints::List(constraints.to_vec()),
                None,
            );
        }
        test.validate(&array, &all(constraints))?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testWalkSingleConstraint() -> TestResult {
    assert_walks(&[range_min_4()])
}

#[test]
fn testWalkMultipleConstraints() -> TestResult {
    assert_walks(&[
        range_min_4(),
        Arc::new(NotNull::new(None, Common::default())),
    ])
}
