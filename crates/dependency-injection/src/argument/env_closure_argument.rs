//! Port of Symfony\Component\DependencyInjection\Argument\EnvClosureArgument.php.
//!
//! Upstream: symfony/dependency-injection Argument/EnvClosureArgument.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::value::{PhpObject, new_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Error, Result};
use crate::object::{downcast, object_value};

/// `EnvClosureArgument`: a closure that reads an env var at run time.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvClosureArgument {
    value: String,
    default: Value,
    stringable: bool,
}

impl EnvClosureArgument {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Argument\\EnvClosureArgument";

    /// `new EnvClosureArgument($value, $default, $stringable)`.
    pub fn new(value: impl Into<String>, default: Value, stringable: bool) -> Result<Self> {
        if stringable && !matches!(default, Value::Null | Value::String(_)) {
            return Err(Error::invalid_argument(
                "The default value of a stringable EnvClosureArgument must be a string or null.",
            ));
        }
        Ok(Self {
            value: value.into(),
            default,
            stringable,
        })
    }

    /// `getValue()`.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// `getDefault()`.
    pub fn default_value(&self) -> &Value {
        &self.default
    }

    /// `isStringable()`.
    pub fn is_stringable(&self) -> bool {
        self.stringable
    }

    /// `getValues()`: always empty.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn values(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `setValues($values)`: refuses any value.
    #[expect(
        clippy::unused_self,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn set_values(&self, values: &PhpArray) -> Result<()> {
        if values.is_empty() {
            Ok(())
        } else {
            Err(Error::invalid_argument(
                "An EnvClosureArgument cannot hold values.",
            ))
        }
    }

    pub fn from_value(value: &Value) -> Option<&Self> {
        downcast::<Self>(value)
    }

    /// Lets `unserialize()` build the class: without `__unserialize()`,
    /// PHP sets the properties by name, and those left out keep their
    /// defaults.
    pub fn allow_unserialize(classes: &mut Classes) {
        classes.allow_with(
            Self::CLASS,
            Arc::new(|properties: PhpArray| {
                let value = match properties.get(&Key::from("value")) {
                    Some(Value::String(value)) => value.to_string_lossy().into_owned(),
                    _ => String::new(),
                };
                new_object(Self {
                    value,
                    default: properties
                        .get(&Key::from("default"))
                        .cloned()
                        .unwrap_or(Value::Null),
                    stringable: matches!(
                        properties.get(&Key::from("stringable")),
                        Some(Value::Bool(true))
                    ),
                })
            }),
        );
    }
}

impl PhpObject for EnvClosureArgument {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("default", self.default.clone());
        properties.insert("value", Value::from(self.value.as_str()));
        properties.insert("stringable", Value::Bool(self.stringable));
        properties
    }

    /// `ArgumentTrait::__serialize()`: the properties without the null ones.
    fn magic_serialize(&self) -> Option<PhpArray> {
        let mut data = PhpArray::new();
        for (key, value) in self.properties().iter() {
            if !matches!(value, Value::Null) {
                data.insert(key.clone(), value.clone());
            }
        }
        Some(data)
    }
}

impl From<EnvClosureArgument> for Value {
    fn from(argument: EnvClosureArgument) -> Self {
        object_value(argument)
    }
}
