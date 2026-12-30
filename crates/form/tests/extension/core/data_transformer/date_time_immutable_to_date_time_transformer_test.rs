//! Port of Extension/Core/DataTransformer/DateTimeImmutableToDateTimeTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeImmutableToDateTimeTransformerTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::value::{Value, datetime};
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeImmutableToDateTimeTransformer;

use super::date_time_test_case::{TRANSFORMATION_FAILED, assert_date_equals, assert_failure, date};

/// `provider()`: the `\DateTime` and the `\DateTimeImmutable`. The date
/// `2019-10-07 +11:00` is written `2019-10-07T00:00:00+11:00`, the same
/// date, which php-date's parser reads.
fn provider() -> Result<[(Value, Value); 2], Error> {
    let error =
        |e: php2rs_compatibility_tools::date::DateError| Error::transformation_failed(e.message());
    let set_time = |d: DateTimeImmutable| d.set_time(14, 27, 11, 10042).map_err(error);
    Ok([
        (
            DateTime::object(date("2010-02-03 04:05:06 UTC")),
            Value::new_object(date("2010-02-03 04:05:06 UTC")),
        ),
        (
            DateTime::object(set_time(date("2019-10-07T00:00:00+11:00"))?),
            Value::new_object(set_time(date("2019-10-07T00:00:00+11:00"))?),
        ),
    ])
}

/// `assertEquals($expected, $actual)` and the same of their
/// `getTimezone()`; the class of `$actual` is `class`.
fn assert_same_date(expected: &Value, actual: &Value, class: &str) {
    assert_date_equals(expected, actual);
    let zone = |value: &Value| date_of(value).map(|d| d.get_timezone());
    assert_eq!(zone(expected), zone(actual));
    let Value::Object(object) = actual else {
        panic!("not an object: {actual:?}");
    };
    assert_eq!(class, object.class());
}

#[test]
fn testTransform() -> Result<(), Error> {
    for (expected_output, input) in provider()? {
        let transformer = DateTimeImmutableToDateTimeTransformer;

        let actual_output = transformer.transform(&input)?;

        assert_same_date(&expected_output, &actual_output, "DateTime");
    }
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = DateTimeImmutableToDateTimeTransformer;

    assert!(transformer.transform(&Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testTransformFail() {
    let transformer = DateTimeImmutableToDateTimeTransformer;

    assert_failure(
        TRANSFORMATION_FAILED,
        "Expected a \\DateTimeImmutable.",
        transformer.transform(&DateTime::object(DateTimeImmutable::now())),
    );
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (input, expected_output) in provider()? {
        let transformer = DateTimeImmutableToDateTimeTransformer;

        let actual_output = transformer.reverse_transform(&input)?;

        assert_same_date(&expected_output, &actual_output, "DateTimeImmutable");
    }
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let transformer = DateTimeImmutableToDateTimeTransformer;

    assert!(transformer.reverse_transform(&Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testReverseTransformFail() {
    let transformer = DateTimeImmutableToDateTimeTransformer;

    assert_failure(
        TRANSFORMATION_FAILED,
        "Expected a \\DateTime.",
        transformer.reverse_transform(&Value::new_object(DateTimeImmutable::now())),
    );
}

/// The dates that Doctrine DBAL reads from a database are objects of the same
/// PHP classes, with other Rust types.
#[test]
fn transforms_a_date_of_a_database() -> Result<(), Error> {
    let input = datetime::DateTimeImmutable::from(&date("2010-02-03 04:05:06 UTC"));

    let output = DateTimeImmutableToDateTimeTransformer.transform(&Value::new_object(input))?;

    let expected = DateTime::object(date("2010-02-03 04:05:06 UTC"));
    assert_same_date(&expected, &output, "DateTime");
    Ok(())
}

#[test]
fn transforms_a_mutable_date_of_a_database_back() -> Result<(), Error> {
    let input = datetime::DateTimeImmutable::from(&date("2010-02-03 04:05:06 UTC"));
    let input = Value::new_object(datetime::DateTime::new(input));

    let output = DateTimeImmutableToDateTimeTransformer.reverse_transform(&input)?;

    let expected = Value::new_object(date("2010-02-03 04:05:06 UTC"));
    assert_same_date(&expected, &output, "DateTimeImmutable");
    Ok(())
}

#[test]
fn refuses_a_mutable_date_of_a_database() {
    let input = datetime::DateTimeImmutable::from(&date("2010-02-03 04:05:06 UTC"));
    let input = Value::new_object(datetime::DateTime::new(input));

    assert_failure(
        TRANSFORMATION_FAILED,
        "Expected a \\DateTimeImmutable.",
        DateTimeImmutableToDateTimeTransformer.transform(&input),
    );
}
