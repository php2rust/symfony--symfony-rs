//! Port of BooleanToStringTransformerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/BooleanToStringTransformerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::BooleanToStringTransformer;

use crate::common::assert_exception;

/// `self::TRUE_VALUE`.
const TRUE_VALUE: &str = "1";

/// `setUp()`.
fn transformer() -> Result<BooleanToStringTransformer, Error> {
    BooleanToStringTransformer::new(TRUE_VALUE)
}

#[test]
fn testTransform() -> Result<(), Error> {
    let transformer = transformer()?;
    assert_eq!(
        Value::from(TRUE_VALUE),
        transformer.transform(&Value::Bool(true))?
    );
    assert_eq!(Value::Null, transformer.transform(&Value::Bool(false))?);
    Ok(())
}

// https://github.com/symfony/symfony/issues/8989
#[test]
fn testTransformAcceptsNull() -> Result<(), Error> {
    assert_eq!(Value::Null, transformer()?.transform(&Value::Null)?);
    Ok(())
}

#[test]
fn testTransformFailsIfString() -> Result<(), Error> {
    assert_exception(
        "TransformationFailedException",
        transformer()?.transform(&Value::from("1")),
    );
    Ok(())
}

#[test]
fn testReverseTransformFailsIfInteger() -> Result<(), Error> {
    assert_exception(
        "TransformationFailedException",
        transformer()?.reverse_transform(&Value::Int(1)),
    );
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    let transformer = transformer()?;
    assert_eq!(
        Value::Bool(true),
        transformer.reverse_transform(&Value::from(TRUE_VALUE))?
    );
    assert_eq!(
        Value::Bool(true),
        transformer.reverse_transform(&Value::from("foobar"))?
    );
    assert_eq!(
        Value::Bool(true),
        transformer.reverse_transform(&Value::from(""))?
    );
    assert_eq!(
        Value::Bool(false),
        transformer.reverse_transform(&Value::Null)?
    );
    Ok(())
}

#[test]
fn testCustomFalseValues() -> Result<(), Error> {
    let custom_false_transformer = BooleanToStringTransformer::with_false_values(
        TRUE_VALUE,
        vec![Value::from("0"), Value::from("myFalse"), Value::Bool(true)],
    )?;
    assert_eq!(
        Value::Bool(false),
        custom_false_transformer.reverse_transform(&Value::from("myFalse"))?
    );
    assert_eq!(
        Value::Bool(false),
        custom_false_transformer.reverse_transform(&Value::from("0"))?
    );
    assert_eq!(
        Value::Bool(false),
        custom_false_transformer.reverse_transform(&Value::Bool(true))?
    );
    Ok(())
}

#[test]
fn testTrueValueContainedInFalseValues() {
    assert_exception(
        "InvalidArgumentException",
        BooleanToStringTransformer::with_false_values("0", vec![Value::Null, Value::from("0")]),
    );
}

#[test]
fn testBeStrictOnTrueInFalseValueCheck() {
    assert!(
        BooleanToStringTransformer::with_false_values("0", vec![Value::Null, Value::Bool(false)])
            .is_ok()
    );
}
