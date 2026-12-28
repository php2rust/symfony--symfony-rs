//! Port of GreaterThanValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::object::{GenericObject, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint_validator::pretty_date;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::comparisons::{GreaterThan, GreaterThanValidator};
use php2rs_rustfony_validator::exception::Error;
use symfony_clock::{MockClock, SharedClock};

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, NULL, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(GreaterThanValidator::default()),
        create_constraint: |options| {
            GreaterThan::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: GreaterThan::TOO_LOW_ERROR,
        all_valid_comparisons: || case::valid_with_immutable(&provide_valid_comparisons()),
        valid_comparisons_to_property_path: &[6],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideValidComparisons()`.
fn provide_valid_comparisons() -> Vec<(Arg, Arg)> {
    vec![
        (Arg::from(2), Arg::from(1)),
        (Arg::Date("2005/01/01"), Arg::Date("2001/01/01")),
        (Arg::Date("2005/01/01"), Arg::from("2001/01/01")),
        (Arg::Date("2005/01/01 UTC"), Arg::from("2001/01/01 UTC")),
        (Arg::Object(5), Arg::Object(4)),
        (Arg::from("333"), Arg::from("22")),
        (Arg::from("15"), Arg::from(10)),
        (Arg::from([1, 2]), Arg::from([1])),
        (Arg::from(true), Arg::from(false)),
        (Arg::Object(5), Arg::from("4")),
        (NULL, Arg::from(1)),
    ]
}

/// `provideInvalidComparisons()`.
#[expect(clippy::too_many_lines, reason = "one data provider, as upstream's")]
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![
        (Arg::from(1), "1", Arg::from(2), "2", "int"),
        (Arg::from(2), "2", Arg::from(2), "2", "int"),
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
            Arg::Date("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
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
            Arg::Date("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from("2000/01/01"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2000/01/01 UTC"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from("2005/01/01 UTC"),
            "Jan 1, 2005, 12:00\u{202F}AM",
            "DateTime",
        ),
        (
            Arg::Date("2000/01/01 UTC"),
            "Jan 1, 2000, 12:00\u{202F}AM",
            Arg::from("2000/01/01 UTC"),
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
        (
            Arg::Object(5),
            "5",
            Arg::Object(5),
            "5",
            "Symfony\\Component\\Validator\\Tests\\Constraints\\ComparisonTest_Class",
        ),
        (
            Arg::from("22"),
            "\"22\"",
            Arg::from("333"),
            "\"333\"",
            "string",
        ),
        (
            Arg::from("22"),
            "\"22\"",
            Arg::from("22"),
            "\"22\"",
            "string",
        ),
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
        (Arg::from([1]), "array", Arg::from(0), "0", "int"),
        (Arg::from([1]), "array", Arg::from("0"), "\"0\"", "string"),
        (Arg::from(true), "true", Arg::from(0), "0", "int"),
        (Arg::from(true), "true", Arg::from("0"), "\"0\"", "string"),
        (Arg::std_class(), "object", Arg::from(0), "0", "int"),
        (
            Arg::std_class(),
            "object",
            Arg::from("0"),
            "\"0\"",
            "string",
        ),
        (
            Arg::from("abc"),
            "\"abc\"",
            Arg::from("5"),
            "\"5\"",
            "string",
        ),
        (
            Arg::from("A10"),
            "\"A10\"",
            Arg::from("100"),
            "\"100\"",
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

fn mock_clock() -> SharedClock {
    match MockClock::new("2025-01-15 00:00:00 UTC", None) {
        Ok(clock) => Arc::new(clock),
        Err(error) => panic!("{error:?}"),
    }
}

/// `formatDateTime($value)`.
fn format_date_time(value: &Value) -> String {
    match date_of(value) {
        Some(date) => pretty_date(&date),
        None => panic!("not a date"),
    }
}

#[test]
fn testValidRelativeDateWithMockClock() -> Result<(), Error> {
    let mut test = spec().test_case();
    test.validator = Arc::new(GreaterThanValidator::with_clock(mock_clock()));

    // Value is 20 days after the frozen "now", compared to "-10 days" (Jan 5)
    let value = case::immutable("2025-01-20 00:00:00 UTC");
    let constraint = GreaterThan::new(ComparisonOptions {
        value: Value::from("-10 days"),
        ..ComparisonOptions::default()
    })?;

    test.validate(&value, &constraint)?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidRelativeDateWithMockClock() -> Result<(), Error> {
    let clock = mock_clock();
    let mut test = spec().test_case();
    test.validator = Arc::new(GreaterThanValidator::with_clock(clock.clone()));

    // Value (Jan 1) is before the frozen "now" (Jan 15) minus 10 days (Jan 5)
    let value = case::immutable("2025-01-01 00:00:00 UTC");
    let constraint = GreaterThan::new(ComparisonOptions {
        value: Value::from("-10 days"),
        message: Some("myMessage".to_owned()),
        ..ComparisonOptions::default()
    })?;

    test.validate(&value, &constraint)?;

    let compared_value = match clock.now().modify("-10 days") {
        Ok(date) => Value::new_object(date),
        Err(error) => panic!("{error:?}"),
    };

    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format_date_time(&value).as_str())
        .set_parameter(
            "{{ compared_value }}",
            format_date_time(&compared_value).as_str(),
        )
        .set_parameter("{{ compared_value_type }}", "DateTimeImmutable")
        .set_code(GreaterThan::TOO_LOW_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testAbsoluteDateWithMockClock() -> Result<(), Error> {
    let mut test = spec().test_case();
    test.validator = Arc::new(GreaterThanValidator::with_clock(mock_clock()));

    // Absolute dates should still work with a mock clock
    let value = case::immutable("2025-06-01 00:00:00 UTC");
    let constraint = GreaterThan::new(ComparisonOptions {
        value: Value::from("2025-01-01"),
        ..ComparisonOptions::default()
    })?;

    test.validate(&value, &constraint)?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testBackwardCompatWithoutClock() -> Result<(), Error> {
    // Without setClock(), the validator should still work (falls back to system clock)
    let value = case::immutable("2000-01-01 UTC");
    let constraint = GreaterThan::new(ComparisonOptions {
        value: Value::from("1999-01-01"),
        ..ComparisonOptions::default()
    })?;

    let mut test = spec().test_case();
    test.validate(&value, &constraint)?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidStringDateAtPropertyPath() -> Result<(), Error> {
    case::invalid_string_date_at_property_path(&spec())
}

#[test]
fn testNonNumericStringAndNumericStringAtPropertyPath() -> Result<(), Error> {
    case::invalid_comparison_at_property_path(
        &spec(),
        &Value::from("abc"),
        "\"abc\"",
        Value::from("5.00"),
        "\"5.00\"",
        "string",
    )
}

/// `$number` compared with `''`.
fn assert_not_comparable_with_empty_string(number: &Value, string: &str) -> Result<(), Error> {
    let mut test = spec().test_case();
    let constraint = spec().constraint(case::with_message(case::value(Value::from(""))));

    test.validate(number, &*constraint)?;

    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", string)
        .set_parameter("{{ compared_value }}", "\"\"")
        .set_parameter("{{ compared_value_type }}", "string")
        .set_code(GreaterThan::TOO_LOW_ERROR)
        .assert_raised();
    Ok(())
}

/// The object is a stand-in of the class `BcMath\Number`.
#[test]
fn testBcMathNumberAndNonNumericString() -> Result<(), Error> {
    assert_not_comparable_with_empty_string(&StringableObject::object("BcMath\\Number", "15"), "15")
}

/// The object is a stand-in of the class `GMP`.
#[test]
fn testGmpAndNonNumericString() -> Result<(), Error> {
    let gmp = Value::new_object(GenericObject::new("GMP", PhpArray::new()));
    assert_not_comparable_with_empty_string(&gmp, "object")
}
