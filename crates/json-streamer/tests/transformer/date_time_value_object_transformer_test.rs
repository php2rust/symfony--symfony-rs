//! Port of symfony/json-streamer Tests/Transformer/DateTimeValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/DateTimeValueObjectTransformerTest.php

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    DateTimeValueObjectTransformer, ValueObjectTransformerInterface,
};

use crate::support::{
    INVALID_ARGUMENT, assert_date_equals, assert_invalid_argument, date, options, std_class, zone,
};

const FORMAT_KEY: &str = DateTimeValueObjectTransformer::FORMAT_KEY;
const TIMEZONE_KEY: &str = DateTimeValueObjectTransformer::TIMEZONE_KEY;

#[test]
fn testTransform() {
    let transformer = DateTimeValueObjectTransformer;
    assert_eq!(
        Value::from("2023-07-26T00:00:00+00:00"),
        transformer
            .transform(
                &Value::new_object(date("2023-07-26", Some("UTC"))),
                &PhpArray::new()
            )
            .unwrap()
    );
    let midnight = date("2023-07-26", Some("UTC"))
        .set_time(0, 0, 0, 0)
        .unwrap();
    assert_eq!(
        Value::from("26/07/2023 00:00:00"),
        transformer
            .transform(
                &Value::new_object(midnight),
                &options(&[(FORMAT_KEY, Value::from("d/m/Y H:i:s"))])
            )
            .unwrap()
    );
}

#[test]
fn testTransformWithTimezone() {
    let transformer = DateTimeValueObjectTransformer;
    let cases = [
        ("2016-12-01T09:00:00+09:00", "UTC", zone("Asia/Tokyo")),
        (
            "2016-12-01T00:00:00+09:00",
            "Asia/Tokyo",
            zone("Asia/Tokyo"),
        ),
        (
            "2016-12-01T09:00:00+09:00",
            "UTC",
            Value::from("Asia/Tokyo"),
        ),
    ];
    for (expected, date_zone, timezone) in cases {
        assert_eq!(
            Value::from(expected),
            transformer
                .transform(
                    &Value::new_object(date("2016/12/01", Some(date_zone))),
                    &options(&[(TIMEZONE_KEY, timezone)])
                )
                .unwrap()
        );
    }
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = DateTimeValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must implement the \"\\DateTimeInterface\".",
    );
}

#[test]
fn testReverseTransform() {
    let transformer = DateTimeValueObjectTransformer;
    assert_date_equals(
        &date("2023-07-26", None),
        &transformer
            .reverse_transform(&Value::from("2023-07-26"), &PhpArray::new())
            .unwrap(),
    );
    assert_date_equals(
        &date("2023-07-26", None).set_time(0, 0, 0, 0).unwrap(),
        &transformer
            .reverse_transform(
                &Value::from("26/07/2023 00:00:00"),
                &options(&[(FORMAT_KEY, Value::from("d/m/Y H:i:s"))]),
            )
            .unwrap(),
    );
}

#[test]
fn testReverseTransformWithTimezone() {
    let transformer = DateTimeValueObjectTransformer;
    let expected = date("2016/12/01 17:35:00", Some("Asia/Tokyo"));
    let cases = [
        options(&[
            (FORMAT_KEY, Value::from("Y/m/d H:i:s")),
            (TIMEZONE_KEY, zone("Asia/Tokyo")),
        ]),
        options(&[
            (FORMAT_KEY, Value::from("Y/m/d H:i:s")),
            (TIMEZONE_KEY, Value::from("Asia/Tokyo")),
        ]),
        options(&[(TIMEZONE_KEY, zone("Asia/Tokyo"))]),
    ];
    for case in cases {
        assert_date_equals(
            &expected,
            &transformer
                .reverse_transform(&Value::from("2016/12/01 17:35:00"), &case)
                .unwrap(),
        );
    }
}

#[test]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = DateTimeValueObjectTransformer
        .reverse_transform(&Value::from(""), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The JSON value is either not an string, or an empty string; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
    );
}

#[test]
fn testReverseTransformThrowWhenInvalidDateTimeString() {
    let transformer = DateTimeValueObjectTransformer;
    let error = transformer
        .reverse_transform(&Value::from("0"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert_eq!(
        "Parsing datetime string \"0\" resulted in 1 errors: \nat position 0: Unexpected character",
        error.message()
    );
    let error = transformer
        .reverse_transform(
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
fn testReverseTransformUnusualDates() {
    let transformer = DateTimeValueObjectTransformer;
    let format = options(&[(FORMAT_KEY, Value::from("Y-m-d H:i:s"))]);
    for (expected, text, options) in [
        ("2021-03-01", "2021-02-28T24:00:00", &PhpArray::new()),
        ("2021-03-01", "2021-02-28 24:00:00", &format),
        ("2020-02-29", "2020-060", &PhpArray::new()),
    ] {
        let read = transformer.reverse_transform(&Value::from(text), options);
        assert_date_equals(&date(expected, None), &read.unwrap());
    }
    let read = transformer.reverse_transform(&Value::from("last day of march"), &PhpArray::new());
    let read = date_of(&read.unwrap()).unwrap();
    assert_eq!("03-31", read.format("m-d"));
}

#[test]
fn testReverseTransformThrowWhenDateDoesNotExist() {
    let transformer = DateTimeValueObjectTransformer;
    let text = Value::from("2021-02-29");
    let error = transformer
        .reverse_transform(&text, &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "Parsing datetime string \"2021-02-29\" failed: the date does not exist.",
    );
    let format = options(&[(FORMAT_KEY, Value::from("Y-m-d"))]);
    let error = transformer.reverse_transform(&text, &format).unwrap_err();
    assert_invalid_argument(
        &error,
        "Parsing datetime string \"2021-02-29\" using format \"Y-m-d\" failed: the date does not exist.",
    );
}

#[test]
fn testReverseTransformThrowWhenDateTimeStringContainsNullByte() {
    let error = DateTimeValueObjectTransformer
        .reverse_transform(
            &Value::from("2023-07-26\0"),
            &options(&[(FORMAT_KEY, Value::from("Y-m-d"))]),
        )
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "Parsing datetime string \"2023-07-26\0\" using format \"Y-m-d\" failed: null bytes are not allowed.",
    );
}

/// `invalidTimezoneDataProvider()`.
fn invalid_timezones() -> [(Value, &'static str); 3] {
    [
        (Value::from("Not/AZone"), "Not/AZone"),
        (Value::from("Europe\0/Paris"), "Europe\0/Paris"),
        (crate::support::std_class(), "stdClass"),
    ]
}

#[test]
fn testTransformThrowWhenInvalidTimezone() {
    for (timezone, given) in invalid_timezones() {
        let error = DateTimeValueObjectTransformer
            .transform(
                &Value::new_object(date("2023-07-26", None)),
                &options(&[(TIMEZONE_KEY, timezone)]),
            )
            .unwrap_err();
        assert_invalid_argument(
            &error,
            &format!(
                "The \"date_time_timezone\" option must be a valid timezone, \"{given}\" given."
            ),
        );
    }
}

#[test]
fn testReverseTransformThrowWhenInvalidTimezone() {
    for (timezone, given) in invalid_timezones() {
        let error = DateTimeValueObjectTransformer
            .reverse_transform(
                &Value::from("2023-07-26"),
                &options(&[(TIMEZONE_KEY, timezone)]),
            )
            .unwrap_err();
        assert_invalid_argument(
            &error,
            &format!(
                "The \"date_time_timezone\" option must be a valid timezone, \"{given}\" given."
            ),
        );
    }
}
