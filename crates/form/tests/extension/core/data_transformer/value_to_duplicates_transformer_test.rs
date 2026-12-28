//! Port of ValueToDuplicatesTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/ValueToDuplicatesTransformerTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::ValueToDuplicatesTransformer;

use crate::common::{array, assert_exception};

/// `setUp()`.
fn transformer() -> ValueToDuplicatesTransformer {
    ValueToDuplicatesTransformer::new(vec![Key::from("a"), Key::from("b"), Key::from("c")])
}

/// `['a' => $a, 'b' => $b, 'c' => $c]`.
fn abc(a: Value, b: Value, c: Value) -> Value {
    array([("a", a), ("b", b), ("c", c)])
}

#[test]
fn testTransform() -> Result<(), Error> {
    let output = abc("Foo".into(), "Foo".into(), "Foo".into());
    assert!(output.identical(&transformer().transform(&Value::from("Foo"))?));
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let output = abc(Value::Null, Value::Null, Value::Null);
    assert!(output.identical(&transformer().transform(&Value::Null)?));
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let input = abc("Foo".into(), "Foo".into(), "Foo".into());
    assert!(Value::from("Foo").identical(&transformer().reverse_transform(&input)?));
    Ok(())
}

#[test]
fn testReverseTransformCompletelyEmpty() -> Result<(), Error> {
    let input = abc("".into(), "".into(), "".into());
    assert!(Value::from("").identical(&transformer().reverse_transform(&input)?));
    Ok(())
}

#[test]
fn testReverseTransformCompletelyNull() -> Result<(), Error> {
    let input = abc(Value::Null, Value::Null, Value::Null);
    assert_eq!(Value::Null, transformer().reverse_transform(&input)?);
    Ok(())
}

#[test]
fn testReverseTransformEmptyArray() -> Result<(), Error> {
    let empty = || Value::from(PhpArray::new());
    let input = abc(empty(), empty(), empty());
    assert_eq!(Value::Null, transformer().reverse_transform(&input)?);
    Ok(())
}

#[test]
fn testReverseTransformZeroString() -> Result<(), Error> {
    let input = abc("0".into(), "0".into(), "0".into());
    assert!(Value::from("0").identical(&transformer().reverse_transform(&input)?));
    Ok(())
}

#[test]
fn testReverseTransformPartiallyNull() {
    let input = abc("Foo".into(), "Foo".into(), Value::Null);
    assert_exception(
        "TransformationFailedException",
        transformer().reverse_transform(&input),
    );
}

#[test]
fn testReverseTransformDifferences() {
    let input = abc("Foo".into(), "Bar".into(), "Foo".into());
    assert_exception(
        "TransformationFailedException",
        transformer().reverse_transform(&input),
    );
}

#[test]
fn testReverseTransformRequiresArray() {
    assert_exception(
        "TransformationFailedException",
        transformer().reverse_transform(&Value::from("12345")),
    );
}
