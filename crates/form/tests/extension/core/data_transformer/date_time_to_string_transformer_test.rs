//! Port of Extension/Core/DataTransformer/DateTimeToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeToStringTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeToStringTransformer;

use super::date_time_test_case::{
    self as base, TRANSFORMATION_FAILED, assert_date_equals, assert_failure, date, date_time,
    date_time_in,
};
use crate::common::assert_exception;

/// `dataProvider()`: the format, the text and the date.
const DATA: [(&str, &str, &str); 24] = [
    (
        "Y-m-d H:i:s",
        "2010-02-03 16:05:06",
        "2010-02-03 16:05:06 UTC",
    ),
    (
        "Y-m-d H:i:00",
        "2010-02-03 16:05:00",
        "2010-02-03 16:05:00 UTC",
    ),
    ("Y-m-d H:i", "2010-02-03 16:05", "2010-02-03 16:05:00 UTC"),
    ("Y-m-d H", "2010-02-03 16", "2010-02-03 16:00:00 UTC"),
    ("Y-m-d", "2010-02-03", "2010-02-03 00:00:00 UTC"),
    ("Y-m", "2010-12", "2010-12-01 00:00:00 UTC"),
    ("Y", "2010", "2010-01-01 00:00:00 UTC"),
    ("d-m-Y", "03-02-2010", "2010-02-03 00:00:00 UTC"),
    ("H:i:s", "16:05:06", "1970-01-01 16:05:06 UTC"),
    ("H:i:00", "16:05:00", "1970-01-01 16:05:00 UTC"),
    ("H:i", "16:05", "1970-01-01 16:05:00 UTC"),
    ("H", "16", "1970-01-01 16:00:00 UTC"),
    ("Y-z", "2010-33", "2010-02-03 00:00:00 UTC"),
    // different day representations
    ("Y-m-j", "2010-02-3", "2010-02-03 00:00:00 UTC"),
    // different month representations
    ("Y-n-d", "2010-2-03", "2010-02-03 00:00:00 UTC"),
    ("Y-M-d", "2010-Feb-03", "2010-02-03 00:00:00 UTC"),
    ("Y-F-d", "2010-February-03", "2010-02-03 00:00:00 UTC"),
    // different year representations
    ("y-m-d", "10-02-03", "2010-02-03 00:00:00 UTC"),
    // different time representations
    ("G:i:s", "16:05:06", "1970-01-01 16:05:06 UTC"),
    ("g:i:s a", "4:05:06 pm", "1970-01-01 16:05:06 UTC"),
    ("h:i:s a", "04:05:06 pm", "1970-01-01 16:05:06 UTC"),
    // seconds since Unix
    ("U", "1265213106", "2010-02-03 16:05:06 UTC"),
    ("U", "0", "1970-01-01 00:00:00 UTC"),
    ("Y-z", "2010-33", "2010-02-03 00:00:00 UTC"),
];

/// `new DateTimeToStringTransformer($inputTimezone, $outputTimezone)`.
fn create(input: Option<&str>, output: Option<&str>) -> Result<DateTimeToStringTransformer, Error> {
    DateTimeToStringTransformer::new(input, output, None, None)
}

/// `new DateTimeToStringTransformer()`.
fn default() -> Result<DateTimeToStringTransformer, Error> {
    create(None, None)
}

#[test]
fn testTransform() -> Result<(), Error> {
    for (format, output, input) in DATA {
        let transformer =
            DateTimeToStringTransformer::new(Some("UTC"), Some("UTC"), Some(format), None)?;

        let input = date_time(input);

        let actual = transformer.transform(&input)?;
        assert!(
            Value::from(output).identical(&actual),
            "{format}: {actual:?}"
        );
    }
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = default()?;

    assert!(Value::from("").identical(&transformer.transform(&Value::Null)?));
    Ok(())
}

#[test]
fn testTransformWithDifferentTimezones() -> Result<(), Error> {
    let transformer = DateTimeToStringTransformer::new(
        Some("Asia/Hong_Kong"),
        Some("America/New_York"),
        Some("Y-m-d H:i:s"),
        None,
    )?;

    let output = date("2010-02-03 12:05:06 America/New_York").format("Y-m-d H:i:s");
    let input = date_time_in("2010-02-03 12:05:06 America/New_York", "Asia/Hong_Kong");

    assert!(Value::from(output).identical(&transformer.transform(&input)?));
    Ok(())
}

#[test]
fn testTransformDateTimeImmutable() -> Result<(), Error> {
    let transformer = DateTimeToStringTransformer::new(
        Some("Asia/Hong_Kong"),
        Some("America/New_York"),
        Some("Y-m-d H:i:s"),
        None,
    )?;

    let input = date("2010-02-03 12:05:06 America/New_York");
    let output = input.format("Y-m-d H:i:s");
    let input = Value::new_object(input.set_timezone(&base::zone("Asia/Hong_Kong")));

    assert!(Value::from(output).identical(&transformer.transform(&input)?));
    Ok(())
}

#[test]
fn testTransformExpectsDateTime() -> Result<(), Error> {
    let transformer = default()?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.transform(&Value::from("1234")),
    );
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (format, input, output) in DATA {
        let reverse_transformer =
            DateTimeToStringTransformer::new(Some("UTC"), Some("UTC"), Some(format), None)?;

        let output = date_time(output);

        assert_date_equals(
            &output,
            &reverse_transformer.reverse_transform(&Value::from(input))?,
        );
    }
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let reverse_transformer = default()?;

    assert!(
        reverse_transformer
            .reverse_transform(&Value::from(""))?
            .is_null()
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNullBytes() -> Result<(), Error> {
    let transformer = default()?;

    let value = Value::String(b"2024-03-15 21:11:00\0".to_vec().into());

    assert_failure(
        TRANSFORMATION_FAILED,
        "Null bytes not allowed",
        transformer.reverse_transform(&value),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithDifferentTimezones() -> Result<(), Error> {
    let reverse_transformer = DateTimeToStringTransformer::new(
        Some("America/New_York"),
        Some("Asia/Hong_Kong"),
        Some("Y-m-d H:i:s"),
        None,
    )?;

    let input = date("2010-02-03 16:05:06 Asia/Hong_Kong").format("Y-m-d H:i:s");
    let output = date_time_in("2010-02-03 16:05:06 Asia/Hong_Kong", "America/New_York");

    assert_date_equals(
        &output,
        &reverse_transformer.reverse_transform(&Value::from(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() -> Result<(), Error> {
    let reverse_transformer = default()?;

    assert_exception(
        TRANSFORMATION_FAILED,
        reverse_transformer.reverse_transform(&Value::from(1234)),
    );
    Ok(())
}

#[test]
fn testReverseTransformExpectsValidDateString() -> Result<(), Error> {
    let reverse_transformer = default()?;

    assert_exception(
        TRANSFORMATION_FAILED,
        reverse_transformer.reverse_transform(&Value::from("2010-2010-2010")),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNonExistingDate() -> Result<(), Error> {
    let reverse_transformer = default()?;

    assert_exception(
        TRANSFORMATION_FAILED,
        reverse_transformer.reverse_transform(&Value::from("2010-04-31")),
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
