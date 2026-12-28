//! Port of IdenticalToValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IdenticalToValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::comparisons::{IdenticalTo, IdenticalToValidator};
use php2rs_rustfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(IdenticalToValidator::default()),
        create_constraint: |options| {
            IdenticalTo::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: IdenticalTo::NOT_IDENTICAL_ERROR,
        all_valid_comparisons: provide_all_valid_comparisons,
        valid_comparisons_to_property_path: &[5],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideInvalidComparisons()`.
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![
        (Arg::from(1), "1", Arg::from(2), "2", "int"),
        (Arg::from(2), "2", Arg::from("2"), "\"2\"", "string"),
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
            Arg::Date("2001-01-01"),
            "Jan 1, 2001, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2001-01-01"),
            "Jan 1, 2001, 12:00\u{202F}AM",
            Arg::Date("1999-01-01"),
            "Jan 1, 1999, 12:00\u{202F}AM",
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

/// `provideAllValidComparisons()`: `provideValidComparisons()` without
/// `addPhp5Dot5Comparisons()`, which does not keep identical objects.
fn provide_all_valid_comparisons() -> Vec<(Value, Value)> {
    let date = case::mutable("2000-01-01");
    let object = Value::Object(case::comparison_object(Value::Int(2)));
    let immutable_date = case::immutable("2000-01-01");
    vec![
        (Value::Int(3), Value::Int(3)),
        (Value::from("a"), Value::from("a")),
        (date.clone(), date),
        (object.clone(), object),
        (Value::Null, Value::Int(1)),
        (immutable_date.clone(), immutable_date),
    ]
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
