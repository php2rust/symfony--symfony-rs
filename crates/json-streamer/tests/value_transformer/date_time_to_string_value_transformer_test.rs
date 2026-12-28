//! Port of symfony/json-streamer Tests/ValueTransformer/DateTimeToStringValueTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/ValueTransformer/DateTimeToStringValueTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::PropertyValueTransformerInterface;
use php2rs_rustfony_json_streamer::value_transformer::DateTimeToStringValueTransformer;

use crate::support::{assert_invalid_argument, date, options};

#[test]
fn testTransform() {
    let transformer = DateTimeToStringValueTransformer::new();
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
                &options(&[(
                    DateTimeToStringValueTransformer::FORMAT_KEY,
                    Value::from("d/m/Y H:i:s")
                )])
            )
            .unwrap()
    );
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = DateTimeToStringValueTransformer::new()
        .transform(&Value::Bool(true), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must implement the \"\\DateTimeInterface\".",
    );
}
