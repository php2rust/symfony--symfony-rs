//! IntegerNodeTest.php at symfony/config v8.2.2. Names and assertions
//! are PHPUnit's; provider rows are upstream's, written as literals.
//! Placeholders are thread-local here, so each test starts from none.
//!
//! Upstream: symfony/config Tests/Definition/IntegerNodeTest.php

use common::{TestResult, expect_class, expect_exception};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Number, PhpArray, Value, php_array};
use php2rs_rustfony_config::Class;
use php2rs_rustfony_config::definition::builder::IntegerNodeDefinition;
use php2rs_rustfony_config::definition::{IntegerNode, reset_placeholders, set_placeholder};

use crate::common;

fn get_valid_values() -> Vec<i64> {
    vec![1798, -678, 0]
}

#[test]
fn testNormalize() -> TestResult {
    for value in get_valid_values() {
        let node = IntegerNode::new("test", None, None, None)?;
        assert_eq!(node.normalize(Value::Int(value))?, Value::Int(value));
    }
    Ok(())
}

#[test]
fn testValidNonEmptyValues() -> TestResult {
    for value in get_valid_values() {
        let node = IntegerNode::new("test", None, None, None)?;
        node.set_allow_empty_value(false)?;
        assert_eq!(node.finalize(Value::Int(value))?, Value::Int(value));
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
        Value::Float(0.0),
        Value::Float(0.1),
        Value::Array(PhpArray::new()),
        Value::Array(php_array!["foo" => "bar"]),
        StdClass::object(PhpArray::new()),
    ]
}

#[test]
fn testNormalizeThrowsExceptionOnInvalidValues() -> TestResult {
    for value in get_invalid_values() {
        let node = IntegerNode::new("test", None, None, None)?;
        expect_class(node.normalize(value), Class::InvalidType);
    }
    Ok(())
}

#[test]
fn testFinalizeAcceptsEnvPlaceholderBelowMin() -> TestResult {
    let node = IntegerNode::new("max_retries", None, Some(Number::Int(1)), None)?;
    set_placeholder(b"env_BAR", php_array!["int" => 0])?;
    let result = node.finalize(Value::from("env_BAR"));
    reset_placeholders();
    assert_eq!(result?, Value::from("env_BAR"));
    Ok(())
}

#[test]
fn testNullIsAcceptedWhenTheDefaultIsNull() -> TestResult {
    let node = IntegerNodeDefinition::new("test")
        .default_null()?
        .min(4)?
        .get_node(false)?;

    assert!(node.normalize(Value::Null)?.is_null());
    assert!(node.finalize(Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testInvalidValueWhenTheDefaultIsNull() -> TestResult {
    let node = IntegerNodeDefinition::new("test")
        .default_null()?
        .get_node(false)?;

    expect_exception(
        node.normalize("foo".into()),
        Class::InvalidType,
        "Invalid type for path \"test\". Expected \"int\" or \"null\", but got \"string\".",
    );
    Ok(())
}

#[test]
fn testNullIsRejectedWhenTheDefaultIsNotNull() -> TestResult {
    let node = IntegerNodeDefinition::new("test")
        .default_value(Value::Int(3))?
        .get_node(false)?;

    expect_exception(
        node.normalize(Value::Null),
        Class::InvalidType,
        "Invalid type for path \"test\". Expected \"int\", but got \"null\".",
    );
    Ok(())
}
