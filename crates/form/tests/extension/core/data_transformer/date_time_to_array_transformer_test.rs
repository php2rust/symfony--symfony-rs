//! Port of Extension/Core/DataTransformer/DateTimeToArrayTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeToArrayTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeToArrayTransformer;
use rstest::rstest;

use super::date_time_test_case::{
    self as base, TRANSFORMATION_FAILED, assert_date_equals, date, date_time, date_time_in,
    immutable,
};
use crate::common::{assert_exception, assert_same};

/// `new DateTimeToArrayTransformer($inputTimezone, $outputTimezone)`.
fn create(input: Option<&str>, output: Option<&str>) -> Result<DateTimeToArrayTransformer, Error> {
    DateTimeToArrayTransformer::new(input, output, None, false, None)
}

/// `new DateTimeToArrayTransformer()`.
fn default() -> Result<DateTimeToArrayTransformer, Error> {
    create(None, None)
}

/// `$transformer->transform($input)` as an array.
fn transform(
    transformer: &DateTimeToArrayTransformer,
    input: &Value,
) -> Result<php2rs_compatibility_tools::value::PhpArray, Error> {
    match transformer.transform(input)? {
        Value::Array(array) => Ok(array),
        other => panic!("not an array: {other:?}"),
    }
}

/// `(string) (int) $dateTime->format($format)` of each field.
fn unpadded(
    date_time: &php2rs_compatibility_tools::date::DateTimeImmutable,
) -> php2rs_compatibility_tools::value::PhpArray {
    let field = |format: &str| {
        date_time
            .format(format)
            .parse::<i64>()
            .unwrap_or(0)
            .to_string()
    };
    arr![
        "year" => field("Y"),
        "month" => field("m"),
        "day" => field("d"),
        "hour" => field("H"),
        "minute" => field("i"),
        "second" => field("s"),
    ]
}

fn fields(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;
    let input = date_time("2010-02-03 04:05:06 UTC");

    let output = arr![
        "year" => "2010", "month" => "2", "day" => "3",
        "hour" => "4", "minute" => "5", "second" => "6",
    ];

    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = default()?;

    let output = arr![
        "year" => "", "month" => "", "day" => "",
        "hour" => "", "minute" => "", "second" => "",
    ];

    assert_same(&output, &transform(&transformer, &Value::Null)?);
    Ok(())
}

#[test]
fn testTransformEmptyWithFields() -> Result<(), Error> {
    let transformer = DateTimeToArrayTransformer::new(
        None,
        None,
        Some(fields(&["year", "minute", "second"])),
        false,
        None,
    )?;

    let output = arr!["year" => "", "minute" => "", "second" => ""];

    assert_same(&output, &transform(&transformer, &Value::Null)?);
    Ok(())
}

#[test]
fn testTransformWithFields() -> Result<(), Error> {
    let transformer = DateTimeToArrayTransformer::new(
        Some("UTC"),
        Some("UTC"),
        Some(fields(&["year", "month", "minute", "second"])),
        false,
        None,
    )?;
    let input = date_time("2010-02-03 04:05:06 UTC");

    let output = arr!["year" => "2010", "month" => "2", "minute" => "5", "second" => "6"];

    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformWithPadding() -> Result<(), Error> {
    let transformer = DateTimeToArrayTransformer::new(Some("UTC"), Some("UTC"), None, true, None)?;
    let input = date_time("2010-02-03 04:05:06 UTC");

    let output = arr![
        "year" => "2010", "month" => "02", "day" => "03",
        "hour" => "04", "minute" => "05", "second" => "06",
    ];

    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformDifferentTimezones() -> Result<(), Error> {
    let transformer = create(Some("America/New_York"), Some("Asia/Hong_Kong"))?;
    let input = date_time("2010-02-03 04:05:06 America/New_York");

    let date_time =
        date("2010-02-03 04:05:06 America/New_York").set_timezone(&base::zone("Asia/Hong_Kong"));

    assert_same(&unpadded(&date_time), &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformDateTimeImmutable() -> Result<(), Error> {
    let transformer = create(Some("America/New_York"), Some("Asia/Hong_Kong"))?;
    let input = immutable("2010-02-03 04:05:06 America/New_York");

    let date_time =
        date("2010-02-03 04:05:06 America/New_York").set_timezone(&base::zone("Asia/Hong_Kong"));

    assert_same(&unpadded(&date_time), &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformRequiresDateTime() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from("12345")),
    );
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;
    let input = arr![
        "year" => "2010", "month" => "2", "day" => "3",
        "hour" => "4", "minute" => "5", "second" => "6",
    ];

    let output = date_time("2010-02-03 04:05:06 UTC");

    assert_date_equals(
        &output,
        &transformer.reverse_transform(&Value::from(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformWithSomeZero() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;
    let input = arr![
        "year" => "2010", "month" => "2", "day" => "3",
        "hour" => "4", "minute" => "0", "second" => "0",
    ];

    let output = date_time("2010-02-03 04:00:00 UTC");

    assert_date_equals(
        &output,
        &transformer.reverse_transform(&Value::from(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformCompletelyEmpty() -> Result<(), Error> {
    let transformer = default()?;
    let input = arr![
        "year" => "", "month" => "", "day" => "",
        "hour" => "", "minute" => "", "second" => "",
    ];

    assert!(
        transformer
            .reverse_transform(&Value::from(input))?
            .is_null()
    );
    Ok(())
}

#[test]
fn testReverseTransformCompletelyEmptySubsetOfFields() -> Result<(), Error> {
    let transformer = DateTimeToArrayTransformer::new(
        None,
        None,
        Some(fields(&["year", "month", "day"])),
        false,
        None,
    )?;
    let input = arr!["year" => "", "month" => "", "day" => ""];

    assert!(
        transformer
            .reverse_transform(&Value::from(input))?
            .is_null()
    );
    Ok(())
}

#[test]
fn testReverseTransformNull() -> Result<(), Error> {
    let transformer = default()?;

    assert!(transformer.reverse_transform(&Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testReverseTransformDifferentTimezones() -> Result<(), Error> {
    let transformer = create(Some("America/New_York"), Some("Asia/Hong_Kong"))?;
    let input = arr![
        "year" => "2010", "month" => "2", "day" => "3",
        "hour" => "4", "minute" => "5", "second" => "6",
    ];

    let output = date_time_in("2010-02-03 04:05:06 Asia/Hong_Kong", "America/New_York");

    assert_date_equals(
        &output,
        &transformer.reverse_transform(&Value::from(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformToDifferentTimezone() -> Result<(), Error> {
    let transformer = create(Some("Asia/Hong_Kong"), Some("UTC"))?;
    let input = arr![
        "year" => "2010", "month" => "2", "day" => "3",
        "hour" => "4", "minute" => "5", "second" => "6",
    ];

    let output = date_time_in("2010-02-03 04:05:06 UTC", "Asia/Hong_Kong");

    assert_date_equals(
        &output,
        &transformer.reverse_transform(&Value::from(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformRequiresArray() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from("12345")),
    );
    Ok(())
}

#[test]
fn testReverseTransformPartiallyEmptyYear() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(
            arr!["month" => "2", "day" => "3", "hour" => "4", "minute" => "5", "second" => "6"],
        )),
    );
    Ok(())
}

#[test]
fn testReverseTransformPartiallyEmptyMonth() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(
            arr!["year" => "2010", "day" => "3", "hour" => "4", "minute" => "5", "second" => "6"],
        )),
    );
    Ok(())
}

#[test]
fn testReverseTransformPartiallyEmptyDay() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(
            arr!["year" => "2010", "month" => "2", "hour" => "4", "minute" => "5", "second" => "6"],
        )),
    );
    Ok(())
}

#[test]
fn testReverseTransformPartiallyEmptyHour() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(
            arr!["year" => "2010", "month" => "2", "day" => "3", "minute" => "5", "second" => "6"],
        )),
    );
    Ok(())
}

#[test]
fn testReverseTransformPartiallyEmptyMinute() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(
            arr!["year" => "2010", "month" => "2", "day" => "3", "hour" => "4", "second" => "6"],
        )),
    );
    Ok(())
}

#[test]
fn testReverseTransformPartiallyEmptySecond() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(
            arr!["year" => "2010", "month" => "2", "day" => "3", "hour" => "4", "minute" => "5"],
        )),
    );
    Ok(())
}

/// `provideZeroDateFields()`: each date field with each zero.
#[rstest]
fn testReverseTransformWithZeroDateField(
    #[values("year", "month", "day")] field: &str,
    #[values(Value::from(0), Value::from("0"), Value::from("00"))] value: Value,
) -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;
    let mut input = arr![
        "year" => "2024", "month" => "2", "day" => "29",
        "hour" => "0", "minute" => "0", "second" => "0",
    ];
    input.insert(field, value);

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(input)),
    );
    Ok(())
}

#[rstest]
fn testReverseTransformWithZeroPartialDateField(
    #[values("year", "month", "day")] field: &str,
    #[values(Value::from(0), Value::from("0"), Value::from("00"))] value: Value,
) -> Result<(), Error> {
    let transformer = DateTimeToArrayTransformer::new(
        Some("UTC"),
        Some("UTC"),
        Some(fields(&[field])),
        false,
        None,
    )?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr![field => value])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithMissingDateFields() -> Result<(), Error> {
    let transformer = DateTimeToArrayTransformer::new(
        Some("UTC"),
        Some("UTC"),
        Some(fields(&["hour", "minute", "second"])),
        false,
        Some(date("2004-06-15 10:20:30 UTC")),
    )?;
    let input = arr!["hour" => "0", "minute" => "0", "second" => "0"];

    assert_date_equals(
        &date_time("2004-06-15 00:00:00 UTC"),
        &transformer.reverse_transform(&Value::from(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNegativeYear() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "-1", "month" => "2", "day" => "3", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNegativeMonth() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "-1", "day" => "3", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNegativeDay() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "-1", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNegativeHour() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "3", "hour" => "-1", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNegativeMinute() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "3", "hour" => "4", "minute" => "-1", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNegativeSecond() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "3", "hour" => "4", "minute" => "5", "second" => "-1"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithInvalidMonth() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "13", "day" => "3", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithInvalidDay() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "31", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithStringDay() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "bazinga", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithStringMonth() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "bazinga", "day" => "31", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithStringYear() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "bazinga", "month" => "2", "day" => "31", "hour" => "4", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithEmptyStringHour() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "31", "hour" => "", "minute" => "5", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithEmptyStringMinute() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "31", "hour" => "4", "minute" => "", "second" => "6"])),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithEmptyStringSecond() -> Result<(), Error> {
    let transformer = default()?;
    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(arr!["year" => "2010", "month" => "2", "day" => "31", "hour" => "4", "minute" => "5", "second" => ""])),
    );
    Ok(())
}

// The tests inherited from `BaseDateTimeTransformerTestCase`.

#[test]
fn testConstructFailsIfInputTimezoneIsInvalid() {
    base::test_construct_fails_if_input_timezone_is_invalid(create);
}

#[test]
fn testConstructFailsIfOutputTimezoneIsInvalid() {
    base::test_construct_fails_if_output_timezone_is_invalid(create);
}
