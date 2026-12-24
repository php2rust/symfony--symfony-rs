//! Port of Symfony\Contracts\Service\Attribute\SubscribedService.php:
//! a service that a service subscriber asks for, as the return value of
//! `getSubscribedServices()` or on a method of a class that uses
//! `ServiceMethodsSubscriberTrait`.
//!
//! Upstream: symfony/service-contracts Attribute/SubscribedService.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `SubscribedService::class`.
pub const SUBSCRIBED_SERVICE: &str = "Symfony\\Contracts\\Service\\Attribute\\SubscribedService";

/// `#[SubscribedService]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubscribedService {
    /// `?string $key`: the key of the service.
    pub key: Option<String>,
    /// `?string $type`: the service type (a class name, `string`,
    /// `iterable`, …).
    pub type_: Option<String>,
    /// `bool $nullable`: whether the service is optional.
    pub nullable: bool,
    /// `object[] $attributes`: the dependency injection attributes of
    /// the service, as PHP objects.
    pub attributes: PhpArray,
}

impl SubscribedService {
    /// `new SubscribedService($key, $type, $nullable, $attributes)`: one
    /// attribute object becomes a list of it.
    pub fn new(
        key: Option<String>,
        type_: Option<String>,
        nullable: bool,
        attributes: Value,
    ) -> Self {
        let attributes = match attributes {
            Value::Array(a) => a,
            Value::Null => PhpArray::new(),
            object => PhpArray::list([object]),
        };
        Self {
            key,
            type_,
            nullable,
            attributes,
        }
    }

    /// The object of an attribute's arguments (positional, then named):
    /// `key`, `type`, `nullable` and `attributes`.
    pub fn from_arguments(arguments: &PhpArray) -> Self {
        let argument = |position: i64, name: &str| {
            arguments
                .get(&Key::Int(position))
                .or_else(|| arguments.get(&Key::from(name)))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let text = |v: Value| match v {
            Value::Null => None,
            v => v.to_php_string().map(|s| s.to_string_lossy().into_owned()),
        };
        Self::new(
            text(argument(0, "key")),
            text(argument(1, "type")),
            argument(2, "nullable").is_truthy(),
            argument(3, "attributes"),
        )
    }

    /// The PHP object: its declared `attributes` property first, then the
    /// promoted `key`, `type` and `nullable`.
    pub fn to_value(&self) -> Value {
        let text = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
        let mut properties = PhpArray::new();
        properties.insert("attributes", Value::Array(self.attributes.clone()));
        properties.insert("key", text(&self.key));
        properties.insert("type", text(&self.type_));
        properties.insert("nullable", Value::Bool(self.nullable));
        Value::new_object(GenericObject::new(SUBSCRIBED_SERVICE, properties))
    }
}
