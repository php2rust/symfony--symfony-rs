//! Port of Extension/Core/DataTransformer/DateTimeToTimestampTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeToTimestampTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeToTimestampTransformer;

use super::date_time_test_case::{
    self as base, TRANSFORMATION_FAILED, assert_date_equals, date, date_time, date_time_in,
};
use crate::common::{assert_equals, assert_exception};

/// `new DateTimeToTimestampTransformer($inputTimezone, $outputTimezone)`.
fn create(
    input: Option<&str>,
    output: Option<&str>,
) -> Result<DateTimeToTimestampTransformer, Error> {
    DateTimeToTimestampTransformer::new(input, output)
}

/// `$date->getTimestamp()`.
fn timestamp(text: &str) -> Value {
    Value::Int(date(text).get_timestamp())
}

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;
    let input = date_time("2010-02-03 04:05:06 UTC");
    let output = timestamp("2010-02-03 04:05:06 UTC");

    assert_equals(&output, &transformer.transform(&input)?);
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = create(None, None)?;

    assert!(transformer.transform(&Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testTransformWithDifferentTimezones() -> Result<(), Error> {
    let transformer = create(Some("Asia/Hong_Kong"), Some("America/New_York"))?;
    let output = timestamp("2010-02-03 04:05:06 America/New_York");
    let input = date_time_in("2010-02-03 04:05:06 America/New_York", "Asia/Hong_Kong");

    assert_equals(&output, &transformer.transform(&input)?);
    Ok(())
}

#[test]
fn testTransformFromDifferentTimezone() -> Result<(), Error> {
    let transformer = create(Some("Asia/Hong_Kong"), Some("UTC"))?;
    let input = date_time("2010-02-03 04:05:06 Asia/Hong_Kong");
    let output = Value::Int(
        date("2010-02-03 04:05:06 Asia/Hong_Kong")
            .set_timezone(&base::zone("UTC"))
            .get_timestamp(),
    );

    assert_equals(&output, &transformer.transform(&input)?);
    Ok(())
}

#[test]
fn testTransformDateTimeImmutable() -> Result<(), Error> {
    let transformer = create(Some("Asia/Hong_Kong"), Some("America/New_York"))?;
    let input = date("2010-02-03 04:05:06 America/New_York");
    let output = Value::Int(input.get_timestamp());
    let input = Value::new_object(input.set_timezone(&base::zone("Asia/Hong_Kong")));

    assert_equals(&output, &transformer.transform(&input)?);
    Ok(())
}

#[test]
fn testTransformExpectsDateTime() -> Result<(), Error> {
    let transformer = create(None, None)?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.transform(&Value::from("1234")),
    );
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let reverse_transformer = create(Some("UTC"), Some("UTC"))?;
    let output = date_time("2010-02-03 04:05:06 UTC");
    let input = timestamp("2010-02-03 04:05:06 UTC");

    assert_date_equals(&output, &reverse_transformer.reverse_transform(&input)?);
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let reverse_transformer = create(None, None)?;

    assert!(
        reverse_transformer
            .reverse_transform(&Value::Null)?
            .is_null()
    );
    Ok(())
}

#[test]
fn testReverseTransformWithDifferentTimezones() -> Result<(), Error> {
    let reverse_transformer = create(Some("Asia/Hong_Kong"), Some("America/New_York"))?;
    let input = timestamp("2010-02-03 04:05:06 America/New_York");
    let output = date_time_in("2010-02-03 04:05:06 America/New_York", "Asia/Hong_Kong");

    assert_date_equals(&output, &reverse_transformer.reverse_transform(&input)?);
    Ok(())
}

#[test]
fn testReverseTransformExpectsValidTimestamp() -> Result<(), Error> {
    let reverse_transformer = create(None, None)?;

    assert_exception(
        TRANSFORMATION_FAILED,
        reverse_transformer.reverse_transform(&Value::from("2010-2010-2010")),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithOutOfRangeTimestamp() -> Result<(), Error> {
    let transformer = create(None, None)?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from("999999999999999999999999")),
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
