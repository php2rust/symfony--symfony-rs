//! Port of GreaterThanOrEqualValidatorTest.php. Its date rows are `2000/01/01` dates, which the pinned php-date does
//! not read yet (compatibility-tools PR 37), so testValidComparisonToValue
//! and testInvalidComparisonToValue wait for the pin to move.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanOrEqualValidatorTest.php
use std::sync::Arc;

use symfony_validator::ConstraintRef;
use symfony_validator::constraints::comparisons::{
    GreaterThanOrEqual, GreaterThanOrEqualValidator,
};
use symfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(GreaterThanOrEqualValidator::default()),
        create_constraint: |options| {
            GreaterThanOrEqual::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: GreaterThanOrEqual::TOO_LOW_ERROR,
        all_valid_comparisons: Vec::new,
        valid_comparisons_to_property_path: &[5, 6],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideInvalidComparisons()`.
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![(Arg::from(1), "1", Arg::from(2), "2", "int")]
}

#[test]
fn testThrowsConstraintExceptionIfNoValueOrPropertyPath() {
    case::throws_constraint_exception_if_no_value_or_property_path(&spec());
}

#[test]
fn testThrowsConstraintExceptionIfBothValueAndPropertyPath() {
    case::throws_constraint_exception_if_both_value_and_property_path(&spec());
}

#[test]
fn testValidComparisonToPropertyPath() -> Result<(), Error> {
    case::valid_comparison_to_property_path(&spec())
}

#[test]
fn testNoViolationOnNullObjectWithPropertyPath() -> Result<(), Error> {
    case::no_violation_on_null_object_with_property_path(&spec())
}

#[test]
fn testInvalidValuePath() {
    case::invalid_value_path(&spec());
}

#[test]
fn testInvalidComparisonToPropertyPathAddsPathAsParameter() -> Result<(), Error> {
    case::invalid_comparison_to_property_path_adds_path_as_parameter(&spec())
}

#[test]
fn testThrowsOnInvalidStringDates() {
    case::throws_on_invalid_string_dates(&spec());
}

#[test]
fn testCompareWithNullValueAtPropertyAt() -> Result<(), Error> {
    case::compare_with_null_value_at_property_at(&spec())
}

#[test]
fn testCompareWithUninitializedPropertyAtPropertyPath() -> Result<(), Error> {
    case::compare_with_uninitialized_property_at_property_path(&spec())
}
