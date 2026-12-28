//! Port of Extension/Core/DataTransformer/DateTimeToHtml5LocalDateTimeTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeToHtml5LocalDateTimeTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeToHtml5LocalDateTimeTransformer;
use rstest::rstest;

use super::date_time_test_case::{
    self as base, TRANSFORMATION_FAILED, assert_date_time_equals, date_time, immutable,
};
use crate::common::assert_exception;

/// `transformProvider()`.
const TRANSFORM: [(&str, &str, Option<&str>, &str, bool); 10] = [
    (
        "UTC",
        "UTC",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T04:05:06",
        true,
    ),
    ("UTC", "UTC", None, "", true),
    (
        "America/New_York",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T17:05:06",
        true,
    ),
    ("America/New_York", "Asia/Hong_Kong", None, "", true),
    (
        "UTC",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T12:05:06",
        true,
    ),
    (
        "America/New_York",
        "UTC",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T09:05:06",
        true,
    ),
    (
        "UTC",
        "UTC",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T04:05",
        false,
    ),
    (
        "America/New_York",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T17:05",
        false,
    ),
    (
        "UTC",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T12:05",
        false,
    ),
    (
        "America/New_York",
        "UTC",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T09:05",
        false,
    ),
];

/// `reverseTransformProvider()`.
const REVERSE_TRANSFORM: [(&str, &str, Option<&str>, &str); 17] = [
    (
        "UTC",
        "Europe/Warsaw",
        Some("2026-03-29 00:59:00 UTC"),
        "2026-03-29T01:59",
    ),
    (
        "UTC",
        "Europe/Warsaw",
        Some("2026-03-29 01:00:00 UTC"),
        "2026-03-29T03:00",
    ),
    (
        "UTC",
        "Europe/Warsaw",
        Some("2026-03-29 01:30:00 UTC"),
        "2026-03-29T02:30:00+01:00",
    ),
    // format without seconds, as appears in some browsers
    (
        "UTC",
        "UTC",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T04:05:06",
    ),
    ("UTC", "UTC", None, ""),
    (
        "America/New_York",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T17:05:06",
    ),
    ("America/New_York", "Asia/Hong_Kong", None, ""),
    (
        "UTC",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:06 UTC"),
        "2010-02-03T12:05:06",
    ),
    (
        "America/New_York",
        "UTC",
        Some("2010-02-03 04:05:06 America/New_York"),
        "2010-02-03T09:05:06",
    ),
    (
        "UTC",
        "UTC",
        Some("2010-02-03 04:05:00 UTC"),
        "2010-02-03T04:05",
    ),
    (
        "America/New_York",
        "Asia/Hong_Kong",
        Some("2010-02-03 04:05:00 America/New_York"),
        "2010-02-03T17:05",
    ),
    (
        "Europe/Amsterdam",
        "Europe/Amsterdam",
        Some("2013-08-21 10:30:00 Europe/Amsterdam"),
        "2013-08-21T10:30:00",
    ),
    (
        "UTC",
        "UTC",
        Some("2018-09-15T10:00:00Z"),
        "2018-09-15T10:00:00Z",
    ),
    (
        "Europe/Berlin",
        "Europe/Berlin",
        Some("2018-09-15T10:00:00+02:00"),
        "2018-09-15T10:00:00+02:00",
    ),
    (
        "Europe/Berlin",
        "Europe/Berlin",
        Some("2018-09-15T10:00:00+0200"),
        "2018-09-15T10:00:00+0200",
    ),
    (
        "UTC",
        "UTC",
        Some("2018-10-03T10:00:00.000Z"),
        "2018-10-03T10:00:00.000Z",
    ),
    (
        "UTC",
        "UTC",
        Some("2018-10-03T10:00:00.000Z"),
        "2018-10-03T10:00:00.000",
    ),
];

/// `new DateTimeToHtml5LocalDateTimeTransformer($inputTimezone, $outputTimezone)`.
fn create(
    input: Option<&str>,
    output: Option<&str>,
) -> Result<DateTimeToHtml5LocalDateTimeTransformer, Error> {
    DateTimeToHtml5LocalDateTimeTransformer::new(input, output, false)
}

fn test_transform(make: fn(&str) -> Value) -> Result<(), Error> {
    for (from_tz, to_tz, from, to, with_seconds) in TRANSFORM {
        let transformer =
            DateTimeToHtml5LocalDateTimeTransformer::new(Some(from_tz), Some(to_tz), with_seconds)?;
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
    for (to_tz, from_tz, to, from) in REVERSE_TRANSFORM {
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
fn testReverseTransformRejectsTimeInDaylightSavingGap() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("Europe/Warsaw"))?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from("2026-03-29T02:30")),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithNonExistingDate() -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from("2010-04-31T04:05")),
    );
    Ok(())
}

#[rstest]
#[case("2010-2010-2010")]
#[case("2026-11-18T24:00")]
#[case("2026-11-18T24:15")]
#[case("2026-11-18T10:00:60")]
#[case("2026-11-18T10:00:60Z")]
#[case("2026-05-14T09:00 +99999999 years")]
#[case("2026-05-14T09:00:00 next monday")]
#[case("2026-05-14T09:00:00Z +1 day")]
#[case("2026-05-14T09:00:00+02:00 midnight")]
fn testReverseTransformExpectsValidDateString(#[case] date: &str) -> Result<(), Error> {
    let transformer = create(Some("UTC"), Some("UTC"))?;

    assert_exception(
        TRANSFORMATION_FAILED,
        transformer.reverse_transform(&Value::from(date)),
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
