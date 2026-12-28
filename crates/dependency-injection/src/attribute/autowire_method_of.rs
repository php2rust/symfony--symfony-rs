//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireMethodOf.php:
//! the method named as the parameter, turned into a `Closure`.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireMethodOf.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AUTOWIRE_METHOD_OF, arg, autowire_callable, string_arg};
use crate::class_metadata::AttributeMetadata;
use crate::definition::Definition;
use crate::exception::Result;
use crate::reference::Reference;

/// The parameters of `AutowireMethodOf::__construct()`.
#[derive(Debug, Clone)]
pub struct Arguments {
    /// `string $service`.
    pub service: String,
    /// `bool|string $lazy = true`.
    pub lazy: Value,
}

impl Arguments {
    /// `new AutowireMethodOf($service)`.
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            lazy: Value::Bool(true),
        }
    }

    /// The arguments of a recorded `#[AutowireMethodOf(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            service: string_arg(attribute, 0, "service").unwrap_or_default(),
            lazy: arg(attribute, 1, "lazy").unwrap_or(Value::Bool(true)),
        }
    }
}

/// `new AutowireMethodOf($service, $lazy)`.
pub fn new(arguments: &Arguments) -> Result<Value> {
    autowire_callable::construct(
        AUTOWIRE_METHOD_OF,
        &autowire_callable::Arguments {
            callable: Some(Value::Array(PhpArray::list([Value::from(Reference::new(
                arguments.service.clone(),
            ))]))),
            lazy: arguments.lazy.clone(),
            ..autowire_callable::Arguments::default()
        },
    )
}

/// `$attribute->buildDefinition($value, $type, $parameter)`: the
/// parameter's name is the method.
pub fn build_definition(
    lazy: &Value,
    value: &Value,
    type_: Option<&str>,
    parameter_name: &str,
    parameter_type: Option<&str>,
) -> Definition {
    let mut array = value.as_array().cloned().unwrap_or_default();
    array.insert(1, Value::from(parameter_name));
    autowire_callable::build_definition(lazy, Value::Array(array), type_, parameter_type)
}
