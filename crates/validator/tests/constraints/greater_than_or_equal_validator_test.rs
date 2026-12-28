//! Port of GreaterThanOrEqualValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanOrEqualValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::comparisons::{
    GreaterThanOrEqual, GreaterThanOrEqualValidator,
};
use php2rs_rustfony_validator::exception::Error;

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

/// `new \BcMath\Number($text)`.
fn number(text: &str) -> Value {
    BcNumber::parse(text.as_bytes()).map_or(Value::Null, Value::new_object)
}

fn assert_valid_number(value: &str, limit: Value) -> Result<(), Error> {
    let mut test = spec().test_case();
    let constraint = spec().constraint(case::value(limit));
    test.validate(&number(value), &*constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// The violation shows the limit as `compared`, not as a quoted string.
fn assert_number_too_low(value: &str, limit: Value, compared: &str) -> Result<(), Error> {
    let mut test = spec().test_case();
    let constraint = spec().constraint(case::with_message(case::value(limit)));
    test.validate(&number(value), &*constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", value)
        .set_parameter("{{ compared_value }}", compared)
        .set_parameter("{{ compared_value_type }}", "BcMath\\Number")
        .set_code(GreaterThanOrEqual::TOO_LOW_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testValidBcMathNumberWithStringValue() -> Result<(), Error> {
    assert_valid_number("10.5", Value::from("10"))
}

#[test]
fn testValidBcMathNumberWithIntValue() -> Result<(), Error> {
    assert_valid_number("10.5", Value::Int(10))
}

#[test]
fn testInvalidBcMathNumberFormatsLimitWithoutQuotes() -> Result<(), Error> {
    assert_number_too_low("9.5", Value::from("10"), "10")
}

#[test]
fn testBcMathNumberComparesWithFullPrecision() -> Result<(), Error> {
    assert_number_too_low("9.9999999999", Value::Int(10), "10")
}

/// PHP truncates the float to an integer when comparing it with a
/// `BcMath\Number`, which would make 10.2 greater than 10.5.
#[test]
fn testBcMathNumberWithFloatValue() -> Result<(), Error> {
    assert_number_too_low("10.2", Value::Float(10.5), "10.5")
}

#[test]
fn testBcMathNumberWithSmallFloatValue() -> Result<(), Error> {
    assert_number_too_low("0.00000005", Value::Float(0.000_000_1), "0.0000001")
}

#[test]
fn testBcMathNumberWithExponentNotationStringValue() -> Result<(), Error> {
    assert_number_too_low("0.00000005", Value::from("1.0E-7"), "0.0000001")
}
