//! StringNodeTest.php at symfony/config v8.2.3. Names and assertions are
//! PHPUnit's; the `#[TestWith]` rows are upstream's.
//!
//! Upstream: symfony/config Tests/Definition/StringNodeTest.php

use common::{TestResult, expect_class, expect_exception};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_config::definition::StringNode;
use php2rs_rustfony_config::{Class, Error, Node};

use crate::common;

#[test]
fn testNormalize() -> TestResult {
    for value in ["", "valid string"] {
        let node = StringNode::new("test", None)?;
        assert_eq!(node.normalize(Value::from(value))?, Value::from(value));
    }
    Ok(())
}

#[test]
fn testNormalizeThrowsExceptionOnInvalidValues() -> TestResult {
    for value in [
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        Value::Int(0),
        Value::Int(1),
        Value::Float(0.0),
        Value::Float(0.1),
        Value::Array(PhpArray::new()),
        Value::Array(php_array!["foo" => "bar"]),
    ] {
        let node = StringNode::new("test", None)?;
        expect_class(node.normalize(value), Class::InvalidType);
    }
    Ok(())
}

fn node_with_default(default: Value) -> Result<Node, Error> {
    let node = StringNode::new("test", None)?;
    node.set_default_value(default)?;
    Ok(node)
}

#[test]
fn testNullIsAcceptedWhenTheDefaultIsNull() -> TestResult {
    let node = node_with_default(Value::Null)?;

    assert!(node.normalize(Value::Null)?.is_null());
    assert!(node.finalize(Value::Null)?.is_null());
    Ok(())
}

#[test]
fn testInvalidValueWhenTheDefaultIsNull() -> TestResult {
    expect_exception(
        node_with_default(Value::Null)?.normalize(1.into()),
        Class::InvalidType,
        "Invalid type for path \"test\". Expected \"string\" or \"null\", but got \"int\".",
    );
    Ok(())
}

#[test]
fn testNullIsRejectedWhenTheDefaultIsNotNull() -> TestResult {
    expect_exception(
        node_with_default("foo".into())?.normalize(Value::Null),
        Class::InvalidType,
        "Invalid type for path \"test\". Expected \"string\", but got \"null\".",
    );
    Ok(())
}
