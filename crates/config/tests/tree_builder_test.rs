//! TreeBuilderTest.php at symfony/config v8.2.3. Names and assertions
//! are PHPUnit's; `assertInstanceOf()` is `is_instance_of()`.
//!
//! Upstream: symfony/config Tests/Definition/Builder/TreeBuilderTest.php

use common::builder::{
    BAR_NODE, BAR_NODE_DEFINITION, CUSTOM_NODE_BUILDER, VARIABLE_NODE_DEFINITION, bar_node,
    custom_node_builder,
};
use common::{TestResult, expect_exception};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_config::definition::base_node::BASE_NODE;
use php2rs_rustfony_config::definition::builder::{Builtin, TreeBuilder};
use php2rs_rustfony_config::definition::{ConfigurationInterface, Processor, boolean_node};
use php2rs_rustfony_config::{Class, Node};

use crate::common;

fn child(children: &[(Key, Node)], name: &str) -> Node {
    children
        .iter()
        .find(|(k, _)| *k == Key::from(name))
        .map_or_else(|| panic!("no child {name}"), |(_, n)| n.clone())
}

fn has_key(children: &[(Key, Node)], name: &str) -> bool {
    children.iter().any(|(k, _)| *k == Key::from(name))
}

#[test]
fn testUsingACustomNodeBuilder() -> TestResult {
    let builder = TreeBuilder::with_builder("custom", custom_node_builder())?;

    let node_builder = builder.get_root_node().children();
    assert!(node_builder.is_instance_of(CUSTOM_NODE_BUILDER));

    let node_builder = node_builder.array_node("deeper", None)?.children();
    assert!(node_builder.is_instance_of(CUSTOM_NODE_BUILDER));
    Ok(())
}

#[test]
fn testOverrideABuiltInNodeType() -> TestResult {
    let builder = TreeBuilder::with_builder("override", custom_node_builder())?;
    let definition = builder
        .get_root_node()
        .children()
        .variable_node("variable")?;
    assert!(definition.is_instance_of(VARIABLE_NODE_DEFINITION));
    Ok(())
}

#[test]
fn testAddANodeType() -> TestResult {
    let builder = TreeBuilder::with_builder("override", custom_node_builder())?;
    let definition = bar_node(&builder.get_root_node().children(), "variable")?;
    assert!(definition.is_instance_of(BAR_NODE_DEFINITION));
    Ok(())
}

#[test]
fn testCreateABuiltInNodeTypeWithACustomNodeBuilder() -> TestResult {
    let builder = TreeBuilder::with_builder("builtin", custom_node_builder())?;
    let definition = builder.get_root_node().children().boolean_node("boolean")?;
    assert!(definition.is_instance_of(Builtin::Boolean.class()));
    Ok(())
}

#[test]
fn testPrototypedArrayNodeUseTheCustomNodeBuilder() -> TestResult {
    let builder = TreeBuilder::with_builder("override", custom_node_builder())?;
    let root = builder.get_root_node();
    root.prototype("bar")?.end();
    assert!(
        root.get_node(true)?
            .get_prototype()?
            .is_instance_of(BAR_NODE)
    );
    Ok(())
}

#[test]
fn testAnExtendedNodeBuilderGetsPropagatedToTheChildren() -> TestResult {
    let builder = TreeBuilder::new("propagation")?;
    builder
        .get_root_node()
        .children()
        .set_node_class(
            "extended",
            "Symfony\\Component\\Config\\Definition\\Builder\\BooleanNodeDefinition",
        )
        .node("foo", "extended")?
        .end()
        .array_node("child", None)?
        .children()
        .node("foo", "extended")?
        .end()
        .end()
        .end()
        .end();

    let node = builder.build_tree()?;
    let children = node.get_children()?;
    assert!(child(&children, "foo").is_instance_of(boolean_node::CLASS));
    let child_children = child(&children, "child").get_children()?;
    assert!(child(&child_children, "foo").is_instance_of(boolean_node::CLASS));
    Ok(())
}

#[test]
fn testDefinitionInfoGetsTransferredToNode() -> TestResult {
    let builder = TreeBuilder::new("test")?;
    builder
        .get_root_node()
        .info("root info")
        .children()
        .node("child", "variable")?
        .info("child info")
        .default_value(Value::from("default"))?
        .end()
        .end();

    let tree = builder.build_tree()?;
    let children = tree.get_children()?;
    assert_eq!(tree.get_info().as_deref(), Some(&b"root info"[..]));
    assert_eq!(
        child(&children, "child").get_info().as_deref(),
        Some(&b"child info"[..])
    );
    Ok(())
}

#[test]
fn testDefinitionExampleGetsTransferredToNode() -> TestResult {
    let builder = TreeBuilder::new("test")?;
    builder
        .get_root_node()
        .example(php_array!["key" => "value"])?
        .children()
        .node("child", "variable")?
        .info("child info")
        .default_value(Value::from("default"))?
        .example("example")?
        .end()
        .end();

    let tree = builder.build_tree()?;
    let children = tree.get_children()?;
    assert!(matches!(tree.get_example(), Value::Array(_)));
    assert_eq!(
        child(&children, "child").get_example(),
        Value::from("example")
    );
    Ok(())
}

fn propagation_tree() -> Result<TreeBuilder, php2rs_rustfony_config::Error> {
    let builder = TreeBuilder::new("propagation")?;
    builder
        .get_root_node()
        .children()
        .node("foo", "variable")?
        .end()
        .array_node("child", None)?
        .children()
        .node("foo", "variable")?
        .end()
        .end()
        .end()
        .end();
    Ok(builder)
}

#[test]
fn testDefaultPathSeparatorIsDot() -> TestResult {
    let builder = propagation_tree()?;
    let node = builder.build_tree()?;
    let children = node.get_children()?;

    assert!(has_key(&children, "foo"));
    assert!(child(&children, "foo").is_instance_of(BASE_NODE));
    assert_eq!(&*child(&children, "foo").get_path(), b"propagation.foo");

    assert!(has_key(&children, "child"));
    let child_children = child(&children, "child").get_children()?;
    assert!(has_key(&child_children, "foo"));
    assert!(child(&child_children, "foo").is_instance_of(BASE_NODE));
    assert_eq!(
        &*child(&child_children, "foo").get_path(),
        b"propagation.child.foo"
    );
    Ok(())
}

#[test]
fn testPathSeparatorIsPropagatedToChildren() -> TestResult {
    let builder = propagation_tree()?;
    builder.set_path_separator("/");
    let node = builder.build_tree()?;
    let children = node.get_children()?;

    assert!(has_key(&children, "foo"));
    assert!(child(&children, "foo").is_instance_of(BASE_NODE));
    assert_eq!(&*child(&children, "foo").get_path(), b"propagation/foo");

    assert!(has_key(&children, "child"));
    let child_children = child(&children, "child").get_children()?;
    assert!(has_key(&child_children, "foo"));
    assert!(child(&child_children, "foo").is_instance_of(BASE_NODE));
    assert_eq!(
        &*child(&child_children, "foo").get_path(),
        b"propagation/child/foo"
    );
    Ok(())
}

/// A configuration whose tree has a ring of each kind (child, prototype)
/// and a closure that holds `seen`.
struct Seen(std::sync::Arc<()>);

impl ConfigurationInterface for Seen {
    fn get_config_tree_builder(
        &self,
    ) -> Result<TreeBuilder, php2rs_rustfony_config::definition::Error> {
        let builder = TreeBuilder::new("root")?;
        let seen = self.0.clone();
        builder
            .get_root_node()
            .children()
            .array_node("list", None)?
            .scalar_prototype()?
            .validate()
            .always_then(move |value| {
                let _ = &seen;
                Ok(value)
            });
        Ok(builder)
    }
}

/// PHP's cycle collector frees a tree whose configuration does not keep
/// it, with what its closures hold (the port's own test).
#[test]
fn a_processed_tree_is_freed() -> TestResult {
    let configuration = Seen(std::sync::Arc::new(()));
    let config = php_array!["list" => PhpArray::list([Value::from("a")])];
    let processed = Processor::new().process_configuration(
        &configuration,
        &PhpArray::list([Value::Array(config.clone())]),
    )?;
    assert_eq!(processed, config);
    assert_eq!(1, std::sync::Arc::strong_count(&configuration.0));
    Ok(())
}

/// The attribute `alias_of` of the child "alias".
fn alias_of(tree: &Node) -> Result<Value, php2rs_rustfony_config::Error> {
    Ok(child(&tree.get_children()?, "alias").get_attribute(b"alias_of", Value::Null))
}

#[test]
fn testAliasesCanBeDeclaredOnTheDirectChildrenOfTheRootNode() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    builder
        .get_root_node()
        .children()
        .variable_node("alias")?
        .alias_of("target")
        .end()
        .end();

    assert_eq!(Value::from("target"), alias_of(&builder.build_tree()?)?);
    Ok(())
}

#[test]
fn testAliasesCannotBeDeclaredOnNodesThatCannotHoldAnArray() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    builder
        .get_root_node()
        .children()
        .boolean_node("alias")?
        .alias_of("target")
        .end()
        .end();

    expect_exception(
        builder.build_tree().map(|_| ()),
        Class::InvalidDefinition,
        "The value of a node declaring an \"alias_of\" attribute is forwarded as the configuration of the aliased extension, so the node must accept arrays, but \"root.alias\" does not.",
    );
    Ok(())
}

#[test]
fn testAliasesCanBeDeclaredOnArrayNodes() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    builder
        .get_root_node()
        .children()
        .array_node("alias", None)?
        .alias_of("target")
        .end()
        .end();

    assert_eq!(Value::from("target"), alias_of(&builder.build_tree()?)?);
    Ok(())
}

#[test]
fn testAliasesCannotBeDeclaredOnTheRootNode() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    let _ = builder.get_root_node().alias_of("target");

    expect_exception(
        builder.build_tree().map(|_| ()),
        Class::InvalidDefinition,
        "Only the direct children of a root node can declare an \"alias_of\" attribute, but \"root\" does.",
    );
    Ok(())
}

#[test]
fn testAliasesCannotBeDeclaredOnNestedNodes() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    builder
        .get_root_node()
        .children()
        .array_node("nested", None)?
        .children()
        .variable_node("alias")?
        .alias_of("target")
        .end()
        .end()
        .end()
        .end();

    expect_exception(
        builder.build_tree().map(|_| ()),
        Class::InvalidDefinition,
        "Only the direct children of a root node can declare an \"alias_of\" attribute, but \"root.nested.alias\" does.",
    );
    Ok(())
}

#[test]
fn testAliasesCannotBeDeclaredOnPrototypes() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    builder
        .get_root_node()
        .children()
        .array_node("nested", None)?
        .prototype("variable")?
        .alias_of("target")
        .end()
        .end()
        .end();

    expect_exception(
        builder.build_tree().map(|_| ()),
        Class::InvalidDefinition,
        "Only the direct children of a root node can declare an \"alias_of\" attribute, but \"root.nested[]\" does.",
    );
    Ok(())
}

#[test]
fn testRebuildTreePreservesNormalizedTypes() -> TestResult {
    let builder = TreeBuilder::new("root")?;
    let foo = |v: Value| Value::Array(php_array!["foo" => v]);

    builder
        .get_root_node()
        .before_normalization()
        .if_string()
        .then(move |v| Ok(foo(v)))
        .end()?
        .children()
        .scalar_node("foo")?
        .end()
        .end();

    let first = builder.build_tree()?;
    assert_eq!(
        vec![PhpString::from("string"), PhpString::from("array")],
        first.get_normalized_types()
    );

    builder.set_path_separator("/");
    let second = builder.build_tree()?;

    assert_eq!(
        vec![PhpString::from("string"), PhpString::from("array")],
        second.get_normalized_types()
    );
    assert_eq!(foo("bar".into()), second.normalize("bar".into())?);
    Ok(())
}
