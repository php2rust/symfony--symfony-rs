//! DateTimeNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/DateTimeNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::{DateTimeNormalizerContextBuilder, Timezone};
use php2rs_rustfony_serializer::normalizer::date_time_normalizer::{
    CAST_KEY, FORCE_TIMEZONE_KEY, FORMAT_KEY, TIMEZONE_KEY,
};
use rstest::rstest;

use crate::declared::assert_equals;
use crate::normalizer::support::expect_error;

fn gmt() -> DateTimeZone {
    DateTimeZone::new("GMT").unwrap()
}

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(true)]
#[case::with_null_values(false)]
fn testWithers(#[case] with_values: bool) {
    let values = if with_values {
        php_array![
            FORMAT_KEY => "format",
            TIMEZONE_KEY => Value::new_object(gmt()),
            CAST_KEY => "int",
            FORCE_TIMEZONE_KEY => true,
        ]
    } else {
        php_array![
            FORMAT_KEY => Value::Null,
            TIMEZONE_KEY => Value::Null,
            CAST_KEY => Value::Null,
            FORCE_TIMEZONE_KEY => Value::Null,
        ]
    };
    let context = DateTimeNormalizerContextBuilder::new()
        .with_format(with_values.then_some("format"))
        .with_timezone(
            with_values.then(|| Timezone::Zone(gmt())),
            with_values.then_some(true),
        )
        .unwrap()
        .with_cast(with_values.then_some("int"))
        .to_array();
    // assertEquals(): the keys in any order, objects by their properties
    assert_equals(Value::Array(values), &Value::Array(context));
}

#[test]
fn testCastTimezoneStringToTimezone() {
    let context = DateTimeNormalizerContextBuilder::new()
        .with_timezone(Some(Timezone::Name("GMT")), None)
        .unwrap()
        .to_array();
    assert_equals(
        Value::Array(php_array![
            TIMEZONE_KEY => Value::new_object(gmt()),
            FORCE_TIMEZONE_KEY => Value::Null,
        ]),
        &Value::Array(context),
    );
}

#[test]
fn testCannotSetInvalidTimezone() {
    expect_error(
        DateTimeNormalizerContextBuilder::new()
            .with_timezone(Some(Timezone::Name("not a timezone")), None),
        "InvalidArgumentException",
        None,
    );
}
