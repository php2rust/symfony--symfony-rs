//! Port of ArrayToPartsTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/ArrayToPartsTransformerTest.php

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::ArrayToPartsTransformer;

use crate::common::{array, assert_exception};

/// `setUp()`.
fn transformer() -> ArrayToPartsTransformer {
    let keys = |keys: [&str; 3]| keys.map(Key::from).to_vec();
    ArrayToPartsTransformer::new(vec![
        (Key::from("first"), keys(["a", "b", "c"])),
        (Key::from("second"), keys(["d", "e", "f"])),
    ])
}

/// `['a' => '1', ..., 'f' => '6']`.
fn flat() -> Value {
    array([
        ("a", "1".into()),
        ("b", "2".into()),
        ("c", "3".into()),
        ("d", "4".into()),
        ("e", "5".into()),
        ("f", "6".into()),
    ])
}

/// `['first' => ['a' => '1', ...], 'second' => ['d' => '4', ...]]`.
fn parts() -> Value {
    array([
        (
            "first",
            array([("a", "1".into()), ("b", "2".into()), ("c", "3".into())]),
        ),
        (
            "second",
            array([("d", "4".into()), ("e", "5".into()), ("f", "6".into())]),
        ),
    ])
}

#[test]
fn testTransform() -> Result<(), Error> {
    assert!(parts().identical(&transformer().transform(&flat())?));
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    let output = array([("first", Value::Null), ("second", Value::Null)]);
    assert!(output.identical(&transformer().transform(&Value::Null)?));
    Ok(())
}

#[test]
fn testTransformRequiresArray() {
    assert_exception(
        "TransformationFailedException",
        transformer().transform(&Value::from("12345")),
    );
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    assert!(flat().identical(&transformer().reverse_transform(&parts())?));
    Ok(())
}

#[test]
fn testReverseTransformCompletelyEmpty() -> Result<(), Error> {
    let input = array([("first", "".into()), ("second", "".into())]);
    assert_eq!(Value::Null, transformer().reverse_transform(&input)?);
    Ok(())
}

#[test]
fn testReverseTransformCompletelyNull() -> Result<(), Error> {
    let input = array([("first", Value::Null), ("second", Value::Null)]);
    assert_eq!(Value::Null, transformer().reverse_transform(&input)?);
    Ok(())
}

#[test]
fn testReverseTransformPartiallyNull() {
    let input = array([
        (
            "first",
            array([("a", "1".into()), ("b", "2".into()), ("c", "3".into())]),
        ),
        ("second", Value::Null),
    ]);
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
