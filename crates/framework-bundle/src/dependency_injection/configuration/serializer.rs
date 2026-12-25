//! Port of `Configuration::addSerializerSection()`
//! (symfony/framework-bundle).
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Configuration.php

use php_value::{Key, PhpArray, Value};
use symfony_config::Error;
use symfony_config::definition::builder::{ArrayNodeDefinition, NodeBuilder};

use super::php::{get, isset};
use super::{Env, FULL_STACK, Root, toggle};

/// `JsonDecode::DETAILED_ERROR_MESSAGES`.
const DETAILED_ERROR_MESSAGES: &str = "json_decode_detailed_errors";

/// `Seld\JsonLint\JsonParser`, which detailed JSON errors need.
const JSON_PARSER: &str = "Seld\\JsonLint\\JsonParser";

/// `$defaultContextNode()`: a `default_context` node.
fn default_context_node(env: &Env) -> Result<ArrayNodeDefinition<NodeBuilder>, Error> {
    let detailed = env.debug && env.class_exists(JSON_PARSER);
    let node = NodeBuilder::new().array_node("default_context", None)?;
    node.use_attribute_as_key("key", true)
        .normalize_keys(false)
        .validate()
        .if_true_with(move |_| detailed)
        .then(|v| {
            // $v + [JsonDecode::DETAILED_ERROR_MESSAGES => true]
            let Value::Array(mut v) = v else {
                return Err(Error::new(
                    symfony_config::Class::TypeError,
                    "{closure}(): Argument #1 ($v) must be of type array",
                ));
            };
            let key = Key::from(DETAILED_ERROR_MESSAGES);
            if !v.contains_key(&key) {
                v.insert(key, Value::Bool(true));
            }
            Ok(Value::Array(v))
        })
        .end()?
        .default_value(Value::Array(PhpArray::new()))?
        .variable_prototype()?
        .end();
    Ok(node)
}

pub(super) fn add_serializer_section(root: &Root, env: &Env) -> Result<(), Error> {
    let node = root.children().array_node("serializer", None)?;
    node.info("Serializer configuration");
    toggle(
        &node,
        env.enable_if_standalone(
            "symfony/serializer",
            "Symfony\\Component\\Serializer\\Serializer",
        ),
    )?;
    let enable_attributes = node.children().boolean_node("enable_attributes")?;
    if env.class_exists(FULL_STACK) {
        enable_attributes.default_false()?;
    } else {
        enable_attributes.default_true()?;
    }
    enable_attributes
        .end()
        .scalar_node("name_converter")?
        .end()
        .scalar_node("circular_reference_handler")?
        .end()
        .scalar_node("max_depth_handler")?
        .end()
        .array_node("mapping", None)?
        .add_defaults_if_not_set()
        .children()
        .array_node("paths", Some("path"))?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end()
        .append(&default_context_node(env)?)
        .array_node("named_serializers", Some("named_serializer"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .children()
        .scalar_node("name_converter")?
        .end()
        .append(&default_context_node(env)?)
        .boolean_node("include_built_in_normalizers")?
        .info("Whether to include the built-in normalizers")
        .default_true()?
        .end()
        .boolean_node("include_built_in_encoders")?
        .info("Whether to include the built-in encoders")
        .default_true()?
        .end()
        .end()
        .end()
        .validate()
        .if_true_with(|v| isset(v, "default"))
        .then_invalid("\"default\" is a reserved name.")
        .end()?
        .end()
        .end();

    let detailed = env.debug && env.class_exists(JSON_PARSER);
    node.validate()
        .if_true_with(move |v| {
            detailed
                && !get(v, "default_context").is_some_and(|c| isset(c, DETAILED_ERROR_MESSAGES))
        })
        .then(|v| {
            let Value::Array(mut v) = v else {
                return Ok(v);
            };
            let context = Key::from("default_context");
            let mut current = v.get(&context).cloned().unwrap_or_default();
            super::php::writable(&mut current)?.insert(DETAILED_ERROR_MESSAGES, Value::Bool(true));
            v.insert(context, current);
            Ok(Value::Array(v))
        })
        .end()?;
    Ok(())
}
