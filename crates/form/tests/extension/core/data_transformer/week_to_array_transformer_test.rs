//! Port of Extension/Core/DataTransformer/WeekToArrayTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/WeekToArrayTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::WeekToArrayTransformer;

use super::date_time_test_case::{TRANSFORMATION_FAILED, assert_failure};
use crate::common::assert_same;

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;

    let Value::Array(actual) = transformer.transform(&Value::from("2019-W01"))? else {
        panic!("not an array");
    };
    assert_same(&arr!["year" => 2019, "week" => 1], &actual);
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;

    let Value::Array(actual) = transformer.transform(&Value::Null)? else {
        panic!("not an array");
    };
    assert_same(&arr!["year" => Value::Null, "week" => Value::Null], &actual);
    Ok(())
}

#[test]
fn testTransformationFailures() {
    // `transformationFailuresProvider()`
    let rows = [
        (
            Value::from("lorem"),
            "Given data does not follow the date format \"Y-\\WW\".",
        ),
        (
            Value::from(PhpArray::new()),
            "Value is expected to be a string but was \"array\".",
        ),
    ];
    for (input, message) in rows {
        let transformer = WeekToArrayTransformer;

        assert_failure(
            TRANSFORMATION_FAILED,
            message,
            transformer.transform(&input),
        );
    }
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;

    let input = arr!["year" => 2019, "week" => 1];

    assert!(
        Value::from("2019-W01").identical(&transformer.reverse_transform(&Value::from(input))?)
    );
    Ok(())
}

#[rstest::rstest]
#[case("0999-W01")]
#[case("0071-W53")]
fn testRoundTripWithLeadingZerosInYear(#[case] week: &str) -> Result<(), Error> {
    assert_round_trip(week)
}

#[test]
fn testRoundTripWithMoreThanFourDigitsInYear() -> Result<(), Error> {
    assert_round_trip("10000-W05")
}

/// `assertSame($week, $transformer->reverseTransform($transformer->transform($week)))`.
fn assert_round_trip(week: &str) -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;
    let array = transformer.transform(&Value::from(week))?;
    assert_eq!(Value::from(week), transformer.reverse_transform(&array)?);
    Ok(())
}

#[test]
fn testReverseTransformCompletelyEmpty() -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;

    let input = arr!["year" => Value::Null, "week" => Value::Null];

    assert!(
        transformer
            .reverse_transform(&Value::from(input))?
            .is_null()
    );
    Ok(())
}

#[test]
fn testReverseTransformNull() -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;

    assert!(transformer.reverse_transform(&Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let transformer = WeekToArrayTransformer;

    assert!(
        transformer
            .reverse_transform(&Value::from(PhpArray::new()))?
            .is_null()
    );
    Ok(())
}

#[test]
fn testReverseTransformFailures() {
    // `reverseTransformationFailuresProvider()`
    let rows = [
        (Value::from(arr!["week" => 1]), "Key \"year\" is missing."),
        (
            Value::from(arr!["year" => 2019]),
            "Key \"week\" is missing.",
        ),
        (
            Value::from(0),
            "Value is expected to be an array, but was \"int\"",
        ),
        (
            Value::from("12345"),
            "Value is expected to be an array, but was \"string\"",
        ),
        (
            Value::from(arr!["year" => 2019, "week" => 66]),
            "Week \"66\" does not exist for year \"2019\".",
        ),
        (
            Value::from(arr!["year" => 70, "week" => 53]),
            "Week \"53\" does not exist for year \"70\".",
        ),
        (
            Value::from(arr!["year" => 2019, "week" => 0]),
            "Week \"0\" does not exist for year \"2019\".",
        ),
        (
            Value::from(arr!["year" => 2019, "week" => -1]),
            "Week \"-1\" does not exist for year \"2019\".",
        ),
        (
            Value::from(arr!["year" => 0, "week" => 1]),
            "Year \"0\" is not a valid year.",
        ),
        (
            Value::from(arr!["year" => -5, "week" => 1]),
            "Year \"-5\" is not a valid year.",
        ),
        (
            Value::from(arr!["year" => Value::Null, "week" => 1]),
            "Year is expected to be an integer, but was \"null\".",
        ),
        (
            Value::from(arr!["year" => 2019, "week" => Value::Null]),
            "Week is expected to be an integer, but was \"null\".",
        ),
        (
            Value::from(arr!["year" => "2019", "week" => 1]),
            "Year is expected to be an integer, but was \"string\".",
        ),
        (
            Value::from(arr!["year" => 2019, "week" => "1"]),
            "Week is expected to be an integer, but was \"string\".",
        ),
        (
            Value::from(arr!["year" => 2019, "bar" => "baz", "week" => 1, "foo" => "foobar"]),
            "Expected only keys \"year\" and \"week\" to be present, but also got [\"bar\", \"foo\"].",
        ),
    ];
    for (input, message) in rows {
        let transformer = WeekToArrayTransformer;

        assert_failure(
            TRANSFORMATION_FAILED,
            message,
            transformer.reverse_transform(&input),
        );
    }
}

#[test]
fn testTransformEmptyString() -> Result<(), Error> {
    let Value::Array(actual) = WeekToArrayTransformer.transform(&Value::from(""))? else {
        panic!("not an array");
    };
    assert_same(&arr!["year" => Value::Null, "week" => Value::Null], &actual);
    Ok(())
}
