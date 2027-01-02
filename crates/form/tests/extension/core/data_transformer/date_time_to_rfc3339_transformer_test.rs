//! Port of Extension/Core/DataTransformer/DateTimeToRfc3339TransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeToRfc3339TransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeToRfc3339Transformer;

use super::date_time_test_case::{
    self as base, TRANSFORMATION_FAILED, assert_date_time_equals, date_time, immutable,
};
use crate::common::assert_exception;

type Row = (
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static str,
);

/// `allProvider()`.
const ALL: [Row; 6] = [
    (
        "UTC",
        "UTC",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T04:05:06Z",
    ),
    ("UTC", "UTC", None, ""),
    (
        "America/New_York",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T17:05:06+08:00",
    ),
    ("America/New_York", "Asia/Hong_Kong", None, ""),
    (
        "UTC",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T12:05:06+08:00",
    ),
    (
        "America/New_York",
        "UTC",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T09:05:06Z",
    ),
];

/// The rows `reverseTransformProvider()` adds to `allProvider()`.
const REVERSE_ONLY: [Row; 4] = [
    // format without seconds, as appears in some browsers
    (
        "UTC",
        "UTC",
        Some("2010-02-03 04:05:00 UTC"),
        "2010-02-03T04:05Z",
    ),
    (
        "America/New_York",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:00 America/New_York"),
        "2010-02-03T17:05+08:00",
    ),
    (
        "Europe/Amsterdam",
        "Europe/Amsterdam",
        Some("2013-08-21 10:30:00 Europe/Amsterdam"),
        "2013-08-21T08:30:00Z",
    ),
    (
        "UTC",
        "UTC",
        Some("2018-10-03T10:00:00.000Z"),
        "2018-10-03T10:00:00.000Z",
    ),
];

/// `invalidDateStringProvider()`.
const INVALID_DATE_STRINGS: [&str; 7] = [
    "2010-2010-01",
    "2010-10-2010",
    "2010-05-01T24:00:00Z",
    "x",
    "Saturday, 01-May-2010 04:05:00 Z",
    "Sat, 01 May 10 04:05:00 +0000",
    "Sat, 01 May 2010 04:05:00 +0000",
];

/// `new DateTimeToRfc3339Transformer($inputTimezone, $outputTimezone)`.
fn create(
    input: Option<&str>,
    output: Option<&str>,
) -> Result<DateTimeToRfc3339Transformer, Error> {
    DateTimeToRfc3339Transformer::new(input, output)
}

fn test_transform(make: fn(&str) -> Value) -> Result<(), Error> {
    for (from_tz, to_tz, from, to) in ALL {
        let transformer = create(Some(from_tz), Some(to_tz))?;
        let input = from.map_or(Value::Null, make);

        let actual = transformer.transform(&input)?;
        assert!(Value::from(to).identical(&actual), "{from:?}: {actual:?}");
    }
    Ok(())
}

#[test]
fn testTransform() -> Result<(), Error> {
    test_transform(date_time)
}

#[test]
fn testTransformDateTimeImmutable() -> Result<(), Error> {
    test_transform(immutable)
}

#[test]
fn testTransformRequiresValidDateTime() -> Result<(), Error> {
    let transformer = create(None, None)?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.transform(&Value::from("2010-01-01")),
    );
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (to_tz, from_tz, to, from) in ALL.into_iter().chain(REVERSE_ONLY) {
        let transformer = create(Some(to_tz), Some(from_tz))?;
        let actual = transformer.reverse_transform(&Value::from(from))?;
        match to {
            Some(to) => assert_date_time_equals(&date_time(to), &actual),
            None => assert!(actual.is_null(), "{from}: {actual:?}"),
        }
    }
    Ok(())
}

#[test]
fn testReverseTransformRequiresString() -> Result<(), Error> {
    let transformer = create(None, None)?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(12345)),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNonExistingDate() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from("2010-04-31T04:05Z")),
    );
    Ok(())
}

#[test]
fn testReverseTransformExpectsValidDateString() -> Result<(), Error> {
    for date in INVALID_DATE_STRINGS {
        let transformer = create(Some("UTC"), Some("UTC"))?;

        assert_exception(
            TRANSFORMATION_FAILED,
            transformer.reverse_transform(&Value::from(date)),
        );
    }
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
