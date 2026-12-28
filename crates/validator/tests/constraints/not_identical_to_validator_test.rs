//! Port of NotIdenticalToValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotIdenticalToValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::comparisons::{
    NotIdenticalTo, NotIdenticalToValidator,
};
use php2rs_rustfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, Invalid, NULL, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(NotIdenticalToValidator::default()),
        create_constraint: |options| {
            NotIdenticalTo::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: NotIdenticalTo::IS_IDENTICAL_ERROR,
        all_valid_comparisons: || case::valid_with_immutable(&provide_valid_comparisons()),
        valid_comparisons_to_property_path: &[0],
        all_invalid_comparisons: provide_all_invalid_comparisons,
    }
}

/// `provideValidComparisons()`.
fn provide_valid_comparisons() -> Vec<(Arg, Arg)> {
    vec![
        (Arg::from(1), Arg::from(2)),
        (Arg::from("2"), Arg::from(2)),
        (Arg::from("22"), Arg::from("333")),
        (Arg::Date("2001-01-01"), Arg::Date("2000-01-01")),
        (Arg::Date("2000-01-01"), Arg::Date("2000-01-01")),
        (Arg::Date("2001-01-01"), Arg::from("2000-01-01")),
        (Arg::Date("2000-01-01"), Arg::from("2000-01-01")),
        (Arg::Date("2001-01-01"), Arg::from("2000-01-01")),
        (Arg::Date("2000-01-01 UTC"), Arg::from("2000-01-01 UTC")),
        (NULL, Arg::from(1)),
    ]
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
fn testValidComparisonToValue() -> Result<(), Error> {
    case::valid_comparison_to_value(&spec())
}

#[test]
fn testInvalidComparisonToValue() -> Result<(), Error> {
    case::invalid_comparison_to_value(&spec())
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

/// `provideAllInvalidComparisons()`: `provideInvalidComparisons()`
/// without `addPhp5Dot5Comparisons()`, which does not keep identical
/// objects.
fn provide_all_invalid_comparisons() -> Vec<Invalid> {
    let date = case::mutable("2000-01-01");
    let object = Value::Object(case::comparison_object(Value::Int(2)));
    vec![
        Invalid::row((Arg::from(3), "3", Arg::from(3), "3", "int")),
        Invalid::row((Arg::from("a"), "\"a\"", Arg::from("a"), "\"a\"", "string")),
        Invalid::same(date, "Jan 1, 2000, 12:00\u{202F}AM", "DateTime"),
        Invalid::same(
            object,
            "2",
            "Symfony\\Component\\Validator\\Tests\\Constraints\\ComparisonTest_Class",
        ),
    ]
}

#[test]
fn testInvalidStringDateAtPropertyPath() -> Result<(), Error> {
    case::invalid_string_date_at_property_path_is_valid(&spec())
}
