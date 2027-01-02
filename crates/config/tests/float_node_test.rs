//! FloatNodeTest.php at symfony/config v8.2.3. Names and assertions are
//! PHPUnit's; provider rows are upstream's, written as literals.
//!
//! Upstream: symfony/config Tests/Definition/FloatNodeTest.php

use std::sync::Arc;

use common::{TestResult, expect_class, expect_exception};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Number, PhpArray, Value, php_array};
use php2rs_rustfony_config::definition::builder::FloatNodeDefinition;
use php2rs_rustfony_config::definition::{FloatNode, reset_placeholders, set_placeholder};
use php2rs_rustfony_config::{Class, Error};

use crate::common;

fn get_valid_values() -> Vec<Value> {
    vec![
        Value::Float(1798.0),
        Value::Float(-678.987),
        Value::Float(12.56E45),
        Value::Float(0.0),
        // Integer are accepted too, they will be cast
        Value::Int(17),
        Value::Int(-10),
        Value::Int(0),
    ]
}

#[test]
fn testNormalize() -> TestResult {
    for value in get_valid_values() {
        let node = FloatNode::new("test", None, None, None)?;
        assert_eq!(node.normalize(value.clone())?, value);
    }
    Ok(())
}

#[test]
fn testValidNonEmptyValues() -> TestResult {
    for value in get_valid_values() {
        let node = FloatNode::new("test", None, None, None)?;
        node.set_allow_empty_value(false)?;
        assert_eq!(node.finalize(value.clone())?, value);
    }
    Ok(())
}

fn get_invalid_values() -> Vec<Value> {
    vec![
        Value::Null,
        Value::from(""),
        Value::from("foo"),
        Value::Bool(true),
        Value::Bool(false),
        Value::Array(PhpArray::new()),
        Value::Array(php_array!["foo" => "bar"]),
        StdClass::object(PhpArray::new()),
    ]
}

#[test]
fn testNormalizeThrowsExceptionOnInvalidValues() -> TestResult {
    for value in get_invalid_values() {
        let node = FloatNode::new("test", None, None, None)?;
        expect_class(node.normalize(value), Class::InvalidType);
    }
    Ok(())
}

#[test]
fn testFinalizeAcceptsEnvPlaceholderBelowMin() -> TestResult {
    let node = FloatNode::new("multiplier", None, Some(Number::Int(1)), None)?;
    set_placeholder(b"env_FOO", php_array!["float" => 0.0])?;
    let result = node.finalize(Value::from("env_FOO"));
    reset_placeholders();
    assert_eq!(result?, Value::from("env_FOO"));
    Ok(())
}

#[test]
fn testNullIsAcceptedWhenTheDefaultIsNull() -> TestResult {
    let node = FloatNodeDefinition::new("test")
        .default_null()?
        .min(4)?
        .get_node(false)?;

    assert!(node.normalize(Value::Null)?.is_null());
    assert!(node.finalize(Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testInvalidValueWhenTheDefaultIsNull() -> TestResult {
    let node = FloatNodeDefinition::new("test")
        .default_null()?
        .get_node(false)?;

    expect_exception(
        node.normalize("foo".into()),
        Class::InvalidType,
        "Invalid type for path \"test\". Expected \"float\" or \"null\", but got \"string\".",
    );
    Ok(())
}

#[test]
fn testNullIsRejectedWhenTheDefaultIsNotNull() -> TestResult {
    let node = FloatNodeDefinition::new("test")
        .default_value(Value::Float(1.5))?
        .get_node(false)?;

    expect_exception(
        node.normalize(Value::Null),
        Class::InvalidType,
        "Invalid type for path \"test\". Expected \"float\", but got \"null\".",
    );
    Ok(())
}

#[test]
fn testNanIsNotTreatedAsPlaceholder() -> TestResult {
    let node = FloatNode::new("test", None, None, None)?;
    node.set_final_validation_closures(vec![Arc::new(|value| {
        let nan = matches!(value, Value::Float(f) if f.is_nan());
        Err(Error::new(
            Class::InvalidConfiguration,
            if nan {
                "NAN reached the validation closure."
            } else {
                "Unexpected value."
            },
        ))
    })]);

    let is_nan = |value| matches!(value, Value::Float(f) if f64::is_nan(f));
    assert!(is_nan(node.normalize(f64::NAN.into())?));
    assert_eq!(node.merge(f64::NAN.into(), 1.5.into())?, Value::Float(1.5));
    assert!(is_nan(node.merge(1.5.into(), f64::NAN.into())?));

    expect_exception(
        node.finalize(f64::NAN.into()),
        Class::InvalidConfiguration,
        "NAN reached the validation closure.",
    );
    Ok(())
}

#[test]
fn testFinalizeRejectsNanWithMin() -> TestResult {
    let node = FloatNode::new("ratio", None, Some(Number::Int(0)), None)?;
    expect_exception(
        node.finalize(f64::NAN.into()),
        Class::InvalidConfiguration,
        "The value NAN is not allowed for path \"ratio\". Should be a number",
    );
    Ok(())
}

#[test]
fn testFinalizeRejectsNanWithMax() -> TestResult {
    let node = FloatNode::new("ratio", None, None, Some(Number::Int(1)))?;
    expect_exception(
        node.finalize(f64::NAN.into()),
        Class::InvalidConfiguration,
        "The value NAN is not allowed for path \"ratio\". Should be a number",
    );
    Ok(())
}
