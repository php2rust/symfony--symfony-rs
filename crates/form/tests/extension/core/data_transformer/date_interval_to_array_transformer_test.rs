//! Port of Extension/Core/DataTransformer/DateIntervalToArrayTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateIntervalToArrayTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateIntervalToArrayTransformer;

use super::date_interval_test_case::{assert_date_interval_equals, interval, interval_value};
use super::date_time_test_case::{TRANSFORMATION_FAILED, assert_failure};
use crate::common::{assert_exception, assert_same};

/// `new DateIntervalToArrayTransformer($fields, $pad)`.
fn transformer(fields: Option<&[&str]>, pad: bool) -> DateIntervalToArrayTransformer {
    DateIntervalToArrayTransformer::new(
        fields.map(|fields| fields.iter().map(|f| (*f).to_owned()).collect()),
        pad,
    )
}

/// `$transformer->transform($input)` as an array.
fn transform(
    transformer: &DateIntervalToArrayTransformer,
    input: &Value,
) -> Result<PhpArray, Error> {
    match transformer.transform(input)? {
        Value::Array(array) => Ok(array),
        other => panic!("not an array: {other:?}"),
    }
}

/// `ksort($array)`.
fn ksorted(mut array: PhpArray) -> PhpArray {
    array.ksort();
    array
}

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = transformer(None, false);
    let input = interval_value("P1Y2M3DT4H5M6S");
    let output = arr![
        "years" => "1",
        "months" => "2",
        "days" => "3",
        "hours" => "4",
        "minutes" => "5",
        "seconds" => "6",
        "invert" => false,
    ];
    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let transformer = transformer(None, false);
    let output = arr![
        "years" => "",
        "months" => "",
        "days" => "",
        "hours" => "",
        "minutes" => "",
        "seconds" => "",
        "invert" => false,
    ];
    assert_same(&output, &transform(&transformer, &Value::Null)?);
    Ok(())
}

#[test]
fn testTransformEmptyWithFields() -> Result<(), Error> {
    let transformer = transformer(Some(&["years", "weeks", "minutes", "seconds"]), false);
    let output = arr![
        "years" => "",
        "weeks" => "",
        "minutes" => "",
        "seconds" => "",
    ];
    assert_same(&output, &transform(&transformer, &Value::Null)?);
    Ok(())
}

#[test]
fn testTransformWithFields() -> Result<(), Error> {
    let transformer = transformer(Some(&["years", "minutes", "seconds"]), false);
    let input = interval_value("P1Y2M3DT4H5M6S");
    let output = arr![
        "years" => "1",
        "minutes" => "5",
        "seconds" => "6",
    ];
    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformWithWeek() -> Result<(), Error> {
    let transformer = transformer(Some(&["weeks", "minutes", "seconds"]), false);
    let input = interval_value("P1Y2M3WT4H5M6S");
    let output = arr![
        "weeks" => "3",
        "minutes" => "5",
        "seconds" => "6",
    ];
    let input = transform(&transformer, &input)?;
    assert_same(&ksorted(output), &ksorted(input));
    Ok(())
}

#[test]
fn testTransformWithZeroWeek() -> Result<(), Error> {
    let transformer = transformer(Some(&["weeks", "minutes", "seconds"]), false);
    let input = interval_value("P1Y2M0WT4H5M6S");
    let output = arr![
        "weeks" => "0",
        "minutes" => "5",
        "seconds" => "6",
    ];
    let input = transform(&transformer, &input)?;
    assert_same(&ksorted(output), &ksorted(input));
    Ok(())
}

#[test]
fn testTransformDaysToWeeks() -> Result<(), Error> {
    let transformer = transformer(Some(&["weeks", "minutes", "seconds"]), false);
    let input = interval_value("P1Y2M23DT4H5M6S");
    let output = arr![
        "weeks" => "3",
        "minutes" => "5",
        "seconds" => "6",
    ];
    let input = transform(&transformer, &input)?;
    assert_same(&ksorted(output), &ksorted(input));
    Ok(())
}

#[test]
fn testTransformDaysNotOverflowingToWeeks() -> Result<(), Error> {
    let transformer = transformer(Some(&["days", "minutes", "seconds"]), false);
    let input = interval_value("P1Y2M23DT4H5M6S");
    let output = arr![
        "days" => "23",
        "minutes" => "5",
        "seconds" => "6",
    ];
    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformWithInvert() -> Result<(), Error> {
    let transformer = transformer(Some(&["years", "invert"]), false);
    let mut input = interval("P1Y");
    input.invert = true;
    let output = arr![
        "years" => "1",
        "invert" => true,
    ];
    assert_same(
        &output,
        &transform(&transformer, &Value::new_object(input))?,
    );
    Ok(())
}

#[test]
fn testTransformWithPadding() -> Result<(), Error> {
    let transformer = transformer(None, true);
    let input = interval_value("P1Y2M3DT4H5M6S");
    let output = arr![
        "years" => "01",
        "months" => "02",
        "days" => "03",
        "hours" => "04",
        "minutes" => "05",
        "seconds" => "06",
        "invert" => false,
    ];
    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testTransformWithFieldsAndPadding() -> Result<(), Error> {
    let transformer = transformer(Some(&["years", "minutes", "seconds"]), true);
    let input = interval_value("P1Y2M3DT4H5M6S");
    let output = arr![
        "years" => "01",
        "minutes" => "05",
        "seconds" => "06",
    ];
    assert_same(&output, &transform(&transformer, &input)?);
    Ok(())
}

#[test]
fn testReverseTransformRequiresDateTime() -> Result<(), Error> {
    let transformer = transformer(None, false);
    assert!(matches!(
        transformer.reverse_transform(&Value::Null)?,
        Value::Null
    ));
    assert_exception(
        "UnexpectedTypeException",
        transformer.reverse_transform(&Value::from("12345")),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithUnsetFields() {
    let transformer = transformer(None, false);
    let input = arr!["years" => "1"];
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::Array(input)),
    );
}

#[test]
fn testReverseTransformWithEmptyFields() {
    let transformer = transformer(Some(&["years", "minutes", "seconds"]), false);
    let input = arr![
        "years" => "1",
        "minutes" => "",
        "seconds" => "6",
    ];
    assert_failure(
        TRANSFORMATION_FAILED,
        "This amount of \"minutes\" is invalid",
        transformer.reverse_transform(&Value::Array(input)),
    );
}

#[test]
fn testReverseTransformWithWrongInvertType() {
    let transformer = transformer(Some(&["invert"]), false);
    let input = arr!["invert" => "1"];
    assert_failure(
        TRANSFORMATION_FAILED,
        "The value of \"invert\" must be boolean",
        transformer.reverse_transform(&Value::Array(input)),
    );
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let transformer = transformer(None, false);
    let input = arr![
        "years" => "1",
        "months" => "2",
        "days" => "3",
        "hours" => "4",
        "minutes" => "5",
        "seconds" => "6",
        "invert" => false,
    ];
    let output = interval("P01Y02M03DT04H05M06S");
    assert_date_interval_equals(
        &output,
        &transformer.reverse_transform(&Value::Array(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformWithWeek() -> Result<(), Error> {
    let transformer = transformer(
        Some(&["years", "months", "weeks", "hours", "minutes", "seconds"]),
        false,
    );
    let input = arr![
        "years" => "1",
        "months" => "2",
        "weeks" => "3",
        "hours" => "4",
        "minutes" => "5",
        "seconds" => "6",
    ];
    let output = interval("P1Y2M21DT4H5M6S");
    assert_date_interval_equals(
        &output,
        &transformer.reverse_transform(&Value::Array(input))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformWithFields() -> Result<(), Error> {
    let transformer = transformer(Some(&["years", "minutes", "seconds"]), false);
    let input = arr![
        "years" => "1",
        "minutes" => "5",
        "seconds" => "6",
    ];
    let output = interval("P1Y0M0DT0H5M6S");
    assert_date_interval_equals(
        &output,
        &transformer.reverse_transform(&Value::Array(input))?,
    );
    Ok(())
}

#[test]
fn testBothTransformsWithWeek() -> Result<(), Error> {
    let transformer = transformer(
        Some(&["years", "months", "weeks", "hours", "minutes", "seconds"]),
        false,
    );
    let interval_ = interval_value("P1Y2M21DT4H5M6S");
    let array = arr![
        "years" => "1",
        "months" => "2",
        "weeks" => "3",
        "hours" => "4",
        "minutes" => "5",
        "seconds" => "6",
    ];
    let mut input = ksorted(transform(&transformer, &interval_)?);
    assert_same(&ksorted(array), &input);
    let interval_ = interval("P1Y2M0DT4H5M6S");
    input.insert("weeks", Value::from("0"));
    assert_date_interval_equals(
        &interval_,
        &transformer.reverse_transform(&Value::Array(input))?,
    );
    Ok(())
}
