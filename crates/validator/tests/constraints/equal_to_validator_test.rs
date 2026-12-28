//! Port of EqualToValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/EqualToValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::comparisons::{EqualTo, EqualToValidator};
use php2rs_rustfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, NULL, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(EqualToValidator::default()),
        create_constraint: |options| EqualTo::new(options).map(|c| Arc::new(c) as ConstraintRef),
        error_code: EqualTo::NOT_EQUAL_ERROR,
        all_valid_comparisons: || case::valid_with_immutable(&provide_valid_comparisons()),
        valid_comparisons_to_property_path: &[5],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideValidComparisons()`.
fn provide_valid_comparisons() -> Vec<(Arg, Arg)> {
    vec![
        (Arg::from(3), Arg::from(3)),
        (Arg::from(3), Arg::from("3")),
        (Arg::from("a"), Arg::from("a")),
        (Arg::Date("2000-01-01"), Arg::Date("2000-01-01")),
        (Arg::Date("2000-01-01"), Arg::from("2000-01-01")),
        (Arg::Date("2000-01-01 UTC"), Arg::from("2000-01-01 UTC")),
        (Arg::Object(5), Arg::Object(5)),
        (NULL, Arg::from(1)),
    ]
}

/// `provideInvalidComparisons()`.
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![
        (Arg::from(1), "1", Arg::from(2), "2", "int"),
        (
            Arg::from("22"),
            "\"22\"",
            Arg::from("333"),
            "\"333\"",
            "string",
        ),
        (
            Arg::Date("2001-01-01"),
            "Jan 1, 2001, 12:00\u{202F}AM",
            Arg::Date("2000-01-01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2001-01-01"),
            "Jan 1, 2001, 12:00\u{202F}AM",
            Arg::from("2000-01-01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2001-01-01 UTC"),
            "Jan 1, 2001, 12:00\u{202F}AM",
            Arg::from("2000-01-01 UTC"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Object(4),
            "4",
            Arg::Object(5),
            "5",
            "Symfony\\Component\\Validator\\Tests\\Constraints\\ComparisonTest_Class",
        ),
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
    case::compare_with_null_violation(&spec(), case::comparison_object(Value::Null))
}

#[test]
fn testCompareWithUninitializedPropertyAtPropertyPath() -> Result<(), Error> {
    case::compare_with_null_violation(&spec(), case::typed_dummy())
}

#[test]
fn testInvalidStringDateAtPropertyPath() -> Result<(), Error> {
    case::invalid_string_date_at_property_path(&spec())
}
