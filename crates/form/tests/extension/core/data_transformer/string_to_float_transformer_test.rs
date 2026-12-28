//! Port of StringToFloatTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/StringToFloatTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::StringToFloatTransformer;

use crate::common::assert_exception;

/// `provideTransformations()`.
fn transformations() -> [(Value, Value); 5] {
    [
        (Value::Null, Value::Null),
        (Value::from("1"), Value::Float(1.)),
        (Value::from("1."), Value::Float(1.)),
        (Value::from("1.0"), Value::Float(1.)),
        (Value::from("1.23"), Value::Float(1.23)),
    ]
}

#[test]
fn testTransform() -> Result<(), Error> {
    for (from, to) in transformations() {
        let transformer = StringToFloatTransformer::new(None);
        assert!(to.identical(&transformer.transform(&from)?), "{from:?}");
    }
    Ok(())
}

#[test]
fn testFailIfTransformingANonString() {
    let transformer = StringToFloatTransformer::new(None);
    assert_exception(
        "TransformationFailedException",
        transformer.transform(&Value::Float(1.0)),
    );
}

#[test]
fn testFailIfTransformingANonNumericString() {
    let transformer = StringToFloatTransformer::new(None);
    assert_exception(
        "TransformationFailedException",
        transformer.transform(&Value::from("foobar")),
    );
}

/// `provideReverseTransformations()`.
fn reverse_transformations() -> [(Value, Value, Option<i64>); 10] {
    [
        (Value::Null, Value::Null, None),
        (Value::Int(1), Value::from("1"), None),
        (Value::Float(1.), Value::from("1"), None),
        (Value::Float(1.0), Value::from("1"), None),
        (Value::Float(1.23), Value::from("1.23"), None),
        (Value::Int(1), Value::from("1.000"), Some(3)),
        (Value::Float(1.0), Value::from("1.000"), Some(3)),
        (Value::Float(1.23), Value::from("1.230"), Some(3)),
        (Value::Float(1.2344), Value::from("1.234"), Some(3)),
        (Value::Float(1.2345), Value::from("1.235"), Some(3)),
    ]
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    for (from, to, scale) in reverse_transformations() {
        let transformer = StringToFloatTransformer::new(scale);
        assert!(
            to.identical(&transformer.reverse_transform(&from)?),
            "{from:?} {scale:?}"
        );
    }
    Ok(())
}

#[test]
fn testFailIfReverseTransformingANonNumeric() {
    let transformer = StringToFloatTransformer::new(None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from("foobar")),
    );
}
