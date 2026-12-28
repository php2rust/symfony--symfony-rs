//! Port of ChoicesToValuesTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/ChoicesToValuesTransformerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::choice_list::array_choice_list::ArrayChoiceList;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::ChoicesToValuesTransformer;

use crate::common::assert_exception;

/// A transformer over `choices`.
fn transformer(choices: &PhpArray) -> Result<ChoicesToValuesTransformer, Error> {
    Ok(ChoicesToValuesTransformer::new(Arc::new(
        ArrayChoiceList::new(choices, None)?,
    )))
}

/// `$this->transformer`: `['', false, 'X']`.
fn plain() -> Result<ChoicesToValuesTransformer, Error> {
    transformer(&list!["", false, "X"])
}

/// `$this->transformerWithNull`: `['', false, 'X', null]`.
fn with_null() -> Result<ChoicesToValuesTransformer, Error> {
    transformer(&list!["", false, "X", Value::Null])
}

#[track_caller]
fn assert_identical(expected: PhpArray, actual: &Value) {
    let expected = Value::Array(expected);
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn testTransform() -> Result<(), Error> {
    let mut input = vec![Value::from(""), Value::Bool(false), Value::from("X")];
    let output = list!["", "0", "X"];

    assert_identical(
        output,
        &plain()?.transform(&Value::Array(PhpArray::list(input.clone())))?,
    );

    input.push(Value::Null);
    let output_with_null = list!["0", "1", "2", "3"];

    assert_identical(
        output_with_null,
        &with_null()?.transform(&Value::Array(PhpArray::list(input)))?,
    );
    Ok(())
}

#[test]
fn testTransformNull() -> Result<(), Error> {
    assert_identical(PhpArray::new(), &plain()?.transform(&Value::Null)?);
    Ok(())
}

#[test]
fn testTransformExpectsArray() -> Result<(), Error> {
    assert_exception(
        "TransformationFailedException",
        plain()?.transform(&Value::from("foobar")),
    );
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    // values are expected to be valid choices and stay the same
    let input = list!["", "0", "X"];
    let mut output = vec![Value::from(""), Value::Bool(false), Value::from("X")];

    assert_identical(
        PhpArray::list(output.clone()),
        &plain()?.reverse_transform(&Value::Array(input))?,
    );
    // values are expected to be valid choices and stay the same
    let input_with_null = list!["0", "1", "2", "3"];
    output.push(Value::Null);

    assert_identical(
        PhpArray::list(output),
        &with_null()?.reverse_transform(&Value::Array(input_with_null))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformNull() -> Result<(), Error> {
    assert_identical(PhpArray::new(), &plain()?.reverse_transform(&Value::Null)?);
    assert_identical(
        PhpArray::new(),
        &with_null()?.reverse_transform(&Value::Null)?,
    );
    Ok(())
}

#[test]
fn testReverseTransformExpectsArray() -> Result<(), Error> {
    assert_exception(
        "TransformationFailedException",
        plain()?.reverse_transform(&Value::from("foobar")),
    );
    Ok(())
}
