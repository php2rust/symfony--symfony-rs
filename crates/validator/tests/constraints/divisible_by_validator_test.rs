//! Port of DivisibleByValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DivisibleByValidatorTest.php
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{ArrayIterator, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::divisible_by::{DivisibleBy, DivisibleByValidator};
use php2rs_rustfony_validator::exception::{Class, Error};

use crate::constraints::abstract_comparison_validator_test_case::{
    self as case, Arg, InvalidRow, Spec,
};

fn spec() -> Spec {
    Spec {
        create_validator: || Arc::new(DivisibleByValidator::default()),
        create_constraint: |options| {
            DivisibleBy::new(options).map(|c| Arc::new(c) as ConstraintRef)
        },
        error_code: DivisibleBy::NOT_DIVISIBLE_BY,
        all_valid_comparisons: || case::valid_with_immutable(&provide_valid_comparisons()),
        valid_comparisons_to_property_path: &[25],
        all_invalid_comparisons: || case::invalid_with_immutable(&provide_invalid_comparisons()),
    }
}

/// `provideValidComparisons()`.
#[expect(
    clippy::approx_constant,
    reason = "upstream's 3.1415 is a value, not PI"
)]
fn provide_valid_comparisons() -> Vec<(Arg, Arg)> {
    vec![
        (Arg::from(-7), Arg::from(1)),
        (Arg::from(0), Arg::from(3.1415)),
        (Arg::from(42), Arg::from(42)),
        (Arg::from(42), Arg::from(21)),
        (Arg::from(10.12), Arg::from(0.01)),
        (Arg::from(10.12), Arg::from(0.001)),
        (Arg::from(1.133), Arg::from(0.001)),
        (Arg::from(1.1331), Arg::from(0.0001)),
        (Arg::from(1.13331), Arg::from(1e-05)),
        (Arg::from(1.13331), Arg::from(1e-06)),
        (Arg::from(1), Arg::from(0.1)),
        (Arg::from(1), Arg::from(0.01)),
        (Arg::from(1), Arg::from(0.001)),
        (Arg::from(1), Arg::from(0.0001)),
        (Arg::from(1), Arg::from(1e-05)),
        (Arg::from(1), Arg::from(1e-06)),
        (Arg::from(3.25), Arg::from(0.25)),
        (Arg::from("100"), Arg::from("10")),
        (Arg::from(4.1), Arg::from(0.1)),
        (Arg::from(-4.1), Arg::from(0.1)),
    ]
}

/// `provideInvalidComparisons()`.
fn provide_invalid_comparisons() -> Vec<InvalidRow> {
    vec![
        (Arg::from(1), "1", Arg::from(2), "2", "int"),
        (Arg::from(10), "10", Arg::from(3), "3", "int"),
        (Arg::from(10), "10", Arg::from(0), "0", "int"),
        (
            Arg::from(42),
            "42",
            Arg::from(f64::INFINITY),
            "INF",
            "float",
        ),
        (Arg::from(4.15), "4.15", Arg::from(0.1), "0.1", "float"),
        (
            Arg::from(10.123),
            "10.123",
            Arg::from(0.01),
            "0.01",
            "float",
        ),
        (
            Arg::from("22"),
            "\"22\"",
            Arg::from("10"),
            "\"10\"",
            "string",
        ),
        (Arg::from(f64::NAN), "NAN", Arg::from(5), "5", "int"),
        (Arg::from(f64::NAN), "NAN", Arg::from(0.01), "0.01", "float"),
        (
            Arg::from(f64::INFINITY),
            "INF",
            Arg::from(0.5),
            "0.5",
            "float",
        ),
        (
            Arg::from(f64::NEG_INFINITY),
            "-INF",
            Arg::from(0.5),
            "0.5",
            "float",
        ),
        (
            Arg::from("1e999"),
            "\"1e999\"",
            Arg::from(0.5),
            "0.5",
            "float",
        ),
        (Arg::from(10), "10", Arg::from(f64::NAN), "NAN", "float"),
        (Arg::from(0), "0", Arg::from(f64::INFINITY), "INF", "float"),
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
fn testThrowsOnNonNumericValues() -> Result<(), Error> {
    let std_class = Value::new_object(StdClass::from_array(PhpArray::new()));
    let array_iterator = Value::new_object(ArrayIterator::new(PhpArray::new()));
    for (expected_given_type, value, compared_value) in [
        ("stdClass", Value::Int(2), std_class),
        ("ArrayIterator", array_iterator, Value::Int(12)),
    ] {
        let constraint = DivisibleBy::new(ComparisonOptions {
            value: compared_value,
            ..ComparisonOptions::default()
        })?;
        let mut test = spec().test_case();
        let Err(error) = test.validate(&value, &constraint) else {
            panic!("expected an UnexpectedValueException");
        };
        assert!(
            matches!(error.class, Class::UnexpectedValue(_)),
            "{error:?}"
        );
        assert!(error.message.contains(&format!(
            "Expected argument of type \"numeric\", \"{expected_given_type}\" given"
        )));
    }
    Ok(())
}

#[test]
fn testInvalidStringDateAtPropertyPath() {
    let mut test = spec().test_case();
    test.set_object(Some(case::comparison_object(Value::from("foo"))), None);
    let constraint = spec().constraint(case::path("value"));

    let Err(error) = test.validate(&case::immutable("2000-01-01 UTC"), &*constraint) else {
        panic!("expected an UnexpectedValueException");
    };

    assert!(
        matches!(error.class, Class::UnexpectedValue(_)),
        "{error:?}"
    );
    assert!(
        error
            .message
            .contains("Expected argument of type \"numeric\", \"DateTimeImmutable\" given")
    );
}
