//! Port of ChoiceToValueTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/ChoiceToValueTransformerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::choice_list::array_choice_list::ArrayChoiceList;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::ChoiceToValueTransformer;

use crate::common::assert_exception;

/// `setUp()`: the transformer over `['', false, 'X', $last]`.
fn transformer(last: Value) -> Result<ChoiceToValueTransformer, Error> {
    let choice_list = ArrayChoiceList::new(
        &PhpArray::list([Value::from(""), Value::Bool(false), Value::from("X"), last]),
        None,
    )?;
    Ok(ChoiceToValueTransformer::new(Arc::new(choice_list)))
}

/// `$this->transformer`.
fn plain() -> Result<ChoiceToValueTransformer, Error> {
    transformer(Value::Bool(true))
}

/// `$this->transformerWithNull`.
fn with_null() -> Result<ChoiceToValueTransformer, Error> {
    transformer(Value::Null)
}

#[track_caller]
fn assert_identical(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `transformProvider()`.
fn transform_provider() -> [(Value, &'static str, Value, &'static str); 4] {
    // more extensive test set can be found in FormUtilTest
    [
        (Value::from(""), "", Value::from(""), "0"),
        (Value::Bool(false), "0", Value::Bool(false), "1"),
        (Value::from("X"), "X", Value::from("X"), "2"),
        (Value::Bool(true), "1", Value::Null, "3"),
    ]
}

#[test]
fn testTransform() -> Result<(), Error> {
    for (input, output, input_with_null, output_with_null) in transform_provider() {
        assert_identical(&Value::from(output), &plain()?.transform(&input)?);
        assert_identical(
            &Value::from(output_with_null),
            &with_null()?.transform(&input_with_null)?,
        );
    }
    Ok(())
}

/// `reverseTransformProvider()`: values are expected to be valid choice
/// keys already and stay the same.
fn reverse_transform_provider() -> [(&'static str, Value, &'static str, Value); 4] {
    [
        ("", Value::from(""), "0", Value::from("")),
        ("0", Value::Bool(false), "1", Value::Bool(false)),
        ("X", Value::from("X"), "2", Value::from("X")),
        ("1", Value::Bool(true), "3", Value::Null),
    ]
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (input, output, input_with_null, output_with_null) in reverse_transform_provider() {
        assert_identical(&output, &plain()?.reverse_transform(&Value::from(input))?);
        assert_identical(
            &output_with_null,
            &with_null()?.reverse_transform(&Value::from(input_with_null))?,
        );
    }
    Ok(())
}

/// `reverseTransformExpectsStringOrNullProvider()`.
fn reverse_transform_expects_string_or_null_provider() -> [Value; 4] {
    [
        Value::Int(0),
        Value::Bool(true),
        Value::Bool(false),
        Value::Array(PhpArray::new()),
    ]
}

#[test]
fn testReverseTransformExpectsStringOrNull() -> Result<(), Error> {
    for value in reverse_transform_expects_string_or_null_provider() {
        assert_exception(
            "TransformationFailedException",
            plain()?.reverse_transform(&value),
        );
    }
    Ok(())
}
