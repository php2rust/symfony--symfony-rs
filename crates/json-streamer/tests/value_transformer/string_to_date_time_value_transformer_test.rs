//! Port of symfony/json-streamer Tests/ValueTransformer/StringToDateTimeValueTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/ValueTransformer/StringToDateTimeValueTransformerTest.php

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::PropertyValueTransformerInterface;
use php2rs_rustfony_json_streamer::value_transformer::StringToDateTimeValueTransformer;

use crate::support::{
    INVALID_ARGUMENT, assert_date_equals, assert_invalid_argument, date, options,
};

const FORMAT_KEY: &str = StringToDateTimeValueTransformer::FORMAT_KEY;

#[test]
fn testTransform() {
    let transformer = StringToDateTimeValueTransformer::new();
    assert_date_equals(
        &date("2023-07-26", None),
        &transformer
            .transform(&Value::from("2023-07-26"), &PhpArray::new())
            .unwrap(),
    );
    assert_date_equals(
        &date("2023-07-26", None).set_time(0, 0, 0, 0).unwrap(),
        &transformer
            .transform(
                &Value::from("26/07/2023 00:00:00"),
                &options(&[(FORMAT_KEY, Value::from("d/m/Y H:i:s"))]),
            )
            .unwrap(),
    );
}

#[test]
fn testTransformThrowWhenInvalidJsonValue() {
    let error = StringToDateTimeValueTransformer::new()
        .transform(&Value::Bool(true), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The JSON value is either not an string, or an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
    );
}

#[test]
fn testTransformThrowWhenInvalidDateTimeString() {
    let transformer = StringToDateTimeValueTransformer::new();
    let error = transformer
        .transform(&Value::from("0"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert_eq!(
        "Parsing datetime string \"0\" resulted in 1 errors: \nat position 0: Unexpected character",
        error.message()
    );
    let error = transformer
        .transform(
            &Value::from("0"),
            &options(&[(FORMAT_KEY, Value::from("Y-m-d"))]),
        )
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert_eq!(
        "Parsing datetime string \"0\" using format \"Y-m-d\" resulted in 1 errors: \nat position 1: Not enough data available to satisfy format",
        error.message()
    );
}

#[test]
fn testTransformUnusualDates() {
    let transformer = StringToDateTimeValueTransformer::new();
    let format = options(&[(FORMAT_KEY, Value::from("Y-m-d H:i:s"))]);
    for (expected, text, options) in [
        ("2021-03-01", "2021-02-28T24:00:00", &PhpArray::new()),
        ("2021-03-01", "2021-02-28 24:00:00", &format),
        ("2020-02-29", "2020-060", &PhpArray::new()),
    ] {
        let read = transformer.transform(&Value::from(text), options);
        assert_date_equals(&date(expected, None), &read.unwrap());
    }
    let read = transformer.transform(&Value::from("last day of march"), &PhpArray::new());
    let read = date_of(&read.unwrap()).unwrap();
    assert_eq!("03-31", read.format("m-d"));
}

#[test]
fn testTransformThrowWhenDateDoesNotExist() {
    let transformer = StringToDateTimeValueTransformer::new();
    let text = Value::from("2021-02-29");
    let error = transformer.transform(&text, &PhpArray::new()).unwrap_err();
    assert_invalid_argument(
        &error,
        "Parsing datetime string \"2021-02-29\" failed: the date does not exist.",
    );
    let format = options(&[(FORMAT_KEY, Value::from("Y-m-d"))]);
    let error = transformer.transform(&text, &format).unwrap_err();
    assert_invalid_argument(
        &error,
        "Parsing datetime string \"2021-02-29\" using format \"Y-m-d\" failed: the date does not exist.",
    );
}

#[test]
fn testTransformThrowWhenDateTimeStringContainsNullByte() {
    let error = StringToDateTimeValueTransformer::new()
        .transform(
            &Value::from("2023-07-26\0"),
            &options(&[(FORMAT_KEY, Value::from("Y-m-d"))]),
        )
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "Parsing datetime string \"2023-07-26\0\" using format \"Y-m-d\" failed: null bytes are not allowed.",
    );
}
