//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireCallable.php:
//! which callable to give to an argument of type `Closure`.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireCallable.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autowire::{normalize_lazy, with_value};
use super::{AUTOWIRE_CALLABLE, arg, non_null_arg, string_arg, string_of};
use crate::class_metadata::AttributeMetadata;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::reference::Reference;

/// The parameters of `AutowireCallable::__construct()`.
#[derive(Debug, Clone)]
pub struct Arguments {
    /// `string|array|null $callable`.
    pub callable: Option<Value>,
    /// `?string $service`.
    pub service: Option<String>,
    /// `?string $method`.
    pub method: Option<String>,
    /// `bool|string $lazy = true`.
    pub lazy: Value,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            callable: None,
            service: None,
            method: None,
            lazy: Value::Bool(true),
        }
    }
}

impl Arguments {
    /// The arguments of a recorded `#[AutowireCallable(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            callable: non_null_arg(attribute, 0, "callable"),
            service: string_arg(attribute, 1, "service"),
            method: string_arg(attribute, 2, "method"),
            lazy: arg(attribute, 3, "lazy").unwrap_or(Value::Bool(true)),
        }
    }
}

/// `new AutowireCallable(...)`.
pub fn new(arguments: &Arguments) -> Result<Value> {
    construct(AUTOWIRE_CALLABLE, arguments)
}

/// `AutowireCallable::__construct()` for `class` (a subclass calls it).
pub(crate) fn construct(class: &str, arguments: &Arguments) -> Result<Value> {
    if arguments.callable.is_some() == arguments.service.is_some() {
        return Err(Error::logic(
            "#[AutowireCallable] attribute must declare exactly one of $callable or $service.",
        ));
    }
    if arguments.service.is_none() && arguments.method.is_some() {
        return Err(Error::logic(
            "#[AutowireCallable] attribute cannot have a $method without a $service.",
        ));
    }
    let value = arguments.callable.clone().unwrap_or_else(|| {
        Value::Array(PhpArray::list([
            Value::from(Reference::new(
                arguments.service.clone().unwrap_or_default(),
            )),
            Value::from(arguments.method.as_deref().unwrap_or("__invoke")),
        ]))
    });
    Ok(with_value(
        class,
        value,
        normalize_lazy(arguments.lazy.clone()),
    ))
}

/// `$attribute->buildDefinition($value, $type, $parameter)`: `lazy` is
/// the attribute's `lazy` property, `parameter_type` the parameter's
/// declared type (`(string) $parameter->getType()`).
pub fn build_definition(
    lazy: &Value,
    value: Value,
    type_: Option<&str>,
    parameter_type: Option<&str>,
) -> Definition {
    let class = match lazy {
        Value::Array(list) => list
            .first()
            .and_then(|(_, v)| string_of(v))
            .unwrap_or_default(),
        _ => type_
            .filter(|t| !t.is_empty())
            .unwrap_or("Closure")
            .to_string(),
    };
    let argument = match value {
        Value::Array(mut array) => {
            if !array.contains_key(&Key::Int(1)) {
                array.insert(1, Value::from("__invoke"));
            }
            Value::Array(array)
        }
        other => other,
    };
    let definition = Definition::new(Some(&class), PhpArray::list([argument]));
    definition.set_factory(Value::Array(PhpArray::list([
        Value::from("Closure"),
        Value::from("fromCallable"),
    ])));
    definition.set_lazy(
        lazy.is_truthy() || class != "Closure" && parameter_type.unwrap_or_default() != "callable",
    );
    definition
}
