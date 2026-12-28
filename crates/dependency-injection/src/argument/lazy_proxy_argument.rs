//! Port of Symfony\Component\DependencyInjection\Argument\LazyProxyArgument.php:
//! a reference to a service that is injected as a lazy proxy.
//!
//! Upstream: symfony/dependency-injection Argument/LazyProxyArgument.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::{Error, Result};
use crate::object::{ObjectData, Shared};
use crate::reference::Reference;

#[derive(Debug, Clone)]
pub struct LazyProxyArgumentData {
    service: Reference,
    interfaces: PhpArray,
    resolved_reference: Option<Reference>,
}

impl ObjectData for LazyProxyArgumentData {
    fn class(&self) -> &'static str {
        LazyProxyArgument::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("service", Value::from(self.service.clone()));
        properties.insert("interfaces", Value::Array(self.interfaces.clone()));
        properties.insert(
            "resolvedReference",
            self.resolved_reference
                .clone()
                .map_or(Value::Null, Value::from),
        );
        properties
    }
}

/// `setInterfaces($interfaces)`: the interfaces as an array.
fn interfaces_of(interfaces: &Value) -> Result<PhpArray> {
    let is_name = |v: &Value| matches!(v, Value::String(s) if !s.as_bytes().is_empty());
    match interfaces {
        Value::Array(list) if list.values().all(is_name) => Ok(list.clone()),
        name if is_name(name) => Ok(PhpArray::list([name.clone()])),
        _ => Err(Error::invalid_argument(
            "A lazy proxy argument expects $interfaces to be a non-empty string or an array of non-empty strings.",
        )),
    }
}

/// `LazyProxyArgument`: a service injected as a lazy proxy.
#[derive(Debug, Clone)]
pub struct LazyProxyArgument(Shared<LazyProxyArgumentData>);

impl LazyProxyArgument {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Argument\\LazyProxyArgument";

    /// `new LazyProxyArgument($service, $interfaces)`: the interfaces the
    /// proxy implements (a string or an array of strings); an empty array
    /// proxies the service's own class.
    pub fn new(service: Reference, interfaces: &Value) -> Result<Self> {
        Ok(Self(Shared::new(LazyProxyArgumentData {
            service,
            interfaces: interfaces_of(interfaces)?,
            resolved_reference: None,
        })))
    }

    /// The service to proxy (`getValues()[0]`).
    pub fn service(&self) -> Reference {
        self.0.read(|a| a.service.clone())
    }

    /// The interfaces of the proxy (`getValues()[1]`).
    pub fn interfaces(&self) -> PhpArray {
        self.0.read(|a| a.interfaces.clone())
    }

    /// The proxy's service, once `ResolveLazyProxyPass` made it
    /// (`getValues()[2]`).
    pub fn resolved_reference(&self) -> Option<Reference> {
        self.0.read(|a| a.resolved_reference.clone())
    }

    /// `getValues()`.
    pub fn values(&self) -> PhpArray {
        self.0.read(|a| {
            PhpArray::list([
                Value::from(a.service.clone()),
                Value::Array(a.interfaces.clone()),
                a.resolved_reference
                    .clone()
                    .map_or(Value::Null, Value::from),
            ])
        })
    }

    /// `setValues([$service, $interfaces, $resolvedReference])`.
    pub fn set_values(&self, values: &PhpArray) -> Result<()> {
        let value = |k: i64| values.get(&Key::Int(k)).filter(|v| !v.is_null());
        let Some(service) = value(0).and_then(Reference::from_value).cloned() else {
            return Err(crate::service_object::php_type_error(format!(
                "Cannot assign {} to property {}::$service of type {}",
                values
                    .get(&Key::Int(0))
                    .map_or_else(|| "null".to_owned(), Value::debug_type),
                Self::CLASS,
                Reference::CLASS
            )));
        };
        let interfaces = value(1).map(interfaces_of).transpose()?;
        let resolved = value(2).and_then(Reference::from_value).cloned();
        self.0.write(|a| {
            a.service = service;
            if let Some(interfaces) = interfaces {
                a.interfaces = interfaces;
            }
            a.resolved_reference = resolved;
        });
        Ok(())
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }

    pub fn to_value(&self) -> Value {
        self.0.to_value()
    }

    pub fn from_value(value: &Value) -> Option<Self> {
        Shared::from_value(value).map(Self)
    }
}

impl From<LazyProxyArgument> for Value {
    fn from(argument: LazyProxyArgument) -> Self {
        argument.to_value()
    }
}
