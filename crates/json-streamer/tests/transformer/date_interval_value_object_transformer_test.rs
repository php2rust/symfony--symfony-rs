//! Port of symfony/json-streamer Tests/Transformer/DateIntervalValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/DateIntervalValueObjectTransformerTest.php

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    DateIntervalValueObjectTransformer, ValueObjectTransformerInterface,
};
use rstest::rstest;

use crate::support::{assert_invalid_argument, options, std_class};

const FORMAT_KEY: &str = DateIntervalValueObjectTransformer::FORMAT_KEY;

/// `new \DateInterval($duration)`.
fn interval(duration: &str) -> DateInterval {
    DateInterval::new(duration.as_bytes()).unwrap().unwrap()
}

/// `createInterval($data)`.
fn create_interval(data: &str) -> DateInterval {
    let mut interval = interval(data.trim_start_matches(['+', '-']));
    if data.starts_with('-') {
        interval.invert = true;
    }
    interval
}

fn interval_of(value: &Value) -> &DateInterval {
    value
        .as_object()
        .unwrap()
        .downcast_ref::<DateInterval>()
        .unwrap()
}

/// `assertDateIntervalEquals()`.
fn assert_date_interval_equals(expected: &DateInterval, actual: &Value) {
    const FORMAT: &str = "%RP%yY%mM%dDT%hH%iM%sS";
    assert_eq!(expected.format(FORMAT), interval_of(actual).format(FORMAT));
}

fn transform(interval: DateInterval, options: &PhpArray) -> Value {
    DateIntervalValueObjectTransformer
        .transform(&Value::new_object(interval), options)
        .unwrap()
}

#[test]
fn testTransform() {
    assert_eq!(
        Value::from("P0Y0M0DT0H0M0S"),
        transform(interval("P0Y"), &PhpArray::new())
    );
    assert_eq!(
        Value::from("P2Y6M1DT12H30M5S"),
        transform(interval("P2Y6M1DT12H30M5S"), &PhpArray::new())
    );
    assert_eq!(
        Value::from("2 years"),
        transform(
            interval("P2Y"),
            &options(&[(FORMAT_KEY, Value::from("%y years"))])
        )
    );
}

#[test]
fn testTransformWithInvertedInterval() {
    let mut inverted = interval("P1Y");
    inverted.invert = true;
    assert_eq!(
        Value::from("-P1Y0M0DT0H0M0S"),
        transform(inverted, &PhpArray::new())
    );
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = DateIntervalValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must be an instance of \"\\DateInterval\".",
    );
}

#[test]
fn testReverseTransform() {
    assert_date_interval_equals(
        &interval("P2Y6M1DT12H30M5S"),
        &DateIntervalValueObjectTransformer
            .reverse_transform(&Value::from("P2Y6M1DT12H30M5S"), &PhpArray::new())
            .unwrap(),
    );
}

#[test]
fn testReverseTransformWithSign() {
    let mut expected = interval("P1Y");
    expected.invert = true;
    let actual = DateIntervalValueObjectTransformer
        .reverse_transform(&Value::from("-P1Y0M0DT0H0M0S"), &PhpArray::new())
        .unwrap();
    assert_eq!(&expected, interval_of(&actual));
    let actual = DateIntervalValueObjectTransformer
        .reverse_transform(
            &Value::from("+P1Y0M0DT0H0M0S"),
            &options(&[(FORMAT_KEY, Value::from("%RP%yY%mM%dDT%hH%iM%sS"))]),
        )
        .unwrap();
    assert_eq!(&interval("P1Y"), interval_of(&actual));
}

#[rstest]
#[case::padded("P%YY%MM%DDT%HH%IM%SS", "P00Y00M00DT00H00M00S", "PT0S")]
#[case::zero("P%yY%mM%dDT%hH%iM%sS", "P0Y0M0DT0H0M0S", "PT0S")]
#[case::full("P%yY%mM%dDT%hH%iM%sS", "P10Y2M3DT16H5M6S", "P10Y2M3DT16H5M6S")]
#[case::minutes("P%yY%mM%dDT%hH%iM", "P10Y2M3DT16H5M", "P10Y2M3DT16H5M")]
#[case::hours("P%yY%mM%dDT%hH", "P10Y2M3DT16H", "P10Y2M3DT16H")]
#[case::days("P%yY%mM%dD", "P10Y2M3D", "P10Y2M3DT0H")]
#[case::sign_minus("%RP%yY%mM%dD", "-P10Y2M3D", "-P10Y2M3DT0H")]
#[case::sign_plus("%RP%yY%mM%dD", "+P10Y2M3D", "+P10Y2M3DT0H")]
#[case::sign_plus_unsigned("%RP%yY%mM%dD", "+P10Y2M3D", "P10Y2M3DT0H")]
#[case::minus("%rP%yY%mM%dD", "-P10Y2M3D", "-P10Y2M3DT0H")]
#[case::no_minus("%rP%yY%mM%dD", "P10Y2M3D", "P10Y2M3DT0H")]
fn testTransformWithFormat(#[case] format: &str, #[case] output: &str, #[case] input: &str) {
    assert_eq!(
        Value::from(output),
        transform(
            create_interval(input),
            &options(&[(FORMAT_KEY, Value::from(format))])
        )
    );
}

#[rstest]
#[case::padded("P%YY%MM%DDT%HH%IM%SS", "P00Y00M00DT00H00M00S", "PT0S")]
#[case::zero("P%yY%mM%dDT%hH%iM%sS", "P0Y0M0DT0H0M0S", "PT0S")]
#[case::full("P%yY%mM%dDT%hH%iM%sS", "P10Y2M3DT16H5M6S", "P10Y2M3DT16H5M6S")]
#[case::minutes("P%yY%mM%dDT%hH%iM", "P10Y2M3DT16H5M", "P10Y2M3DT16H5M")]
#[case::hours("P%yY%mM%dDT%hH", "P10Y2M3DT16H", "P10Y2M3DT16H")]
#[case::days("P%yY%mM%dD", "P10Y2M3D", "P10Y2M3DT0H")]
#[case::sign_minus("%RP%yY%mM%dD", "-P10Y2M3D", "-P10Y2M3DT0H")]
#[case::sign_plus("%RP%yY%mM%dD", "+P10Y2M3D", "+P10Y2M3DT0H")]
#[case::sign_plus_unsigned("%RP%yY%mM%dD", "+P10Y2M3D", "P10Y2M3DT0H")]
#[case::minus("%rP%yY%mM%dD", "-P10Y2M3D", "-P10Y2M3DT0H")]
#[case::no_minus("%rP%yY%mM%dD", "P10Y2M3D", "P10Y2M3DT0H")]
fn testReverseTransformWithFormat(#[case] format: &str, #[case] input: &str, #[case] output: &str) {
    assert_date_interval_equals(
        &create_interval(output),
        &DateIntervalValueObjectTransformer
            .reverse_transform(
                &Value::from(input),
                &options(&[(FORMAT_KEY, Value::from(format))]),
            )
            .unwrap(),
    );
}

#[test]
fn testReverseTransformWithOmittedPartsBeingZero() {
    let transformer = DateIntervalValueObjectTransformer;
    assert_date_interval_equals(
        &create_interval("P3Y2M4DT0H0M0S"),
        &transformer
            .reverse_transform(&Value::from("P3Y2M4D"), &PhpArray::new())
            .unwrap(),
    );
    assert_date_interval_equals(
        &create_interval("P0Y0M0DT12H34M0S"),
        &transformer
            .reverse_transform(&Value::from("PT12H34M"), &PhpArray::new())
            .unwrap(),
    );
}

#[test]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = DateIntervalValueObjectTransformer
        .reverse_transform(&Value::from(42), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The JSON value is not a valid ISO 8601 interval string.",
    );
}

#[test]
fn testReverseTransformThrowWhenInvalidIntervalString() {
    let error = DateIntervalValueObjectTransformer
        .reverse_transform(&Value::from("not-an-interval"), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The JSON value is not a valid ISO 8601 interval string.",
    );
}

#[test]
fn testReverseTransformThrowWhenFormatMismatch() {
    let error = DateIntervalValueObjectTransformer
        .reverse_transform(
            &Value::from("P1Y0M0DT0H0M0S"),
            &options(&[(FORMAT_KEY, Value::from("%dD"))]),
        )
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The JSON value \"P1Y0M0DT0H0M0S\" contains intervals not accepted by format \"%dD\".",
    );
}
