//! Port of Extension/Core/DataTransformer/BaseDateTimeTransformerTestCase.php
//! and Traits/DateTimeEqualsTrait.php, with the dates the date transformer
//! tests make.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/BaseDateTimeTransformerTestCase.php Tests/Extension/Core/DataTransformer/Traits/DateTimeEqualsTrait.php

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;

/// `new \DateTimeZone($name)`.
pub fn zone(name: &str) -> DateTimeZone {
    match DateTimeZone::new(name) {
        Ok(zone) => zone,
        Err(e) => panic!("no zone {name}: {e:?}"),
    }
}

/// `new \DateTimeImmutable($text)` as a Rust date.
pub fn date(text: &str) -> DateTimeImmutable {
    match DateTimeImmutable::new(text, None) {
        Ok(date) => date,
        Err(e) => panic!("no date {text}: {e:?}"),
    }
}

/// `new \DateTime($text)`.
pub fn date_time(text: &str) -> Value {
    DateTime::object(date(text))
}

/// `new \DateTime($text)` with `setTimezone(new \DateTimeZone($zone))`.
pub fn date_time_in(text: &str, zone_name: &str) -> Value {
    DateTime::object(date(text).set_timezone(&zone(zone_name)))
}

/// `new \DateTimeImmutable($text)`.
pub fn immutable(text: &str) -> Value {
    Value::new_object(date(text))
}

/// The date a value holds.
fn date_value(value: &Value) -> DateTimeImmutable {
    match date_of(value) {
        Some(date) => date,
        None => panic!("{value:?} is not a date"),
    }
}

/// `assertEquals($expected, $actual)` of two dates: PHPUnit's
/// `DateTimeComparator` compares the instants.
pub fn assert_date_equals(expected: &Value, actual: &Value) {
    let (expected, actual) = (date_value(expected), date_value(actual));
    assert!(
        expected == actual,
        "expected {}, got {}",
        expected.format("c"),
        actual.format("c")
    );
}

/// `assertDateTimeEquals($expected, $actual)`: the dates in the `c`
/// format (the instant and the offset).
pub fn assert_date_time_equals(expected: &Value, actual: &Value) {
    assert_eq!(
        date_value(expected).format("c"),
        date_value(actual).format("c")
    );
}

/// `$this->expectException($class)` and
/// `$this->expectExceptionMessage($message)`: the message contains
/// `message`.
pub fn assert_failure<T: std::fmt::Debug>(class: &str, message: &str, result: Result<T, Error>) {
    match result {
        Err(error) => {
            assert!(error.is_a(class), "{} is not a {class}", error.class_name());
            assert!(
                error.message.contains(message),
                "{:?} does not contain {message:?}",
                error.message
            );
        }
        Ok(value) => panic!("expected {class}, got {value:?}"),
    }
}

/// `TransformationFailedException::class`.
pub const TRANSFORMATION_FAILED: &str =
    "Symfony\\Component\\Form\\Exception\\TransformationFailedException";

/// `testConstructFailsIfInputTimezoneIsInvalid()`.
pub fn test_construct_fails_if_input_timezone_is_invalid<T: std::fmt::Debug>(
    create: impl Fn(Option<&str>, Option<&str>) -> Result<T, Error>,
) {
    assert_failure(
        "Symfony\\Component\\Form\\Exception\\InvalidArgumentException",
        "this_timezone_does_not_exist",
        create(Some("this_timezone_does_not_exist"), None),
    );
}

/// `testConstructFailsIfOutputTimezoneIsInvalid()`.
pub fn test_construct_fails_if_output_timezone_is_invalid<T: std::fmt::Debug>(
    create: impl Fn(Option<&str>, Option<&str>) -> Result<T, Error>,
) {
    assert_failure(
        "Symfony\\Component\\Form\\Exception\\InvalidArgumentException",
        "that_timezone_does_not_exist",
        create(None, Some("that_timezone_does_not_exist")),
    );
}

/// `new \DateTime($text, new \DateTimeZone($zone))`.
pub fn date_time_with_zone(text: &str, zone_name: &str) -> Value {
    match DateTimeImmutable::new(text, Some(&zone(zone_name))) {
        Ok(date) => DateTime::object(date),
        Err(e) => panic!("no date {text}: {e:?}"),
    }
}
