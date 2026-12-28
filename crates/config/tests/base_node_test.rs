//! BaseNodeTest.php at symfony/config v8.2.2. The anonymous `BaseNode`
//! subclass is a [`CustomNode`]; the stubbed parent `NodeInterface` is a
//! custom node whose `getPath()` returns the stubbed path.
//!
//! Upstream: symfony/config Tests/Definition/BaseNodeTest.php

use std::sync::Arc;

use common::TestResult;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_config::definition::base_node::{
    reset_placeholders, set_placeholder, set_placeholder_resolver, set_placeholder_unique_prefix,
};
use php2rs_rustfony_config::definition::builder::TreeBuilder;
use php2rs_rustfony_config::definition::{CustomNode, DEFAULT_PATH_SEPARATOR};
use php2rs_rustfony_config::{Class, Error, Node, Processor};

use crate::common;

/// The test's anonymous class: every method returns null or true.
struct Anonymous;

impl CustomNode for Anonymous {
    fn class(&self) -> &'static str {
        "BaseNode@anonymous"
    }
    fn validate_type(&self, _: &Node, _: &Value) -> Result<(), Error> {
        Ok(())
    }
    fn normalize_value(&self, _: &Node, _: Value) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn merge_values(&self, _: &Node, _: Value, _: Value) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn finalize_value(&self, _: &Node, _: Value) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn has_default_value(&self, _: &Node) -> bool {
        true
    }
    fn get_default_value(&self, _: &Node) -> Result<Value, Error> {
        Ok(Value::Null)
    }
}

/// `$this->createStub(NodeInterface::class)` with `getPath()` stubbed.
struct StubParent(&'static str);

impl CustomNode for StubParent {
    fn class(&self) -> &'static str {
        "NodeInterface@stub"
    }
    fn validate_type(&self, _: &Node, _: &Value) -> Result<(), Error> {
        Ok(())
    }
    fn normalize_value(&self, _: &Node, v: Value) -> Result<Value, Error> {
        Ok(v)
    }
    fn merge_values(&self, _: &Node, _: Value, r: Value) -> Result<Value, Error> {
        Ok(r)
    }
    fn finalize_value(&self, _: &Node, v: Value) -> Result<Value, Error> {
        Ok(v)
    }
    fn has_default_value(&self, _: &Node) -> bool {
        false
    }
    fn get_default_value(&self, _: &Node) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn get_path(&self, _: &Node) -> Option<PhpString> {
        Some(PhpString::from(self.0))
    }
}

/// `[$expected, [$name, $parentPath?, $separator?]]`.
type PathRow = (
    &'static str,
    (&'static str, Option<&'static str>, Option<&'static str>),
);

fn provide_path() -> Vec<PathRow> {
    vec![
        ("root", ("root", None, None)),
        ("foo.bar.baz.bim", ("bim", Some("foo.bar.baz"), None)),
        ("foo", ("foo", None, Some("/"))),
        ("foo.bar/baz/bim", ("bim", Some("foo.bar/baz"), Some("/"))),
    ]
}

#[test]
fn testGetPathForChildNode() -> TestResult {
    for (expected, (name, parent_path, separator)) in provide_path() {
        // Upstream passes the separator only with a parent.
        let (parent, separator) = match parent_path {
            Some(path) => (
                Some(Node::custom(b"", None, b".", Arc::new(StubParent(path)))?),
                separator.unwrap_or(DEFAULT_PATH_SEPARATOR),
            ),
            None => (None, DEFAULT_PATH_SEPARATOR),
        };
        let node = Node::custom(
            name.as_bytes(),
            parent.as_ref(),
            separator.as_bytes(),
            Arc::new(Anonymous),
        )?;
        assert_eq!(node.get_path(), PhpString::from(expected));
    }
    Ok(())
}

/// `BaseNode::resetPlaceholders()` in a `finally` block.
struct ResetPlaceholders;

impl Drop for ResetPlaceholders {
    fn drop(&mut self) {
        reset_placeholders();
    }
}

/// `BaseNode::setPlaceholderResolver()` with a resolver that gives
/// `resolved` for `env_test_FOO` and the value itself for others.
fn resolve_foo_to(resolved: Result<Value, Error>) {
    set_placeholder_resolver(Some(Arc::new(move |value, _| {
        if value == Value::from("env_test_FOO") {
            resolved.clone()
        } else {
            Ok(value)
        }
    })));
}

#[test]
fn testEnvVarsAreInlined() -> TestResult {
    let tree = TreeBuilder::new("root")?
        .get_root_node()
        .children()
        .scalar_node("static")?
        .resolves_at_compile_time(true)
        .end()
        .scalar_node("dynamic")?
        .end()
        .end()
        .end()
        .build_tree()?;

    let _reset = ResetPlaceholders;
    set_placeholder_unique_prefix(b"env_test");
    resolve_foo_to(Ok(Value::from("resolved")));

    let normalized = tree.normalize(Value::Array(
        php_array!["static" => "env_test_FOO", "dynamic" => "env_test_FOO"],
    ))?;
    assert_eq!(
        Value::Array(php_array!["static" => "resolved", "dynamic" => "env_test_FOO"]),
        tree.finalize(normalized)?
    );
    Ok(())
}

/// The tree "root" with the scalar "static", resolved at compile time.
fn static_tree() -> Result<Node, Error> {
    TreeBuilder::new("root")?
        .get_root_node()
        .children()
        .scalar_node("static")?
        .resolves_at_compile_time(true)
        .end()
        .end()
        .end()
        .build_tree()
}

#[test]
fn testInlinedEnvVarsAreResolvedOnceConfigsAreMerged() -> TestResult {
    let tree = static_tree()?;

    let _reset = ResetPlaceholders;
    set_placeholder_unique_prefix(b"env_test");
    resolve_foo_to(Err(Error::new(Class::Runtime, "FOO is not defined.")));

    let config = Processor::new().process(
        &tree,
        &PhpArray::list([
            Value::Array(php_array!["static" => "env_test_FOO"]),
            Value::Array(php_array!["static" => "bar"]),
        ]),
    )?;
    assert_eq!(php_array!["static" => "bar"], config);
    Ok(())
}

#[test]
fn testInlinedEnvVarsAreNotValidatedAsPlaceholders() -> TestResult {
    let tree = TreeBuilder::new("root")?
        .get_root_node()
        .children()
        .enum_node("mode")?
        .values(vec![Value::from("fast"), Value::from("safe")])?
        .resolves_at_compile_time(true)
        .end()
        .end()
        .end()
        .build_tree()?;

    let _reset = ResetPlaceholders;
    set_placeholder(b"env_test_FOO", php_array!["string" => ""])?;

    let config = Value::Array(php_array!["mode" => "env_test_FOO"]);
    assert_eq!(config, tree.finalize(tree.normalize(config.clone())?)?);
    Ok(())
}

#[test]
fn testInlinedEnvVarsInsideAStringAreNotValidatedAsPlaceholders() -> TestResult {
    let tree = TreeBuilder::new("root")?
        .get_root_node()
        .children()
        .scalar_node("url")?
        .resolves_at_compile_time(true)
        .validate()
        .if_true_with(
            |v| !matches!(v, Value::String(s) if s.as_bytes().starts_with(b"http://localhost/")),
        )
        .then_invalid("Not a local URL.")
        .end()?
        .end()
        .end()
        .end()
        .build_tree()?;

    let _reset = ResetPlaceholders;
    set_placeholder(b"env_test_HOST", php_array!["string" => ""])?;

    let config = Value::Array(php_array!["url" => "http://env_test_HOST/api"]);
    assert_eq!(config, tree.finalize(tree.normalize(config.clone())?)?);
    Ok(())
}

#[test]
fn testInlinedEnvVarsCanBeArrays() -> TestResult {
    let tree = TreeBuilder::new("root")?
        .get_root_node()
        .children()
        .array_node("locales", None)?
        .resolves_at_compile_time(true)
        .scalar_prototype()?
        .end()
        .end()
        .end()
        .end()
        .build_tree()?;
    let locales = Value::Array(PhpArray::list([Value::from("en"), Value::from("fr")]));

    let _reset = ResetPlaceholders;
    set_placeholder_unique_prefix(b"env_test");
    resolve_foo_to(Ok(locales.clone()));

    assert_eq!(
        Value::Array(php_array!["locales" => locales]),
        tree.normalize(Value::Array(php_array!["locales" => "env_test_FOO"]))?
    );
    Ok(())
}

#[test]
fn testResetPlaceholdersDropsTheResolver() -> TestResult {
    let tree = static_tree()?;

    set_placeholder_unique_prefix(b"env_test");
    set_placeholder_resolver(Some(Arc::new(|_, _| Ok(Value::from("resolved")))));
    reset_placeholders();

    let config = Value::Array(php_array!["static" => "env_test_FOO"]);
    assert_eq!(config, tree.finalize(tree.normalize(config.clone())?)?);
    Ok(())
}
