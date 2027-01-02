//! NodeDefinitionTest.php at symfony/config v8.2.3. Names and assertions
//! are PHPUnit's; provider rows are upstream's, written as literals.
//! The mock of testSetPathSeparatorChangesChildren is a
//! [`CustomDefinition`] that overrides `setParent()` and
//! `setPathSeparator()` and counts the calls. `ReflectionProperty` reads
//! are `property()`; Composer's installed phpunit/phpunit is registered
//! with the version the oracle reports.
//!
//! Upstream: symfony/config Tests/Definition/Builder/NodeDefinitionTest.php

use std::sync::{Arc, Mutex};

use common::{TestResult, expect_exception};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_config::definition::builder::node_definition::NODE_DEFINITION;
use php2rs_rustfony_config::definition::builder::{
    ArrayNodeDefinition, Builtin, Call, CustomDefinition, NodeClass, NodeDefinition, Parent,
    VariableNodeDefinition,
};
use php2rs_rustfony_config::{Class, Error, Node, composer};

use crate::common;

#[derive(Default)]
struct MockDefinition {
    path_separators: Mutex<Vec<Vec<u8>>>,
    parents: Mutex<Vec<Parent>>,
}

struct Mock(Arc<MockDefinition>);

impl CustomDefinition for Mock {
    fn class(&self) -> &'static str {
        "MockObject_NodeDefinition"
    }

    fn create_node(&self, _definition: &NodeDefinition) -> Result<Node, Error> {
        Err(Error::new(Class::Error, "not expected"))
    }

    fn set_parent(&self, _definition: &NodeDefinition, parent: &Parent) -> Call {
        if let Ok(mut p) = self.0.parents.lock() {
            p.push(parent.clone());
        }
        Call::Done
    }

    fn set_path_separator(&self, _definition: &NodeDefinition, separator: &[u8]) -> Call {
        if let Ok(mut s) = self.0.path_separators.lock() {
            s.push(separator.to_vec());
        }
        Call::Done
    }
}

#[test]
fn testSetPathSeparatorChangesChildren() -> TestResult {
    let parent_node = ArrayNodeDefinition::new("name");
    let calls = Arc::new(MockDefinition::default());
    let child_node = NodeDefinition::of_class(
        &NodeClass::Custom(Arc::new(Mock(calls.clone()))),
        None::<&str>,
    )?;

    parent_node.append(&child_node);
    parent_node.set_path_separator("/");

    let parents = calls.parents.lock().map_err(|_| "poisoned")?;
    assert_eq!(parents.len(), 1);
    assert!(matches!(&parents[0], Parent::Definition(d) if d.same(&parent_node)));
    let separators = calls.path_separators.lock().map_err(|_| "poisoned")?;
    assert_eq!(*separators, vec![b"/".to_vec()]);
    Ok(())
}

fn doc_url(node: &ArrayNodeDefinition) -> Result<Vec<u8>, Error> {
    let attributes = node.property("attributes")?;
    Ok(attributes
        .as_array()
        .and_then(|a| a.get(&Key::from("docUrl")))
        .and_then(Value::as_string)
        .map_or_default(|s| s.to_vec()))
}

#[test]
fn testDocUrl() -> TestResult {
    composer::set_installed_versions([("phpunit/phpunit", Some("11.5.57.0"))]);
    let node = ArrayNodeDefinition::new("node");
    node.doc_url(
        "https://example.com/doc/{package}/{version:major}.{version:minor}",
        Some("phpunit/phpunit"),
    )?;

    // ~^https://example.com/doc/phpunit/phpunit/\d+\.\d+$~
    let url = String::from_utf8(doc_url(&node)?)?;
    let rest = url
        .strip_prefix("https://example.com/doc/phpunit/phpunit/")
        .ok_or("prefix")?;
    let (major, minor) = rest.split_once('.').ok_or("no dot")?;
    assert!(!major.is_empty() && major.bytes().all(|b| b.is_ascii_digit()));
    assert!(!minor.is_empty() && minor.bytes().all(|b| b.is_ascii_digit()));
    Ok(())
}

#[test]
fn testDocUrlWithoutPackage() -> TestResult {
    let node = ArrayNodeDefinition::new("node");
    node.doc_url(
        "https://example.com/doc/empty{version:major}.empty{version:minor}",
        None,
    )?;
    assert_eq!(doc_url(&node)?, b"https://example.com/doc/empty.empty");
    Ok(())
}

#[test]
fn testUnknownPackageThrowsException() {
    let node = ArrayNodeDefinition::new("node");
    expect_exception(
        node.doc_url(
            "https://example.com/doc/{package}/{version:major}.{version:minor}",
            Some("phpunit/invalid"),
        ),
        Class::Other {
            class: "OutOfBoundsException".to_owned(),
            exception: true,
        },
        "Package \"phpunit/invalid\" is not installed",
    );
}

fn provide_definition_classes_and_default_values() -> Vec<(Builtin, Value)> {
    vec![
        (Builtin::Array, Value::Array(PhpArray::new())),
        (Builtin::Scalar, Value::Null),
        (Builtin::Boolean, Value::Bool(false)),
        (Builtin::String, Value::from("default")),
        (Builtin::Variable, Value::from("default")),
    ]
}

#[test]
fn testIncoherentRequiredAndDefaultValue() -> TestResult {
    for (class, default_value) in provide_definition_classes_and_default_values() {
        let node = NodeDefinition::of_class(&NodeClass::Builtin(class), "foo")?;
        assert!(node.is_instance_of(NODE_DEFINITION));
        expect_exception(
            node.default_value(default_value)
                .and_then(|n| n.is_required()),
            Class::InvalidDefinition,
            "The node \"foo\" cannot be required and have a default value.",
        );
    }
    Ok(())
}

#[test]
fn testIncoherentDefaultValueAndRequired() -> TestResult {
    for (class, default_value) in provide_definition_classes_and_default_values() {
        let node = NodeDefinition::of_class(&NodeClass::Builtin(class), "foo")?;
        assert!(node.is_instance_of(NODE_DEFINITION));
        expect_exception(
            node.is_required()
                .and_then(|n| n.default_value(default_value)),
            Class::InvalidDefinition,
            "The node \"foo\" cannot be required and have a default value.",
        );
    }
    Ok(())
}

#[test]
fn testAliasOf() -> TestResult {
    let node = VariableNodeDefinition::new("foo").alias_of("bar");

    assert_eq!(
        Value::from("bar"),
        node.get_node(false)?
            .get_attribute(b"alias_of", Value::Null)
    );
    Ok(())
}

fn types(node: &Node) -> Vec<String> {
    node.get_normalized_types()
        .iter()
        .map(|t| String::from_utf8_lossy(t.as_bytes()).into_owned())
        .collect()
}

fn bar(value: impl Into<Value>) -> Value {
    Value::Array(PhpArray::from_iter([(Key::from("bar"), value.into())]))
}

#[test]
fn testGetNodeWithRawNormalizationClosure() -> TestResult {
    let definition = ArrayNodeDefinition::new("foo");
    definition
        .before_normalization_closure(Arc::new(|v| {
            Ok(match v {
                Value::Array(_) => v,
                _ => bar(v),
            })
        }))
        .children()
        .scalar_node("bar")?
        .end()
        .end();

    let node = definition.get_node(false)?;

    assert_eq!(["any", "array"].as_slice(), types(&node));
    assert_eq!(bar("baz"), node.normalize("baz".into())?);
    Ok(())
}

#[test]
fn testGetNodeCalledMultipleTimesWithAdditionalNormalization() -> TestResult {
    let definition = ArrayNodeDefinition::new("foo");
    definition
        .before_normalization()
        .if_string()
        .then(|v| Ok(bar(v)))
        .end()?
        .children()
        .scalar_node("bar")?
        .end()
        .end();

    let first = definition.get_node(false)?;
    assert_eq!(["string", "array"].as_slice(), types(&first));

    definition
        .before_normalization()
        .if_true()
        .then(|_| Ok(bar("enabled")))
        .end()?;

    let second = definition.get_node(false)?;
    assert_eq!(["string", "bool", "array"].as_slice(), types(&second));
    assert_eq!(bar("enabled"), second.normalize(Value::Bool(true))?);
    Ok(())
}
