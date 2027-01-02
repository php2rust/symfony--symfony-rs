//! ArrayNodeDefinitionTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's; provider rows are upstream's, written as
//! literals. `getField()` (`ReflectionProperty`) is `property()`, and
//! the `children` property `getChildNodeDefinitions()`. `assertEquals()`
//! of two definitions is `equals()`.
//!
//! Upstream: symfony/config Tests/Definition/Builder/ArrayNodeDefinitionTest.php
#![allow(
    clippy::items_after_statements,
    clippy::needless_pass_by_value,
    reason = "test code ports PHPUnit tests and helpers as they are"
)]

use common::{TestResult, expect_class, expect_exception};
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_config::definition::builder::{
    ArrayNodeDefinition, Builtin, ExprType, NodeDefinition, ScalarNodeDefinition, class,
};
use php2rs_rustfony_config::definition::prototyped_array_node;
use php2rs_rustfony_config::{Class, Error, Processor};

use crate::common;

fn child(node: &ArrayNodeDefinition, name: &str) -> Result<NodeDefinition, Error> {
    node.get_child_node_definitions()
        .into_iter()
        .find(|(k, _)| *k == Key::from(name))
        .map(|(_, d)| d)
        .ok_or_else(|| Error::new(Class::Error, format!("no child {name}")))
}

fn attribute(definition: &NodeDefinition, name: &str) -> Result<Value, Error> {
    Ok(definition
        .property("attributes")?
        .as_array()
        .and_then(|a| a.get(&Key::from(name)).cloned())
        .unwrap_or(Value::Null))
}

#[track_caller]
fn assert_equals(expected: Value, actual: Value) {
    assert!(
        phpunit_equals(&expected, &actual),
        "expected {expected:?}, got {actual:?}"
    );
}

fn array(value: PhpArray) -> Value {
    Value::Array(value)
}

#[test]
fn testAppendingSomeNode() -> TestResult {
    let parent = ArrayNodeDefinition::new("root");
    let child = ScalarNodeDefinition::new("child");

    parent
        .children()
        .scalar_node("foo")?
        .end()
        .scalar_node("bar")?
        .end()
        .end()
        .append(&child);

    let children = parent.get_child_node_definitions();
    assert_eq!(children.len(), 3);
    assert!(children.iter().any(|(_, d)| d.same(&child)));
    Ok(())
}

fn prototype_node_specific_call(node: &ArrayNodeDefinition, method: &str) -> Result<(), Error> {
    match method {
        "defaultValue" => node.default_value(array(PhpArray::new())).map(drop),
        "addDefaultChildrenIfNoneSet" => {
            node.add_default_children_if_none_set(Value::Null).map(drop)
        }
        "requiresAtLeastOneElement" => {
            node.requires_at_least_one_element();
            Ok(())
        }
        "cannotBeEmpty" => node.cannot_be_empty().map(drop),
        "useAttributeAsKey" => {
            node.use_attribute_as_key("foo", true);
            Ok(())
        }
        other => panic!("unknown method {other}"),
    }
}

#[test]
fn testPrototypeNodeSpecificOption() -> TestResult {
    for method in [
        "defaultValue",
        "addDefaultChildrenIfNoneSet",
        "requiresAtLeastOneElement",
        "cannotBeEmpty",
        "useAttributeAsKey",
    ] {
        let node = ArrayNodeDefinition::new("root");
        prototype_node_specific_call(&node, method)?;
        expect_class(node.get_node(false), Class::InvalidDefinition);
    }
    Ok(())
}

#[test]
fn testConcreteNodeSpecificOption() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.add_defaults_if_not_set().prototype("array")?;
    expect_class(node.get_node(false), Class::InvalidDefinition);
    Ok(())
}

#[test]
fn testPrototypeNodesCantHaveADefaultValueWhenUsingDefaultChildren() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.default_value(array(PhpArray::new()))?
        .add_default_children_if_none_set("foo")?
        .prototype("array")?;
    expect_class(node.get_node(false), Class::InvalidDefinition);
    Ok(())
}

#[test]
fn testPrototypedArrayNodeDefaultWhenUsingDefaultChildren() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.add_default_children_if_none_set(Value::Null)?
        .prototype("array")?;
    let tree = node.get_node(false)?;
    assert_equals(
        array(PhpArray::list([array(PhpArray::new())])),
        tree.get_default_value()?,
    );
    Ok(())
}

fn provide_prototyped_array_node_defaults() -> Vec<(Value, bool, bool, PhpArray)> {
    let empty = || array(PhpArray::new());
    vec![
        (Value::Null, true, false, PhpArray::list([empty()])),
        (
            Value::Int(2),
            true,
            false,
            PhpArray::list([empty(), empty()]),
        ),
        (
            Value::from("2"),
            false,
            true,
            php_array!["2" => PhpArray::new()],
        ),
        (
            Value::from("foo"),
            false,
            true,
            php_array!["foo" => PhpArray::new()],
        ),
        (
            array(PhpArray::list([Value::from("foo")])),
            false,
            true,
            php_array!["foo" => PhpArray::new()],
        ),
        (
            array(PhpArray::list([Value::from("foo"), Value::from("bar")])),
            false,
            true,
            php_array!["foo" => PhpArray::new(), "bar" => PhpArray::new()],
        ),
    ]
}

#[test]
fn testPrototypedArrayNodeDefault() -> TestResult {
    for (
        args,
        should_throw_when_using_attr_as_key,
        should_throw_when_not_using_attr_as_key,
        defaults,
    ) in provide_prototyped_array_node_defaults()
    {
        let node = ArrayNodeDefinition::new("root");
        node.add_default_children_if_none_set(args.clone())?
            .prototype("array")?;

        match node.get_node(false) {
            Ok(tree) => {
                assert!(!should_throw_when_not_using_attr_as_key);
                assert_equals(array(defaults.clone()), tree.get_default_value()?);
            }
            Err(e) if *e.class() == Class::InvalidDefinition => {
                assert!(should_throw_when_not_using_attr_as_key);
            }
            Err(e) => return Err(e.into()),
        }

        let node = ArrayNodeDefinition::new("root");
        node.use_attribute_as_key("attr", true)
            .add_default_children_if_none_set(args)?
            .prototype("array")?;

        match node.get_node(false) {
            Ok(tree) => {
                assert!(!should_throw_when_using_attr_as_key);
                assert_equals(array(defaults), tree.get_default_value()?);
            }
            Err(e) if *e.class() == Class::InvalidDefinition => {
                assert!(should_throw_when_using_attr_as_key);
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

#[test]
fn testNestedPrototypedArrayNodes() -> TestResult {
    let node_definition = ArrayNodeDefinition::new("root");
    node_definition
        .add_default_children_if_none_set(Value::Null)?
        .prototype("array")?
        .downcast::<class::Array>()
        .ok_or("not an ArrayNodeDefinition")?
        .prototype("array")?;
    let node = node_definition.get_node(false)?;

    assert!(node.is_instance_of(prototyped_array_node::CLASS));
    assert!(
        node.get_prototype()?
            .is_instance_of(prototyped_array_node::CLASS)
    );
    Ok(())
}

fn enableable_node() -> Result<ArrayNodeDefinition, Error> {
    let node = ArrayNodeDefinition::new("root");
    node.can_be_enabled(None)?
        .children()
        .scalar_node("foo")?
        .default_value(Value::from("bar"))?
        .end();
    Ok(node)
}

#[test]
fn testEnabledNodeDefaults() -> TestResult {
    let node = enableable_node()?;
    assert_equals(
        array(php_array!["enabled" => false, "foo" => "bar"]),
        node.get_node(false)?.get_default_value()?,
    );
    Ok(())
}

fn get_enableable_node_fixtures() -> Vec<(PhpArray, PhpArray, &'static str)> {
    vec![
        (
            php_array!["enabled" => true, "foo" => "bar"],
            PhpArray::list([Value::Bool(true)]),
            "true enables an enableable node",
        ),
        (
            php_array!["enabled" => true, "foo" => "bar"],
            PhpArray::list([Value::Null]),
            "null enables an enableable node",
        ),
        (
            php_array!["enabled" => true, "foo" => "bar"],
            PhpArray::list([array(php_array!["enabled" => true])]),
            "An enableable node can be enabled",
        ),
        (
            php_array!["enabled" => true, "foo" => "baz"],
            PhpArray::list([array(php_array!["foo" => "baz"])]),
            "any configuration enables an enableable node",
        ),
        (
            php_array!["enabled" => false, "foo" => "baz"],
            PhpArray::list([array(php_array!["foo" => "baz", "enabled" => false])]),
            "An enableable node can be disabled",
        ),
        (
            php_array!["enabled" => false, "foo" => "bar"],
            PhpArray::list([Value::Bool(false)]),
            "false disables an enableable node",
        ),
    ]
}

#[test]
fn testTrueEnableEnabledNode() -> TestResult {
    for (expected, config, message) in get_enableable_node_fixtures() {
        let processor = Processor::new();
        let node = enableable_node()?;
        let actual = processor.process(&node.get_node(false)?, &config)?;
        assert!(
            phpunit_equals(&array(expected), &array(actual)),
            "{message}"
        );
    }
    Ok(())
}

#[test]
fn testCanBeEnabledWithInfo() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.can_be_enabled(Some("Some info about disabling this node"))?;

    let child = child(&node, "enabled")?;
    assert_equals(
        Value::from("Some info about disabling this node"),
        attribute(&child, "info")?,
    );
    Ok(())
}

#[test]
fn testCanBeDisabled() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.can_be_disabled(None)?;

    assert!(node.property("addDefaults")?.identical(&Value::Bool(true)));
    assert_equals(
        array(php_array!["enabled" => false]),
        node.property("falseEquivalent")?,
    );
    assert_equals(
        array(php_array!["enabled" => true]),
        node.property("trueEquivalent")?,
    );
    assert_equals(
        array(php_array!["enabled" => true]),
        node.property("nullEquivalent")?,
    );

    let enabled_node = child(&node, "enabled")?;
    assert!(
        enabled_node
            .property("default")?
            .identical(&Value::Bool(true))
    );
    assert!(
        enabled_node
            .property("defaultValue")?
            .identical(&Value::Bool(true))
    );
    Ok(())
}

#[test]
fn testCanBeDisabledWithInfo() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.can_be_disabled(Some("Some info about disabling this node"))?;

    let child = child(&node, "enabled")?;
    assert_equals(
        Value::from("Some info about disabling this node"),
        attribute(&child, "info")?,
    );
    Ok(())
}

#[test]
fn testIgnoreExtraKeys() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(
        node.property("ignoreExtraKeys")?
            .identical(&Value::Bool(false))
    );

    let result = node.ignore_extra_keys(true);

    assert!(node.equals(&result));
    assert!(
        node.property("ignoreExtraKeys")?
            .identical(&Value::Bool(true))
    );
    Ok(())
}

#[test]
fn testNormalizeKeys() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(
        node.property("normalizeKeys")?
            .identical(&Value::Bool(true))
    );

    let result = node.normalize_keys(false);

    assert!(node.equals(&result));
    assert!(
        node.property("normalizeKeys")?
            .identical(&Value::Bool(false))
    );
    Ok(())
}

#[test]
fn testUnsetChild() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.children()
        .scalar_node("value")?
        .before_normalization()
        .if_true_with(|value| !php2rs_rustfony_config::php::truthy(value))
        .then_unset()
        .end()?
        .end()
        .end();

    assert!(
        array(PhpArray::new()).identical(
            &node
                .get_node(false)?
                .normalize(array(php_array!["value" => Value::Null]))?
        )
    );
    Ok(())
}

#[test]
fn testPrototypeVariable() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(
        node.prototype("variable")?
            .equals(&node.variable_prototype()?)
    );
    Ok(())
}

#[test]
fn testPrototypeScalar() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(node.prototype("scalar")?.equals(&node.scalar_prototype()?));
    Ok(())
}

#[test]
fn testPrototypeBoolean() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(
        node.prototype("boolean")?
            .equals(&node.boolean_prototype()?)
    );
    Ok(())
}

#[test]
fn testPrototypeString() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(node.prototype("string")?.equals(&node.string_prototype()?));
    Ok(())
}

#[test]
fn testPrototypeInteger() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(
        node.prototype("integer")?
            .equals(&node.integer_prototype()?)
    );
    Ok(())
}

#[test]
fn testPrototypeFloat() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(node.prototype("float")?.equals(&node.float_prototype()?));
    Ok(())
}

#[test]
fn testPrototypeArray() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(node.prototype("array")?.equals(&node.array_prototype()?));
    Ok(())
}

#[test]
fn testPrototypeEnum() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    assert!(node.prototype("enum")?.equals(&node.enum_prototype()?));
    Ok(())
}

#[test]
fn testPrototypedArrayAllowsNullDefault() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.default_value(Value::Null)?.prototype("array")?;

    let tree = node.get_node(false)?;
    assert!(tree.get_default_value()?.is_null());
    Ok(())
}

#[test]
fn testPrototypedArrayRejectsNonArrayDefaultValue() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.default_value(Value::from("not-an-array"))?
        .prototype("array")?;

    expect_exception(
        node.get_node(false),
        Class::InvalidArgument,
        "the default value of an array node has to be an array or null",
    );
    Ok(())
}

type Builder = fn(&ArrayNodeDefinition) -> Result<ArrayNodeDefinition, Error>;

fn provide_enabled_state_after_merging() -> Vec<(&'static str, PhpArray, PhpArray, Builder)> {
    let enabled: Builder = |node| node.can_be_enabled(None);
    let disabled: Builder = |node| node.can_be_disabled(None);
    vec![
        (
            "canBeEnabled keeps explicit true",
            php_array!["enabled" => true],
            php_array!["enabled" => true, "foo" => "baz"],
            enabled,
        ),
        (
            "canBeDisabled keeps explicit false",
            php_array!["enabled" => false],
            php_array!["enabled" => false, "foo" => "baz"],
            disabled,
        ),
        (
            "canBeDisabled keeps explicit true",
            php_array!["enabled" => true],
            php_array!["enabled" => true, "foo" => "baz"],
            disabled,
        ),
    ]
}

#[test]
fn testEnabledStateIsPreservedAcrossMergedConfigs() -> TestResult {
    for (name, first_config, expected, builder) in provide_enabled_state_after_merging() {
        let processor = Processor::new();
        let node = ArrayNodeDefinition::new("root");
        builder(&node)?
            .children()
            .scalar_node("foo")?
            .default_value(Value::from("bar"))?
            .end()
            .end();

        let actual = processor.process(
            &node.get_node(false)?,
            &PhpArray::list([array(first_config), array(php_array!["foo" => "baz"])]),
        )?;
        assert!(array(expected).identical(&array(actual)), "{name}");
    }
    Ok(())
}

#[test]
fn testRequiresAtLeastOneElement() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.requires_at_least_one_element().integer_prototype()?;

    node.get_node(false)?
        .finalize(array(PhpArray::list([Value::Int(1)])))?;
    Ok(())
}

#[test]
fn testCannotBeEmpty() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.cannot_be_empty()?.integer_prototype()?;

    expect_exception(
        node.get_node(false)?.finalize(array(PhpArray::new())),
        Class::InvalidConfiguration,
        "The path \"root\" should have at least 1 element(s) defined.",
    );
    Ok(())
}

#[test]
fn testSetDeprecated() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.children()
        .array_node("foo", None)?
        .set_deprecated(
            "vendor/package",
            "1.1",
            "The \"%path%\" node is deprecated.",
        )
        .end()
        .end();
    let deprecated_node = node
        .get_node(false)?
        .get_children()?
        .into_iter()
        .find(|(k, _)| *k == Key::from("foo"))
        .map(|(_, n)| n)
        .ok_or("no foo")?;

    assert!(deprecated_node.is_deprecated());
    let deprecation = deprecated_node
        .get_deprecation(&deprecated_node.get_name(), &deprecated_node.get_path())?;
    assert_eq!(deprecation.message, b"The \"root.foo\" node is deprecated.");
    assert_eq!(deprecation.package, b"vendor/package");
    assert_eq!(deprecation.version, b"1.1");
    Ok(())
}

#[test]
fn testCannotBeEmptyOnConcreteNode() -> TestResult {
    let node = ArrayNodeDefinition::new("root");
    node.cannot_be_empty()?;

    expect_exception(
        node.get_node(false)
            .and_then(|n| n.finalize(array(PhpArray::new()))),
        Class::InvalidDefinition,
        "->cannotBeEmpty() is not applicable to concrete nodes at path \"root\"",
    );
    Ok(())
}

#[test]
fn testFindShouldThrowExceptionIfNodeDoesNotExistInRootNode() -> TestResult {
    let root_node = ArrayNodeDefinition::new("root");
    root_node
        .children()
        .array_node("social_media_channels", None)?
        .end()
        .end();

    expect_exception(
        root_node.find("child"),
        Class::Runtime,
        "Node with name \"child\" does not exist in the current node \"root\".",
    );
    Ok(())
}

#[track_caller]
fn assert_node(expected_name: &str, expected_type: Builtin, actual_node: &NodeDefinition) {
    assert!(actual_node.is_instance_of(expected_type.class()));
    assert_eq!(
        actual_node.name().as_deref(),
        Some(expected_name.as_bytes())
    );
}

#[test]
fn testFindShouldHandleComplexConfigurationProperly() -> TestResult {
    let root_node = ArrayNodeDefinition::new("root");
    let mailer_node = ArrayNodeDefinition::new("mailer");
    mailer_node
        .children()
        .boolean_node("enable")?
        .end()
        .array_node("transports", None)?
        .end()
        .end();
    root_node
        .children()
        .array_node("social_media_channels", None)?
        .children()
        .boolean_node("enable")?
        .end()
        .array_node("twitter", None)?
        .end()
        .array_node("facebook", None)?
        .end()
        .array_node("instagram", None)?
        .children()
        .boolean_node("enable")?
        .end()
        .array_node("accounts", None)?
        .end()
        .end()
        .end()
        .end()
        .append(&mailer_node)
        .end();

    use Builtin::{Array, Boolean};
    assert_node(
        "social_media_channels",
        Array,
        &root_node.find("social_media_channels")?,
    );
    assert_node(
        "enable",
        Boolean,
        &root_node.find("social_media_channels.enable")?,
    );
    assert_node(
        "twitter",
        Array,
        &root_node.find("social_media_channels.twitter")?,
    );
    assert_node(
        "facebook",
        Array,
        &root_node.find("social_media_channels.facebook")?,
    );
    assert_node(
        "instagram",
        Array,
        &root_node.find("social_media_channels.instagram")?,
    );
    assert_node(
        "enable",
        Boolean,
        &root_node.find("social_media_channels.instagram.enable")?,
    );
    assert_node(
        "accounts",
        Array,
        &root_node.find("social_media_channels.instagram.accounts")?,
    );

    assert_node("enable", Boolean, &mailer_node.find("enable")?);
    assert_node("transports", Array, &mailer_node.find("transports")?);
    Ok(())
}

#[test]
fn testFindShouldWorkProperlyForNonDefaultPathSeparator() -> TestResult {
    let root_node = ArrayNodeDefinition::new("root");
    root_node
        .set_path_separator(".|")
        .children()
        .array_node("mailer.configuration", None)?
        .children()
        .boolean_node("enable")?
        .end()
        .array_node("transports", None)?
        .end()
        .end()
        .end();

    use Builtin::{Array, Boolean};
    assert_node(
        "mailer.configuration",
        Array,
        &root_node.find("mailer.configuration")?,
    );
    assert_node(
        "enable",
        Boolean,
        &root_node.find("mailer.configuration.|enable")?,
    );
    assert_node(
        "transports",
        Array,
        &root_node.find("mailer.configuration.|transports")?,
    );
    Ok(())
}

#[test]
fn testPrototypedArrayWithNullDefaultAcceptsNull() -> TestResult {
    let list = |items: Value| Value::Array(php_array!["list" => items]);
    let a = || Value::Array(PhpArray::list([Value::from("a")]));
    for (name, configs, expected) in [
        ("unset", vec![Value::Array(PhpArray::new())], Value::Null),
        ("null", vec![list(Value::Null)], Value::Null),
        (
            "list then null",
            vec![list(a()), list(Value::Null)],
            Value::Null,
        ),
        ("null then list", vec![list(Value::Null), list(a())], a()),
    ] {
        let node = ArrayNodeDefinition::new("root");
        node.children()
            .array_node("list", None)?
            .default_null()?
            .string_prototype()?;

        let processed =
            Processor::new().process(&node.get_node(false)?, &PhpArray::list(configs))?;
        assert!(list(expected).identical(&Value::Array(processed)), "{name}");
    }
    Ok(())
}

fn normalize_null(node: &ArrayNodeDefinition) -> Result<Value, Error> {
    node.scalar_prototype()?;
    node.get_node(false)?.normalize(Value::Null)
}

#[test]
fn testTreatNullLikeIsNotOverriddenByTheDefault() -> TestResult {
    let bar = || Value::Array(PhpArray::list([Value::from("bar")]));
    let baz = Value::Array(PhpArray::list([Value::from("baz")]));

    let node = ArrayNodeDefinition::new("root");
    node.treat_null_like(bar()).default_value(baz)?;
    assert!(bar().identical(&normalize_null(&node)?));

    let node = ArrayNodeDefinition::new("root");
    node.treat_null_like(bar()).default_null()?;
    assert!(bar().identical(&normalize_null(&node)?));

    let node = ArrayNodeDefinition::new("root");
    node.default_null()?.treat_null_like(bar());
    assert!(bar().identical(&normalize_null(&node)?));
    Ok(())
}

#[test]
fn testNullIsNormalizedToAnEmptyArrayWhenTheDefaultIsChangedFromNull() -> TestResult {
    let baz = Value::Array(PhpArray::list([Value::from("baz")]));
    let node = ArrayNodeDefinition::new("root");
    node.default_null()?.default_value(baz)?;
    assert!(Value::Array(PhpArray::new()).identical(&normalize_null(&node)?));
    Ok(())
}

/// `(new Processor())->process($node->getNode(), [$config])`.
fn process(node: &ArrayNodeDefinition, config: PhpArray) -> Result<PhpArray, Error> {
    Processor::new().process(&node.get_node(false)?, &PhpArray::list([array(config)]))
}

fn list(items: &[&str]) -> Value {
    array(PhpArray::list(items.iter().map(|i| Value::from(*i))))
}

#[test]
fn testAcceptAndWrapArraysIntoAChild() -> TestResult {
    for (name, config, expected) in provide_arrays_wrapped_into_a_child() {
        let node = ArrayNodeDefinition::new("root")
            .can_be_disabled(None)?
            .accept_and_wrap(&[ExprType::Array], Some(b"items"))?
            .children()
            .array_node("options", Some("option"))?
            .scalar_prototype()?
            .end()
            .end()
            .array_node("items", Some("item"))?
            .use_attribute_as_key("name", true)
            .scalar_prototype()?
            .end()
            .end()
            .end();

        let actual = process(&node, config)?;
        assert!(
            phpunit_equals(&array(expected), &array(actual.clone())),
            "{name}: {actual:?}"
        );
    }
    Ok(())
}

fn provide_arrays_wrapped_into_a_child() -> Vec<(&'static str, PhpArray, PhpArray)> {
    let config = |enabled: bool, options: Value, items: PhpArray| php_array!["enabled" => enabled, "options" => options, "items" => array(items)];
    let item = || php_array!["foo" => "a"];
    vec![
        (
            "the entries go into the child",
            php_array!["foo" => "a", "bar" => "b"],
            config(true, list(&[]), php_array!["foo" => "a", "bar" => "b"]),
        ),
        (
            "the other children stay",
            php_array!["enabled" => false, "options" => list(&["x"]), "foo" => "a"],
            config(false, list(&["x"]), item()),
        ),
        (
            "the singular of another child stays",
            php_array!["option" => "x", "foo" => "a"],
            config(true, list(&["x"]), item()),
        ),
        (
            "an array setting the child is not wrapped",
            php_array!["items" => array(item()), "options" => list(&["x"])],
            config(true, list(&["x"]), item()),
        ),
        (
            "an array setting the singular of the child is not wrapped",
            php_array!["item" => array(PhpArray::list([array(
                php_array!["name" => "foo", "value" => "a"],
            )]))],
            config(true, list(&[]), item()),
        ),
    ]
}

#[test]
fn testAcceptAndWrapArraysRequiresTheChildToWrapThemInto() {
    expect_exception(
        ArrayNodeDefinition::new("root")
            .accept_and_wrap(&[ExprType::Array], None)
            .map(|_| ()),
        Class::InvalidArgument,
        "Wrapping arrays requires the name of the child to wrap them into.",
    );
}

/// `$node->getNode()` throws an `InvalidDefinitionException`.
#[track_caller]
fn expect_invalid_definition(node: &ArrayNodeDefinition, message: &str) {
    expect_exception(
        node.get_node(false).map(|_| ()),
        Class::InvalidDefinition,
        message,
    );
}

#[test]
fn testAcceptAndWrapArraysIntoAMissingChild() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .accept_and_wrap(&[ExprType::Array], Some(b"items"))?
        .children()
        .scalar_node("item")?
        .end()
        .end();

    expect_invalid_definition(
        &node,
        "->acceptAndWrap() cannot wrap arrays into \"items\" as it is not a child of the node at path \"root\".",
    );
    Ok(())
}

#[test]
fn testAcceptAndWrapMapsIntoTheItemsOfAList() -> TestResult {
    for (name, config, expected) in provide_maps_wrapped_into_the_items_of_a_list() {
        let node = ArrayNodeDefinition::new("root")
            .accept_and_wrap(&[ExprType::Array], Some(b"name"))?
            .array_prototype()?
            .children()
            .scalar_node("name")?
            .is_required()?
            .end()
            .scalar_node("label")?
            .end()
            .end()
            .end();

        let actual = process(&node, config)?;
        assert!(
            phpunit_equals(&array(expected), &array(actual.clone())),
            "{name}: {actual:?}"
        );
    }
    Ok(())
}

fn provide_maps_wrapped_into_the_items_of_a_list() -> Vec<(&'static str, PhpArray, PhpArray)> {
    let items = || {
        PhpArray::list([
            array(php_array!["name" => "foo"]),
            array(php_array!["name" => "foo", "label" => "Foo"]),
        ])
    };
    vec![
        (
            "the keys of a map go into the items",
            php_array![
                "foo" => array(php_array!["label" => "Foo"]),
                "bar" => array(PhpArray::new()),
            ],
            php_array![
                "foo" => array(php_array!["name" => "foo", "label" => "Foo"]),
                "bar" => array(php_array!["name" => "bar"]),
            ],
        ),
        (
            "an item setting the child keeps it",
            php_array!["foo" => array(php_array!["name" => "bar"])],
            php_array!["foo" => array(php_array!["name" => "bar"])],
        ),
        ("a list is not changed", items(), items()),
    ]
}

#[test]
fn testAcceptAndWrapArraysIntoAMissingChildOfTheItemsOfAList() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .accept_and_wrap(&[ExprType::Array], Some(b"name"))?
        .array_prototype()?
        .children()
        .scalar_node("label")?
        .end()
        .end()
        .end();

    expect_invalid_definition(
        &node,
        "->acceptAndWrap() cannot wrap arrays into \"name\" as it is not a child of the items of the node at path \"root\".",
    );
    Ok(())
}

#[test]
fn testAcceptAndWrapArraysIsNotApplicableToMaps() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .accept_and_wrap(&[ExprType::Array], Some(b"items"))?
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end();

    expect_invalid_definition(
        &node,
        "->acceptAndWrap() cannot wrap arrays into a prototype node that uses ->useAttributeAsKey() at path \"root\".",
    );
    Ok(())
}

/// `$node->getNode()->getNormalizedTypes()`.
fn normalized_types(node: &ArrayNodeDefinition) -> Result<Vec<String>, Error> {
    Ok(node
        .get_node(false)?
        .get_normalized_types()
        .iter()
        .map(|t| String::from_utf8_lossy(t.as_bytes()).into_owned())
        .collect())
}

#[test]
fn testAcceptAndWrapArraysKeepsTheTypesDeclaredByTheClosures() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .accept_and_wrap(&[ExprType::Array], Some(b"name"))?
        .before_normalization()
        .if_string()
        .then(|v| Ok(array(PhpArray::list([array(php_array!["name" => v])]))))
        .end()?
        .array_prototype()?
        .children()
        .scalar_node("name")?
        .end()
        .end()
        .end();

    assert_eq!(vec!["string", "array"], normalized_types(&node)?);
    Ok(())
}

#[test]
fn testAcceptAndWrapDoesNotHideTheClosuresThatAcceptAnyValue() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_null()
        .then(|_| Ok(list(&["null"])))
        .end()?
        .before_normalization()
        .if_true_with(
            |v| matches!(v, Value::Array(a) if a.get(&Key::from("id")).is_some_and(|id| !id.is_null())),
        )
        .then(|v| Ok(array(PhpArray::list([v]))))
        .end()?
        .variable_prototype()?
        .end();

    assert_eq!(vec!["string", "any", "array"], normalized_types(&node)?);
    Ok(())
}

/// `createElementsAtParentLevelNode()`.
fn create_elements_at_parent_level_node() -> Result<ArrayNodeDefinition, Error> {
    Ok(ArrayNodeDefinition::new("stores")
        .use_attribute_as_key("name", true)
        .accept_elements_at_parent_level()
        .array_prototype()?
        .children()
        .scalar_node("host")?
        .end()
        .end()
        .end())
}

/// The node "root" whose closure rewrites the elements of its children,
/// with the scalar `name` when it is given.
fn root_with_closure(name: Option<&str>) -> Result<ArrayNodeDefinition, Error> {
    let root = ArrayNodeDefinition::new("root")
        .before_normalization()
        .if_array()
        .then(Ok)
        .end()?;
    if let Some(name) = name {
        root.children().scalar_node(name)?.end();
    }
    Ok(root)
}

#[test]
fn testAcceptElementsAtParentLevel() -> TestResult {
    let node = root_with_closure(Some("name"))?.append(&create_elements_at_parent_level_node()?);

    let children = node.get_node(false)?.get_children()?;
    let (_, stores) = children
        .iter()
        .find(|(name, _)| *name == Key::from("stores"))
        .ok_or("no stores")?;

    assert!(stores.is_instance_of(prototyped_array_node::CLASS));
    assert_eq!(
        Value::Bool(true),
        stores.get_attribute(b"elements_at_parent_level", Value::Null)
    );
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelRequiresANormalizationClosureOnTheParent() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .children()
        .scalar_node("name")?
        .end()
        .end()
        .append(&create_elements_at_parent_level_node()?);

    expect_invalid_definition(
        &node,
        "The node \"root\" accepts the elements of \"stores\" at its level but has no beforeNormalization() closure to rewrite them.",
    );
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelRejectsAKeyDeclaredByTheParentAndTheElements() -> TestResult {
    let node = root_with_closure(Some("host"))?.append(&create_elements_at_parent_level_node()?);

    expect_invalid_definition(
        &node,
        "The node \"root\" and the elements of \"stores\" both declare the key(s) \"host\", so they cannot be told apart when they are given at the level of the node.",
    );
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelRejectsAKeyDeclaredByTheParentAndTheSingularOfTheElements()
-> TestResult {
    let stores = ArrayNodeDefinition::new("stores")
        .use_attribute_as_key("name", true)
        .accept_elements_at_parent_level()
        .array_prototype()?
        .fix_xml_config("address", None)
        .children()
        .scalar_node("addresses")?
        .end()
        .end()
        .end();
    let node = root_with_closure(Some("address"))?.append(&stores);

    expect_invalid_definition(
        &node,
        "The node \"root\" and the elements of \"stores\" both declare the key(s) \"address\", so they cannot be told apart when they are given at the level of the node.",
    );
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelIsNotApplicableToConcreteNodes() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .accept_elements_at_parent_level()
        .children()
        .scalar_node("name")?
        .end()
        .end();

    expect_invalid_definition(
        &node,
        "->acceptElementsAtParentLevel() is not applicable to concrete nodes at path \"root\".",
    );
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelRequiresAnArrayPrototypeWithChildren() -> TestResult {
    let root = || {
        ArrayNodeDefinition::new("root")
            .accept_elements_at_parent_level()
            .use_attribute_as_key("name", true)
    };
    for node in [
        // a scalar prototype
        root().scalar_prototype()?.end(),
        // a prototyped array prototype
        root().array_prototype()?.scalar_prototype()?.end().end(),
        // an array prototype without children
        root().array_prototype()?.end(),
    ] {
        expect_invalid_definition(
            &node,
            "->acceptElementsAtParentLevel() requires the prototype of the node at path \"root\" to be an array with children.",
        );
    }
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelRejectsSeveralChildrenOfTheSameNode() -> TestResult {
    let caches = ArrayNodeDefinition::new("caches")
        .accept_elements_at_parent_level()
        .array_prototype()?
        .children()
        .integer_node("ttl")?
        .end()
        .end()
        .end();
    let node = root_with_closure(None)?
        .append(&create_elements_at_parent_level_node()?)
        .append(&caches);

    expect_invalid_definition(
        &node,
        "Only one child of the node \"root\" can declare ->acceptElementsAtParentLevel(), found \"stores\", \"caches\".",
    );
    Ok(())
}

#[test]
fn testAcceptElementsAtParentLevelCannotBeCombinedWithWrappingArrays() -> TestResult {
    let node = root_with_closure(None)?
        .accept_and_wrap(&[ExprType::Array], Some(b"options"))?
        .children()
        .array_node("options", None)?
        .children()
        .scalar_node("timeout")?
        .end()
        .end()
        .end()
        .end()
        .append(&create_elements_at_parent_level_node()?);

    expect_invalid_definition(
        &node,
        "The node \"root\" cannot both wrap arrays into \"options\" with ->acceptAndWrap() and accept the elements of \"stores\" at its level.",
    );
    Ok(())
}
