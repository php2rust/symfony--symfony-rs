//! Port of GreaterThanOrEqualValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanOrEqualValidatorTest.php
use std::sync::Arc;

use symfony_validator::ConstraintRef;
use symfony_validator::constraints::comparisons::{
    GreaterThanOrEqual, GreaterThanOrEqualValidator,
};
use symfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, NULL, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(GreaterThanOrEqualValidator::default()),
        create_constraint: |options| {
            GreaterThanOrEqual::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: GreaterThanOrEqual::TOO_LOW_ERROR,
        all_valid_comparisons: || case::valid_with_immutable(&provide_valid_comparisons()),
        valid_comparisons_to_property_path: &[5, 6],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideValidComparisons()`.
fn provide_valid_comparisons() -> Vec<(Arg, Arg)> {
    vec![
        (Arg::from(3), Arg::from(2)),
        (Arg::from(1), Arg::from(1)),
        (Arg::Date("2010/01/01"), Arg::Date("2000/01/01")),
        (Arg::Date("2000/01/01"), Arg::Date("2000/01/01")),
        (Arg::Date("2010/01/01"), Arg::from("2000/01/01")),
        (Arg::Date("2000/01/01"), Arg::from("2000/01/01")),
        (Arg::Date("2010/01/01 UTC"), Arg::from("2000/01/01 UTC")),
        (Arg::Date("2000/01/01 UTC"), Arg::from("2000/01/01 UTC")),
        (Arg::from("a"), Arg::from("a")),
        (Arg::from("z"), Arg::from("a")),
        (Arg::from("15"), Arg::from(10)),
        (Arg::from([1]), Arg::from([1])),
        (Arg::from(true), Arg::from(true)),
        (Arg::Object(5), Arg::from("5")),
        (NULL, Arg::from(1)),
    ]
}

/// `provideInvalidComparisons()`.
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![
        (Arg::from(1), "1", Arg::from(2), "2", "int"),
        (
            Arg::Date("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::Date("2005/01/01"),
            "Jan 1, 2005, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from("2005/01/01"),
            "Jan 1, 2005, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2000/01/01 UTC"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from("2005/01/01 UTC"),
            "Jan 1, 2005, 12:00\u{202F}AM",
            "DateTime",
        ),
        (Arg::from("b"), "\"b\"", Arg::from("c"), "\"c\"", "string"),
        (Arg::from("abc"), "\"abc\"", Arg::from(10), "10", "int"),
        (
            Arg::Date("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from(0),
            "0",
            "int",
        ),
        (
            Arg::from(5),
            "5",
            Arg::Date("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (Arg::from([1]), "array", Arg::from(10), "10", "int"),
        (Arg::from([1]), "array", Arg::from("10"), "\"10\"", "string"),
        (Arg::from(true), "true", Arg::from(100), "100", "int"),
        (Arg::from(false), "false", Arg::from(0), "0", "int"),
        (Arg::from(true), "true", Arg::from("10"), "\"10\"", "string"),
        (Arg::std_class(), "object", Arg::from(0), "0", "int"),
        (
            Arg::std_class(),
            "object",
            Arg::from("10"),
            "\"10\"",
            "string",
        ),
        (
            Arg::from("abc"),
            "\"abc\"",
            Arg::from("5"),
            "\"5\"",
            "string",
        ),
    ]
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

#[test]
fn testInvalidStringDateAtPropertyPath() -> Result<(), Error> {
    case::invalid_string_date_at_property_path(&spec())
}
