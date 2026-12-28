//! Port of Symfony\Component\ObjectMapper\Attribute\Map.php: configures a
//! class or a property map.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Attribute/Map.php

use php2rs_compatibility_tools::value::args::{self, Parameter};
use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::php::Attribute;

/// `Symfony\Component\ObjectMapper\Attribute\Map`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Attribute\\Map";

/// `#[Map(target: ..., source: ..., if: ..., transform: ...)]`.
///
/// `if` and `transform` are PHP values (`mixed`): `null` when not given,
/// `false` (`if` only), a callable, a service id or class name, or a list
/// of them (`transform` only).
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    /// The property or the class to map to.
    pub target: Option<String>,
    /// The property or the class to map from.
    pub source: Option<String>,
    /// A boolean, a callable or a service id: whether to map.
    pub if_: Value,
    /// A callable, a service id, or a list of them, to transform the value
    /// during mapping.
    pub transform: Value,
}

impl Default for Map {
    fn default() -> Self {
        Self {
            target: None,
            source: None,
            if_: Value::Null,
            transform: Value::Null,
        }
    }
}

fn optional_string(value: &Value, parameter: &str) -> Result<Option<String>, Thrown> {
    match value {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.to_string_lossy().into_owned())),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value
            .to_php_string()
            .map(|s| s.to_string_lossy().into_owned())),
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "{CLASS}::__construct(): Argument #{} (${parameter}) must be of type ?string, {} given",
                if parameter == "target" { 1 } else { 2 },
                other.value_name()
            ),
            0,
        )),
    }
}

impl Map {
    /// `$attribute->newInstance()` of a `#[Map]` attribute (or one of a
    /// subclass that keeps the constructor).
    ///
    /// # Errors
    ///
    /// PHP's argument errors (an unknown named parameter, a wrong type).
    pub fn from_attribute(attribute: &Attribute) -> Result<Self, Thrown> {
        let parameters = [
            Parameter::optional("target", Value::Null),
            Parameter::optional("source", Value::Null),
            Parameter::optional("if", Value::Null),
            Parameter::optional("transform", Value::Null),
        ];
        let values = args::bind(
            &format!("{CLASS}::__construct"),
            &parameters,
            &attribute.arguments,
        )?;
        let at = |i: usize| values.get(i).cloned().unwrap_or(Value::Null);
        Ok(Self {
            target: optional_string(&at(0), "target")?,
            source: optional_string(&at(1), "source")?,
            if_: at(2),
            transform: at(3),
        })
    }
}
