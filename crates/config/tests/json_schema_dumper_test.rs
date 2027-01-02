//! JsonSchemaDumperTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's. The nodes of the data providers are built
//! here; the schemas the providers expect are upstream's own arrays, in
//! `data/json_schema_dumper.json` with the names of their data sets.
//!
//! Upstream: symfony/config Tests/Definition/Dumper/JsonSchemaDumperTest.php

use common::configuration::ExampleConfiguration;
use common::{TestResult, case, enums, expect_exception, fixture};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_config::definition::builder::{
    ArrayNodeDefinition, ExprType, ScalarNodeDefinition, VariableNodeDefinition,
};
use php2rs_rustfony_config::definition::dumper::JsonSchemaDumper;
use php2rs_rustfony_config::definition::{
    ArrayNode, BooleanNode, ConfigurationInterface, EnumNode, FloatNode, IntegerNode,
    PrototypedArrayNode, ScalarNode, StringNode, VariableNode,
};
use php2rs_rustfony_config::{Class, Error, Node};

use crate::common;

type Nodes = Result<Vec<(&'static str, Node)>, Error>;

/// `json_encode($schema)`, decoded for `assertJsonStringEqualsJsonString()`.
fn json(schema: PhpArray) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let encoded = php2rs_compatibility_tools::value::json::encode(&Value::Array(schema), 0, 512)
        .map_err(|e| format!("json_encode() fails: {e:?}"))?;
    Ok(serde_json::from_str(&encoded.json.ok_or("no JSON")?)?)
}

/// The data sets of a provider: their names and the expected schemas.
fn expected(
    provider: &str,
) -> Result<Vec<(String, serde_json::Value)>, Box<dyn std::error::Error>> {
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("data/json_schema_dumper.json"))?;
    Ok(serde_json::from_value(data[provider].take())?)
}

fn assert_schemas(dumper: &JsonSchemaDumper, provider: &str, nodes: Nodes) -> TestResult {
    let nodes = nodes?;
    let expected = expected(provider)?;
    assert_eq!(
        nodes.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        expected
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
    );
    for ((name, node), (_, schema)) in nodes.iter().zip(expected) {
        assert_eq!(schema, json(dumper.dump_node(node)?)?, "{provider}: {name}");
    }
    Ok(())
}

#[test]
fn testJsonSchemaHandlesNodeTypes() -> TestResult {
    let nodes = provide_nodes();
    assert_schemas(&JsonSchemaDumper::default(), "provideNodes", nodes)
}

#[test]
fn testJsonSchemaHandlesNodeTypesWithParams() -> TestResult {
    let nodes = provide_nodes_with_params();
    let dumper = JsonSchemaDumper::new(vec![param()], None);
    assert_schemas(&dumper, "provideNodesWithParams", nodes)
}

#[test]
fn testAMissingInternalWrapHintFailsWhenDumpingTheSchema() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .children()
        .scalar_node("value")?
        .end()
        .end()
        .attribute("_json_schema_wraps_arrays_into", "missing")
        .get_node(false)?;

    expect_exception(
        JsonSchemaDumper::default().dump_node(&node),
        Class::Logic,
        "The \"_json_schema_wraps_arrays_into\" hint cannot wrap arrays into \"missing\"",
    );
    Ok(())
}

fn param() -> PhpArray {
    php_array!["$ref" => "#/$defs/types/param"]
}

/// `!isset($v[$key])` of an array.
fn is_array_without(value: &Value, key: &str) -> bool {
    value
        .as_array()
        .is_some_and(|a| a.get(&Key::from(key)).is_none_or(Value::is_null))
}

/// `[$key => [$v]]`.
fn wrap_in_list(key: &str, value: Value) -> Value {
    Value::Array(php_array![key => Value::Array(PhpArray::list([value]))])
}

fn provide_nodes() -> Nodes {
    let mut nodes = provide_normalized_nodes()?;
    nodes.extend(provide_simple_nodes()?);
    nodes.extend(provide_prototyped_nodes()?);
    nodes.extend(provide_required_nodes()?);
    nodes.extend(provide_nodes_with_elements_at_parent_level()?);
    nodes.extend(provide_wrapping_nodes()?);
    nodes.extend(provide_nodes_with_attributes()?);
    Ok(nodes)
}

fn provide_normalized_nodes() -> Nodes {
    let map = || {
        ArrayNodeDefinition::new("node")
            .can_be_unset(true)
            .use_attribute_as_key("key", true)
    };
    let of_variables = |definition: ArrayNodeDefinition| -> Result<Node, Error> {
        definition.variable_prototype()?;
        definition.get_node(false)
    };

    Ok(vec![
        (
            "0",
            ScalarNodeDefinition::new("node")
                .before_normalization()
                .if_array()
                .then(|v| Ok(common::implode("|", &v)))
                .end()?
                .get_node(false)?,
        ),
        (
            "1",
            VariableNodeDefinition::new("node")
                .before_normalization()
                .if_array()
                .then(Ok)
                .end()?
                .get_node(false)?,
        ),
        ("2", of_variables(map())?),
        ("3", of_variables(map().requires_at_least_one_element())?),
    ])
}

fn provide_simple_nodes() -> Nodes {
    use php2rs_compatibility_tools::value::Number::{Float, Int};

    let registry = enums();
    let test_enum = fixture("TestEnum");
    let string_backed = fixture("StringBackedTestEnum");
    let cases = |class: &str| -> Vec<Value> {
        registry
            .cases(class)
            .unwrap_or_default()
            .iter()
            .cloned()
            .map(Value::Object)
            .collect()
    };
    let bar = || case(&registry, "TestEnum::Bar");

    let enum_with_default = EnumNode::new("node", None, cases(&test_enum))?;
    enum_with_default.set_default_value(bar())?;

    let nested_enum_defaults = ArrayNodeDefinition::new("root")
        .add_defaults_if_not_set()
        .children()
        .enum_node("enum")?
        .values(cases(&test_enum))?
        .default_value(bar())?
        .end()
        .array_node("list", None)?
        .enum_prototype()?
        .values(cases(&test_enum))?
        .end()
        .default_value(Value::Array(PhpArray::list([case(
            &registry,
            "TestEnum::Foo",
        )])))?
        .end()
        .end()
        .get_node(false)?;

    let integer = |min, max| IntegerNode::new("node", None, min, max);
    let float = |min, max| FloatNode::new("node", None, min, max);

    Ok(vec![
        ("4", ArrayNode::new("node", None)?),
        ("5", StringNode::new("node", None)?),
        ("6", BooleanNode::new("node", None)?),
        ("7", BooleanNode::with_options("node", None, b".", true)?),
        ("8", EnumNode::new("node", None, a_b())?),
        (
            "9",
            EnumNode::new(
                "node",
                None,
                vec![Value::from("a"), Value::from("b"), Value::Null],
            )?,
        ),
        (
            "10",
            EnumNode::of_enum("node", None, &test_enum, &registry)?,
        ),
        ("11", EnumNode::new("node", None, cases(&test_enum))?),
        ("enum with a non-backed enum default", enum_with_default),
        (
            "array with non-backed enum defaults in its children",
            nested_enum_defaults,
        ),
        ("12", EnumNode::new("node", None, cases(&string_backed))?),
        ("13", ScalarNode::new("node", None)?),
        ("14", VariableNode::new("node", None)?),
        ("15", integer(None, None)?),
        ("16", integer(Some(Int(1)), None)?),
        ("17", integer(None, Some(Int(10)))?),
        ("18", integer(Some(Int(1)), Some(Int(10)))?),
        ("19", float(None, None)?),
        ("20", float(Some(Float(1.1)), None)?),
        ("21", float(None, Some(Float(10.1)))?),
        ("22", float(Some(Float(1.1)), Some(Float(10.1)))?),
    ])
}

fn a_b() -> Vec<Value> {
    vec![Value::from("a"), Value::from("b")]
}

/// `->arrayPrototype()` with the scalars "name" and "value".
fn name_and_value_prototype(definition: &ArrayNodeDefinition) -> Result<(), Error> {
    definition
        .array_prototype()?
        .children()
        .scalar_node("name")?
        .end()
        .scalar_node("value")?
        .end()
        .end()
        .end();
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "a data provider's rows, in upstream's order"
)]
fn provide_prototyped_nodes() -> Nodes {
    let list = PrototypedArrayNode::new("proto", None)?;
    list.set_prototype(&StringNode::new("child", None)?)?;
    ArrayNode::new("root", None)?.add_child(&list)?;

    let map = PrototypedArrayNode::new("proto", None)?;
    map.set_prototype(&StringNode::new("child", None)?)?;
    map.set_key_attribute(b"name", true)?;
    ArrayNode::new("root", None)?.add_child(&map)?;

    let definition = || ArrayNodeDefinition::new("proto").use_attribute_as_key("name", true);

    let non_empty_map = definition()
        .requires_at_least_one_element()
        .string_prototype()?
        .end()
        .get_node(false)?;

    let map_with_normalization = definition()
        .string_prototype()?
        .end()
        .before_normalization()
        .if_array()
        .then(Ok)
        .end()?
        .get_node(false)?;

    let map_of_arrays_with_normalization = definition()
        .before_normalization()
        .if_array()
        .then(Ok)
        .end()?;
    name_and_value_prototype(&map_of_arrays_with_normalization)?;

    let wrapping_scalars_into_a_list = definition()
        .accept_and_wrap(&[ExprType::String], None)?
        .before_normalization()
        .if_array()
        .then(|v| {
            let mut items = PhpArray::new();
            for (key, item) in v.as_array().into_iter().flat_map(PhpArray::iter) {
                let item = match item {
                    Value::String(_) => Value::Array(php_array!["name" => item.clone()]),
                    other => other.clone(),
                };
                items.insert(key.clone(), item);
            }
            Ok(Value::Array(items))
        })
        .end()?;
    name_and_value_prototype(&wrapping_scalars_into_a_list)?;

    let wrapping_scalars_into_a_key =
        definition().accept_and_wrap(&[ExprType::String], Some(b"value"))?;
    name_and_value_prototype(&wrapping_scalars_into_a_key)?;

    let list_or_map = ArrayNodeDefinition::new("servers")
        .requires_at_least_one_element()
        .array_prototype()?
        .children()
        .scalar_node("command")?
        .is_required()?
        .end()
        .end()
        .end()
        .get_node(false)?;

    // A prototyped list with a null default is nullable, so it uses the array_null ref.
    let list_with_null_default = ArrayNodeDefinition::new("proto")
        .default_null()?
        .string_prototype()?
        .end()
        .get_node(false)?;

    // A prototyped map with a null default is nullable, so it uses the object_null ref.
    let map_with_null_default = ArrayNodeDefinition::new("proto")
        .default_null()?
        .use_attribute_as_key("name", true)
        .string_prototype()?
        .end()
        .get_node(false)?;

    Ok(vec![
        ("23", list),
        ("key-attribute map with scalar prototype", map),
        (
            "key-attribute map requiring at least one element",
            non_empty_map,
        ),
        (
            "key-attribute map with a normalization closure also accepts a list",
            map_with_normalization,
        ),
        (
            "an identity-normalized array-prototype map retains the map schema",
            map_of_arrays_with_normalization.get_node(false)?,
        ),
        (
            "an array-prototype map that wraps scalars into a list with acceptAndWrap() also accepts a list of them",
            wrapping_scalars_into_a_list.get_node(false)?,
        ),
        (
            "an array-prototype map that wraps scalars into a key with acceptAndWrap() does not accept a list of them",
            wrapping_scalars_into_a_key.get_node(false)?,
        ),
        (
            "a prototyped array without key attribute also accepts a map, as normalization keeps its keys",
            list_or_map,
        ),
        (
            "array list with null default uses the nullable ref",
            list_with_null_default,
        ),
        (
            "array map with null default uses the nullable ref",
            map_with_null_default,
        ),
    ])
}

fn provide_required_nodes() -> Nodes {
    let child = BooleanNode::new("node", None)?;
    child.set_required(true);
    let root = ArrayNode::new("root", None)?;
    root.add_child(&child)?;

    let list = ArrayNodeDefinition::new("list")
        .array_prototype()?
        .children()
        .boolean_node("node")?
        .is_required()?
        .end()
        .end()
        .end()
        .get_node(false)?;

    let shortcut = ArrayNodeDefinition::new("node")
        .before_normalization()
        .if_true_with(|v| is_array_without(v, "connections"))
        .then(|v| Ok(wrap_in_list("connections", v)))
        .end()?
        .children()
        .variable_node("connections")?
        .end()
        .end()
        .get_node(false)?;

    Ok(vec![
        ("a required child can come from another file", root),
        (
            "a required child is required in the items of a list, not in the items of a map",
            list,
        ),
        (
            "a node normalized from any value accepts any value",
            shortcut,
        ),
    ])
}

/// The node "node" with `connections`, whose elements it accepts.
fn node_accepting_connections(names: &[&str]) -> Result<Node, Error> {
    let connections = ArrayNodeDefinition::new("connections")
        .use_attribute_as_key("name", true)
        .accept_elements_at_parent_level();
    let children = connections.array_prototype()?.children();
    for name in names {
        children.scalar_node(name)?.end();
    }

    ArrayNodeDefinition::new("node")
        .before_normalization()
        .if_true_with(|v| is_array_without(v, "connections"))
        .then(|v| Ok(wrap_in_list("connections", v)))
        .end()?
        .children()
        .scalar_node("default_connection")?
        .end()
        .end()
        .append(&connections)
        .get_node(false)
}

fn provide_nodes_with_elements_at_parent_level() -> Nodes {
    let cast_to_array = ArrayNodeDefinition::new("node")
        .before_normalization()
        .cast_to_array()
        .end()?
        .scalar_prototype()?
        .end()
        .get_node(false)?;

    Ok(vec![
        (
            "the elements of a child declared as accepted at the parent level are described",
            node_accepting_connections(&["driver"])?,
        ),
        (
            "the key attribute of the elements is not provided at the parent level",
            node_accepting_connections(&["name", "host"])?,
        ),
        (
            "a list cast from any value accepts any value",
            cast_to_array,
        ),
    ])
}

fn provide_wrapping_nodes() -> Nodes {
    let remapped = ArrayNodeDefinition::new("node")
        .fix_xml_config("adapter", None)
        .fix_xml_config("connection", None)
        .children()
        .array_node("adapters", None)?
        .scalar_prototype()?
        .end()
        .end()
        .array_node("connections", None)?
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end()
        .end()
        .end()
        .get_node(false)?;

    let wrapping = ArrayNodeDefinition::new("node")
        .accept_and_wrap(&[ExprType::Array], Some(b"connections"))?
        .children()
        .array_node("adapters", Some("adapter"))?
        .scalar_prototype()?
        .end()
        .end()
        .array_node("connections", Some("connection"))?
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end()
        .end()
        .end()
        .get_node(false)?;

    let wrapping_into_variable = ArrayNodeDefinition::new("node")
        .accept_and_wrap(&[ExprType::String, ExprType::Array], Some(b"value"))?
        .children()
        .variable_node("value")?
        .end()
        .end()
        .get_node(false)?;

    let keyed_list = ArrayNodeDefinition::new("node")
        .accept_and_wrap(&[ExprType::Array], Some(b"name"))?
        .requires_at_least_one_element()
        .array_prototype()?
        .children()
        .scalar_node("name")?
        .is_required()?
        .end()
        .end()
        .end()
        .get_node(false)?;

    Ok(vec![
        ("the singular key of a remapped node is accepted", remapped),
        (
            "an array that does not set the child declared by acceptAndWrap() goes into that child",
            wrapping,
        ),
        (
            "an array declared by acceptAndWrap() goes into a variable child as is",
            wrapping_into_variable,
        ),
        (
            "a map given to a list declared by acceptAndWrap() puts its keys into the items",
            keyed_list,
        ),
    ])
}

/// `$node->children()->booleanNode('bar')->end()` and `$node->getNode()`.
fn with_bar(node: &ArrayNodeDefinition) -> Result<Node, Error> {
    node.children().boolean_node("bar")?.end();
    node.get_node(false)
}

fn provide_nodes_with_attributes() -> Nodes {
    let child = BooleanNode::new("node", None)?;
    child.set_deprecated(
        b"vendor/package",
        b"1.0",
        b"The \"%path%\" option is deprecated.",
    );
    child.set_default_value(Value::Bool(true))?;
    child.set_info(b"This is a boolean node.");
    let documented = ArrayNode::new("root", None)?;
    documented.add_child(&child)?;

    let nested = ArrayNode::new("root", None)?;
    nested.add_child(&ArrayNode::new("child", None)?)?;

    let definition = || ArrayNodeDefinition::new("foo");
    let accepted_types = Value::Array(PhpArray::list([Value::from("bool")]));

    let named = definition().use_attribute_as_key("name", true);
    named
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String, ExprType::Int], Some(b"name"))?
        .children()
        .string_node("name")?
        .end()
        .float_node("price")?
        .is_required()?
        .end();

    Ok(vec![
        ("24", documented),
        ("25", nested),
        ("26", with_bar(&definition().can_be_enabled(None)?)?),
        ("27", with_bar(&definition().can_be_disabled(None)?)?),
        (
            "an array node that turns true and false into an empty array accepts booleans",
            with_bar(&definition().treat_false_like(PhpArray::new()))?,
        ),
        (
            "an array node accepts true only when it turns it into an empty array",
            with_bar(&definition().treat_true_like("bar"))?,
        ),
        (
            "an array node accepts false alone when it turns only false into an empty array",
            with_bar(
                &definition()
                    .treat_true_like("bar")
                    .treat_false_like(PhpArray::new()),
            )?,
        ),
        (
            "an array node that accepts booleans through the internal hint keeps its type",
            with_bar(&definition().attribute("_json_schema_accepted_types", accepted_types))?,
        ),
        ("28", named.get_node(false)?),
    ])
}

fn provide_nodes_with_params() -> Nodes {
    use php2rs_compatibility_tools::value::Number::Int;

    // When normalizedTypes are set on an EnumNode that already has anyOf from parameterSchemas,
    // the result must be a flat anyOf (no nesting).
    let node = EnumNode::new("node", None, a_b())?;
    node.set_normalized_types(vec![ExprType::String.as_str().into()]);

    Ok(vec![
        ("0", BooleanNode::new("node", None)?),
        ("1", BooleanNode::with_options("node", None, b".", true)?),
        ("2", IntegerNode::new("node", None, None, None)?),
        ("3", IntegerNode::new("node", None, Some(Int(1)), None)?),
        ("4", FloatNode::new("node", None, None, None)?),
        ("5", EnumNode::new("node", None, a_b())?),
        ("6", node),
    ])
}

fn sub<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap_or(&Value::Null)
}

#[test]
fn testAliasReferencesTheSchemaOfTheAliasedConfiguration() -> TestResult {
    let node = ArrayNodeDefinition::new("root")
        .children()
        .variable_node("foo")?
        .alias_of("foo_extension")
        .set_deprecated(
            b"symfony/test",
            b"1.0",
            "The child node \"%node%\" at path \"%path%\" is deprecated.",
        )
        .end()
        .variable_node("bar")?
        .alias_of("unknown")
        .end()
        .end()
        .get_node(false)?;
    let foo = |target: &str| {
        Value::Array(php_array![
            "$ref" => target,
            "deprecated" => true,
            "description" => "Deprecated since symfony/test 1.0: The child node \"foo\" at path \"root.foo\" is deprecated.",
        ])
    };
    let bar = Value::Array(php_array!["$ref" => "#/$defs/types/variable"]);
    let assert = |dumper: &JsonSchemaDumper, target: &str| -> TestResult {
        let schema = dumper.dump_node(&node)?;
        let properties = sub(&schema, "properties")
            .as_array()
            .ok_or("no properties")?;
        assert_eq!(&foo(target), sub(properties, "foo"));
        assert_eq!(&bar, sub(properties, "bar"));
        Ok(())
    };

    assert(&JsonSchemaDumper::default(), "#/$defs/types/variable")?;

    let resolve =
        |alias: &[u8]| (alias == b"foo_extension").then(|| b"#/$defs/nodes/foo_extension".to_vec());
    assert(
        &JsonSchemaDumper::new(Vec::new(), Some(Box::new(resolve))),
        "#/$defs/nodes/foo_extension",
    )
}

#[test]
fn testGetAllDefs() -> TestResult {
    let list = |items: &[&str]| Value::Array(PhpArray::list(items.iter().map(|i| Value::from(*i))));

    let all_defs = JsonSchemaDumper::default().get_all_defs();
    let types = sub(&all_defs, "types").as_array().ok_or("no types")?;
    for name in [
        "string",
        "string_null",
        "boolean",
        "boolean_null",
        "integer",
        "integer_null",
        "number",
        "number_null",
        "scalar",
        "variable",
        "array",
        "array_null",
        "object",
        "object_null",
    ] {
        assert!(types.contains_key(&Key::from(name)), "{name}");
    }

    // Without parameterSchemas: simple type schemas
    for name in ["string", "boolean", "integer"] {
        assert_eq!(&Value::Array(php_array!["type" => name]), sub(types, name));
    }

    // PHP decodes an empty map and an empty list to the same array
    let object = php_array!["type" => list(&["object", "array"]), "maxItems" => 0];
    let object_null = php_array!["type" => list(&["object", "array", "null"]), "maxItems" => 0];
    assert_eq!(&Value::Array(object.clone()), sub(types, "object"));
    assert_eq!(
        &Value::Array(object_null.clone()),
        sub(types, "object_null")
    );

    // With parameterSchemas: anyOf with param
    let all_defs = JsonSchemaDumper::new(vec![param()], None).get_all_defs();
    let types = sub(&all_defs, "types").as_array().ok_or("no types")?;
    for (name, schema) in [
        ("boolean", php_array!["type" => "boolean"]),
        ("integer", php_array!["type" => "integer"]),
        ("array", php_array!["type" => "array"]),
        ("array_null", php_array!["type" => list(&["array", "null"])]),
        ("object", object),
        ("object_null", object_null),
    ] {
        let any_of = PhpArray::list([Value::Array(schema), Value::Array(param())]);
        assert_eq!(
            &Value::Array(php_array!["anyOf" => Value::Array(any_of)]),
            sub(types, name)
        );
    }
    Ok(())
}

#[test]
fn testExampleConfiguration() -> TestResult {
    let configuration = ExampleConfiguration::new();

    let root = ArrayNode::new("", None)?;
    root.add_child(&configuration.get_config_tree_builder()?.build_tree()?)?;

    let schema = JsonSchemaDumper::default().dump(
        &root,
        &php_array!["title" => "Example Configuration Schema"],
    )?;

    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/Configuration/ExampleConfiguration.schema.json"
    ))?;
    assert_eq!(expected, json(schema)?);
    Ok(())
}
