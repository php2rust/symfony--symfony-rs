//! DateIntervalNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/DateIntervalNormalizerTest.php

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::normalizer::date_interval_normalizer::FORMAT_KEY;
use php2rs_rustfony_serializer::normalizer::{
    DateIntervalNormalizer, DenormalizerInterface, NormalizerInterface,
};

const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";

/// `dataProviderISO()`: format, string form, interval.
const DATA_PROVIDER_ISO: &[(&str, &str, &str)] = &[
    ("P%YY%MM%DDT%HH%IM%SS", "P00Y00M00DT00H00M00S", "PT0S"),
    ("P%yY%mM%dDT%hH%iM%sS", "P0Y0M0DT0H0M0S", "PT0S"),
    (
        "P%yY%mM%dDT%hH%iM%sS",
        "P10Y2M3DT16H5M6S",
        "P10Y2M3DT16H5M6S",
    ),
    ("P%yY%mM%dDT%hH%iM", "P10Y2M3DT16H5M", "P10Y2M3DT16H5M"),
    ("P%yY%mM%dDT%hH", "P10Y2M3DT16H", "P10Y2M3DT16H"),
    ("P%yY%mM%dD", "P10Y2M3D", "P10Y2M3DT0H"),
    ("%RP%yY%mM%dD", "-P10Y2M3D", "-P10Y2M3DT0H"),
    ("%RP%yY%mM%dD", "+P10Y2M3D", "+P10Y2M3DT0H"),
    ("%RP%yY%mM%dD", "+P10Y2M3D", "P10Y2M3DT0H"),
    ("%rP%yY%mM%dD", "-P10Y2M3D", "-P10Y2M3DT0H"),
    ("%rP%yY%mM%dD", "P10Y2M3D", "P10Y2M3DT0H"),
];

fn interval(duration: &str) -> DateInterval {
    DateInterval::new(duration.as_bytes()).unwrap().unwrap()
}

/// `getInterval($data)`.
fn get_interval(data: &str) -> Value {
    let value = match data.as_bytes().first() {
        Some(b'-') => {
            let mut interval = interval(&data[1..]);
            interval.invert = true;
            interval
        }
        Some(b'+') => interval(&data[1..]),
        _ => interval(data),
    };
    Value::new_object(value)
}

/// `assertDateIntervalEquals($expected, $actual)`.
fn assert_date_interval_equals(expected: &Value, actual: &Value) {
    let format = |v: &Value| {
        v.as_object()
            .unwrap()
            .downcast_ref::<DateInterval>()
            .unwrap()
            .format("%RP%yY%mM%dDT%hH%iM%sS")
    };
    assert_eq!(format(expected), format(actual));
}

fn denormalize(normalizer: &DateIntervalNormalizer, data: Value, context: &PhpArray) -> Value {
    normalizer
        .denormalize(data, "DateInterval", None, context)
        .unwrap()
}

#[test]
fn testSupportsNormalization() {
    let normalizer = DateIntervalNormalizer::default();
    let none = PhpArray::new();
    assert!(
        normalizer
            .supports_normalization(&get_interval("P00Y00M00DT00H00M00S"), None, &none)
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_normalization(&StdClass::object(PhpArray::new()), None, &none)
            .unwrap()
    );
}

#[test]
fn testNormalize() {
    assert_eq!(
        DateIntervalNormalizer::default()
            .normalize(&get_interval("PT0S"), None, &PhpArray::new())
            .unwrap(),
        Value::from("P0Y0M0DT0H0M0S")
    );
}

#[test]
fn testNormalizeUsingFormatPassedInContext() {
    let normalizer = DateIntervalNormalizer::default();
    for &(format, output, input) in DATA_PROVIDER_ISO {
        assert_eq!(
            normalizer
                .normalize(
                    &get_interval(input),
                    None,
                    &php_array![FORMAT_KEY => format]
                )
                .unwrap(),
            Value::from(output),
            "{format}"
        );
    }
}

#[test]
fn testNormalizeUsingFormatPassedInConstructor() {
    for &(format, output, input) in DATA_PROVIDER_ISO {
        let normalizer = DateIntervalNormalizer::new(&php_array![FORMAT_KEY => format]);
        assert_eq!(
            normalizer
                .normalize(&get_interval(input), None, &PhpArray::new())
                .unwrap(),
            Value::from(output),
            "{format}"
        );
    }
}

#[test]
fn testNormalizeInvalidObjectThrowsException() {
    let error = DateIntervalNormalizer::default()
        .normalize(&StdClass::object(PhpArray::new()), None, &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        error.get_message(),
        "The object must be an instance of \"\\DateInterval\"."
    );
}

#[test]
fn testSupportsDenormalization() {
    let normalizer = DateIntervalNormalizer::default();
    let none = PhpArray::new();
    assert!(
        normalizer
            .supports_denormalization(
                &Value::from("P00Y00M00DT00H00M00S"),
                "DateInterval",
                None,
                &none
            )
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_denormalization(&Value::from("foo"), "Bar", None, &none)
            .unwrap()
    );
}

#[test]
fn testDenormalize() {
    assert_date_interval_equals(
        &get_interval("P00Y00M00DT00H00M00S"),
        &denormalize(
            &DateIntervalNormalizer::default(),
            Value::from("P00Y00M00DT00H00M00S"),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testDenormalizeUsingFormatPassedInContext() {
    let normalizer = DateIntervalNormalizer::default();
    for &(format, input, output) in DATA_PROVIDER_ISO {
        assert_date_interval_equals(
            &get_interval(output),
            &denormalize(
                &normalizer,
                Value::from(input),
                &php_array![FORMAT_KEY => format],
            ),
        );
    }
}

#[test]
fn testDenormalizeUsingFormatPassedInConstructor() {
    for &(format, input, output) in DATA_PROVIDER_ISO {
        let normalizer = DateIntervalNormalizer::new(&php_array![FORMAT_KEY => format]);
        assert_date_interval_equals(
            &get_interval(output),
            &denormalize(&normalizer, Value::from(input), &PhpArray::new()),
        );
    }
}

#[test]
fn testDenormalizeIntervalsWithOmittedPartsBeingZero() {
    let normalizer = DateIntervalNormalizer::default();

    assert_date_interval_equals(
        &get_interval("P3Y2M4DT0H0M0S"),
        &denormalize(&normalizer, Value::from("P3Y2M4D"), &PhpArray::new()),
    );
    assert_date_interval_equals(
        &get_interval("P0Y0M0DT12H34M0S"),
        &denormalize(&normalizer, Value::from("PT12H34M"), &PhpArray::new()),
    );
}

#[test]
fn testDenormalizeIntervalWithBothWeeksAndDays() {
    let input = "P1W1D";
    let interval = denormalize(
        &DateIntervalNormalizer::default(),
        Value::from(input),
        &php_array![FORMAT_KEY => "%rP%yY%mM%wW%dDT%hH%iM%sS"],
    );
    assert_date_interval_equals(&get_interval(input), &interval);
    assert_eq!(
        interval
            .as_object()
            .unwrap()
            .downcast_ref::<DateInterval>()
            .unwrap()
            .d,
        8
    );
}

fn denormalize_error(data: Value, context: &PhpArray) -> php2rs_rustfony_serializer::Error {
    DateIntervalNormalizer::default()
        .denormalize(data, "DateInterval", None, context)
        .unwrap_err()
}

#[test]
fn testDenormalizeExpectsString() {
    assert!(denormalize_error(Value::Int(1234), &PhpArray::new()).is_a(NOT_NORMALIZABLE));
}

#[test]
fn testDenormalizeNonISO8601IntervalStringThrowsException() {
    let error = denormalize_error(Value::from("10 years 2 months 3 days"), &PhpArray::new());
    assert!(error.is_a(NOT_NORMALIZABLE));
    assert_eq!(
        error.get_message(),
        "Expected a valid ISO 8601 interval string."
    );
}

#[test]
fn testDenormalizeInvalidDataThrowsException() {
    assert!(
        denormalize_error(Value::from("invalid interval"), &PhpArray::new()).is_a(NOT_NORMALIZABLE)
    );
}

#[test]
fn testDenormalizeFormatMismatchThrowsException() {
    assert!(
        denormalize_error(
            Value::from("P00Y00M00DT00H00M00S"),
            &php_array![FORMAT_KEY => "P%yY%mM%dD"]
        )
        .is_a(NOT_NORMALIZABLE)
    );
}
