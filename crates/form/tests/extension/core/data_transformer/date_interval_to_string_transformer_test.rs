//! Port of Extension/Core/DataTransformer/DateIntervalToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateIntervalToStringTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateIntervalToStringTransformer;

use super::date_interval_test_case::{assert_date_interval_equals, interval, interval_value};
use crate::common::assert_exception;

/// `dataProviderISO()`.
const DATA_PROVIDER_ISO: [(&str, &str, &str); 8] = [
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
    ("P%wW", "P2W", "P2W"),
    ("P%WW", "P02W", "P2W"),
];

/// `dataProviderDate()`.
const DATA_PROVIDER_DATE: [(&str, &str, &str); 6] = [
    (
        "%y years %m months %d days %h hours %i minutes %s seconds",
        "10 years 2 months 3 days 16 hours 5 minutes 6 seconds",
        "P10Y2M3DT16H5M6S",
    ),
    (
        "%y years %m months %d days %h hours %i minutes",
        "10 years 2 months 3 days 16 hours 5 minutes",
        "P10Y2M3DT16H5M",
    ),
    (
        "%y years %m months %d days %h hours",
        "10 years 2 months 3 days 16 hours",
        "P10Y2M3DT16H",
    ),
    (
        "%y years %m months %d days",
        "10 years 2 months 3 days",
        "P10Y2M3D",
    ),
    ("%y years %m months", "10 years 2 months", "P10Y2M"),
    ("%y year", "1 year", "P1Y"),
];

#[test]
fn testTransform() -> Result<(), Error> {
    for (format, output, input) in DATA_PROVIDER_ISO {
        let transformer = DateIntervalToStringTransformer::new(format);
        let input = interval_value(input);
        assert_eq!(
            Value::from(output),
            transformer.transform(&input)?,
            "{format}"
        );
    }
    Ok(())
}

#[test]
fn testTransformWeeksWithEscapedPercent() -> Result<(), Error> {
    let transformer = DateIntervalToStringTransformer::new("%%w = %w");

    assert_eq!(
        Value::from("%w = 2"),
        transformer.transform(&interval_value("P16D"))?
    );
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = DateIntervalToStringTransformer::default();
    assert_eq!(Value::from(""), transformer.transform(&Value::Null)?);
    Ok(())
}

#[test]
fn testTransformExpectsDateTime() {
    let transformer = DateIntervalToStringTransformer::default();
    assert_exception(
        "UnexpectedTypeException",
        transformer.transform(&Value::from("1234")),
    );
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (format, input, output) in DATA_PROVIDER_ISO {
        let reverse_transformer = DateIntervalToStringTransformer::new(format);
        let interval = interval(output);
        assert_date_interval_equals(
            &interval,
            &reverse_transformer.reverse_transform(&Value::from(input))?,
        );
    }
    Ok(())
}

#[test]
fn testReverseTransformDateString() {
    for (format, input, output) in DATA_PROVIDER_DATE {
        let reverse_transformer = DateIntervalToStringTransformer::new(format);
        let _interval = interval(output);
        assert_exception(
            "TransformationFailedException",
            reverse_transformer.reverse_transform(&Value::from(input)),
        );
    }
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    let reverse_transformer = DateIntervalToStringTransformer::default();
    assert!(matches!(
        reverse_transformer.reverse_transform(&Value::from(""))?,
        Value::Null
    ));
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() {
    let reverse_transformer = DateIntervalToStringTransformer::default();
    assert_exception(
        "UnexpectedTypeException",
        reverse_transformer.reverse_transform(&Value::from(1234)),
    );
}

#[test]
fn testReverseTransformExpectsValidIntervalString() {
    let reverse_transformer = DateIntervalToStringTransformer::default();
    assert_exception(
        "TransformationFailedException",
        reverse_transformer.reverse_transform(&Value::from("10Y")),
    );
}
