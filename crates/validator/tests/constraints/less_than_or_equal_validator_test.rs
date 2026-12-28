//! Port of LessThanOrEqualValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LessThanOrEqualValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::comparisons::{
    LessThanOrEqual, LessThanOrEqualValidator,
};
use php2rs_rustfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, NULL, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(LessThanOrEqualValidator::default()),
        create_constraint: |options| {
            LessThanOrEqual::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: LessThanOrEqual::TOO_HIGH_ERROR,
        all_valid_comparisons: || case::valid_with_immutable(&provide_valid_comparisons()),
        valid_comparisons_to_property_path: &[4, 5],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideValidComparisons()`.
fn provide_valid_comparisons() -> Vec<(Arg, Arg)> {
    vec![
        (Arg::from(1), Arg::from(2)),
        (Arg::from(1), Arg::from(1)),
        (Arg::Date("2000-01-01"), Arg::Date("2000-01-01")),
        (Arg::Date("2000-01-01"), Arg::Date("2020-01-01")),
        (Arg::Date("2000-01-01"), Arg::from("2000-01-01")),
        (Arg::Date("2000-01-01"), Arg::from("2020-01-01")),
        (Arg::Date("2000-01-01 UTC"), Arg::from("2000-01-01 UTC")),
        (Arg::Date("2000-01-01 UTC"), Arg::from("2020-01-01 UTC")),
        (Arg::Object(4), Arg::Object(5)),
        (Arg::Object(5), Arg::Object(5)),
        (Arg::from("a"), Arg::from("a")),
        (Arg::from("a"), Arg::from("z")),
        (Arg::from(10), Arg::from("15")),
        (Arg::from([1]), Arg::from([1])),
        (Arg::from(false), Arg::from(false)),
        (Arg::from("5"), Arg::Object(5)),
        (NULL, Arg::from(1)),
    ]
}

/// `provideInvalidComparisons()`.
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![
        (Arg::from(2), "2", Arg::from(1), "1", "int"),
        (
            Arg::Date("2010-01-01"),
            "Jan 1, 2010, 12:00\u{202F}AM",
            Arg::Date("2000-01-01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2010-01-01"),
            "Jan 1, 2010, 12:00\u{202F}AM",
            Arg::from("2000-01-01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2010-01-01 UTC"),
            "Jan 1, 2010, 12:00\u{202F}AM",
            Arg::from("2000-01-01 UTC"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Object(5),
            "5",
            Arg::Object(4),
            "4",
            "Symfony\\Component\\Validator\\Tests\\Constraints\\ComparisonTest_Class",
        ),
        (Arg::from("c"), "\"c\"", Arg::from("b"), "\"b\"", "string"),
        (
            Arg::from(99999),
            "99999",
            Arg::from("abc"),
            "\"abc\"",
            "string",
        ),
        (
            Arg::Date("2000-01-01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from(5),
            "5",
            "int",
        ),
        (
            Arg::from(0),
            "0",
            Arg::Date("2000-01-01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (Arg::from(false), "false", Arg::from(-10), "-10", "int"),
        (Arg::from(true), "true", Arg::from(10), "10", "int"),
        (Arg::from(true), "true", Arg::from("10"), "\"10\"", "string"),
        (Arg::std_class(), "object", Arg::from(5), "5", "int"),
        (Arg::from(5), "5", Arg::from([1]), "array", "array"),
        (Arg::from("5"), "\"5\"", Arg::from([1]), "array", "array"),
        (Arg::from(0), "0", Arg::from(true), "true", "bool"),
        (
            Arg::from("0"),
            "\"0\"",
            Arg::std_class(),
            "object",
            "stdClass",
        ),
        (
            Arg::from("5"),
            "\"5\"",
            Arg::from("abc"),
            "\"abc\"",
            "string",
        ),
        (Arg::from(""), "\"\"", Arg::from("5"), "\"5\"", "string"),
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

#[test]
fn testInvalidComparisonWithExtremeDateDoesNotThrow() -> Result<(), Error> {
    let constraint = LessThanOrEqual::new(ComparisonOptions {
        value: case::immutable("2025-01-01"),
        message: Some("Constraint Message".to_owned()),
        ..ComparisonOptions::default()
    })?;
    let extreme_date = match DateTimeImmutable::new("now", None)
        .and_then(|date| date.set_date(185_449, 12, 31))
        .and_then(|date| date.set_time(23, 0, 0, 0))
    {
        Ok(date) => Value::new_object(date),
        Err(error) => panic!("{error:?}"),
    };
    let mut test = spec().test_case();
    test.validate(&extreme_date, &constraint)?;

    let violations = test.context.get_violations();
    assert_eq!(violations.count(), 1);
    let violation = violations.get(0)?;
    assert_eq!(violation.get_message_template(), "Constraint Message");
    assert_eq!(violation.get_code(), Some(LessThanOrEqual::TOO_HIGH_ERROR));
    Ok(())
}

#[test]
fn testInvalidStringDateAtPropertyPath() -> Result<(), Error> {
    case::invalid_string_date_at_property_path(&spec())
}
