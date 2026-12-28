//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireInline.php:
//! an inline service definition for an argument.
//!
//! `buildDefinition()` calls `YamlFileLoader::parseDefinition()` on a
//! loader made without its constructor. Here the loader is a
//! `YamlFileLoader` over an empty container, made for each call.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireInline.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::file_locator::FileLocator;

use super::autowire::{normalize_lazy, with_value};
use super::{AUTOWIRE_INLINE, arg, non_null_arg, string_arg};
use crate::class_metadata::AttributeMetadata;
use crate::container_builder::ContainerBuilder;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::loader::{YamlFileLoader, di};

/// The parameters of `AutowireInline::__construct()`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "upstream's parameter name ($arguments)"
)]
pub struct Arguments {
    /// `string|array|null $class`: a class, or a factory as an array.
    pub class: Option<Value>,
    /// `array $arguments = []`.
    pub arguments: Value,
    /// `array $calls = []`.
    pub calls: Value,
    /// `array $properties = []`.
    pub properties: Value,
    /// `?string $parent = null`.
    pub parent: Option<String>,
    /// `bool|string $lazy = false`.
    pub lazy: Value,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            class: None,
            arguments: Value::Array(PhpArray::new()),
            calls: Value::Array(PhpArray::new()),
            properties: Value::Array(PhpArray::new()),
            parent: None,
            lazy: Value::Bool(false),
        }
    }
}

impl Arguments {
    /// The arguments of a recorded `#[AutowireInline(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        let empty = || Value::Array(PhpArray::new());
        Self {
            class: non_null_arg(attribute, 0, "class"),
            arguments: arg(attribute, 1, "arguments").unwrap_or_else(empty),
            calls: arg(attribute, 2, "calls").unwrap_or_else(empty),
            properties: arg(attribute, 3, "properties").unwrap_or_else(empty),
            parent: string_arg(attribute, 4, "parent"),
            lazy: arg(attribute, 5, "lazy").unwrap_or(Value::Bool(false)),
        }
    }
}

/// `new AutowireInline(...)`.
pub fn new(arguments: &Arguments) -> Result<Value> {
    if arguments.class.is_none() && arguments.parent.is_none() {
        return Err(Error::logic(
            "#[AutowireInline] attribute should declare either $class or $parent.",
        ));
    }
    let class = arguments.class.clone().unwrap_or_default();
    let mut value = PhpArray::new();
    let class_key = if class.as_array().is_some() {
        "factory"
    } else {
        "class"
    };
    value.insert(class_key, class);
    value.insert("arguments", arguments.arguments.clone());
    value.insert("calls", arguments.calls.clone());
    value.insert("properties", arguments.properties.clone());
    value.insert(
        "parent",
        arguments.parent.as_deref().map_or(Value::Null, Value::from),
    );
    Ok(with_value(
        AUTOWIRE_INLINE,
        Value::Array(value),
        normalize_lazy(arguments.lazy.clone()),
    ))
}

fn isset(array: &PhpArray, name: &str) -> bool {
    array.get(&Key::from(name)).is_some_and(|v| !v.is_null())
}

/// `$attribute->buildDefinition($value, $type, $parameter)`: `class` and
/// `file` are the name and file of the parameter's declaring class.
pub fn build_definition(
    value: &Value,
    type_: Option<&str>,
    class: &str,
    file: &str,
) -> Result<Definition> {
    let mut value = value.as_array().cloned().unwrap_or_default();
    let type_value = || type_.map_or(Value::Null, Value::from);
    if isset(&value, "factory") {
        value.insert("class", type_value());
        let mut factory = value
            .get(&Key::from("factory"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if factory.get(&Key::Int(0)).is_none_or(Value::is_null) {
            factory.insert(0, type_value());
        }
        if factory.get(&Key::Int(1)).is_none_or(Value::is_null) {
            factory.insert(1, Value::from("__invoke"));
        }
        value.insert("factory", Value::Array(factory));
    }

    let container = Arc::new(Mutex::new(ContainerBuilder::new()));
    let loader = YamlFileLoader::new(
        container,
        Arc::new(FileLocator::new(Vec::<String>::new())),
        None,
        false,
    );
    let mut defaults = PhpArray::new();
    defaults.insert("autowire", Value::Bool(true));
    let parsed = loader
        .parse_returned_definition(class, &Value::Array(value), file, &defaults)
        .map_err(di)?;
    parsed
        .as_ref()
        .and_then(Definition::from_value)
        .ok_or_else(|| {
            Error::logic(format!(
                "The #[AutowireInline] attribute of \"{class}\" did not give a definition."
            ))
        })
}
