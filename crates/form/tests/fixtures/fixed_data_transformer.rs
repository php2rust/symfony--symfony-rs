//! Port of Tests/Fixtures/FixedDataTransformer.php.
//!
//! Upstream: symfony/form Tests/Fixtures/FixedDataTransformer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;

/// `FixedDataTransformer`: a fixed mapping of values.
#[derive(Debug, Clone)]
pub struct FixedDataTransformer {
    mapping: PhpArray,
}

impl FixedDataTransformer {
    /// `new FixedDataTransformer($mapping)`.
    pub fn new<const N: usize>(mapping: [(&str, &str); N]) -> Self {
        let mut array = PhpArray::new();
        for (key, value) in mapping {
            array.insert(Key::from_bytes(key.as_bytes()), Value::from(value));
        }
        Self { mapping: array }
    }

    /// `new FixedDataTransformer($mapping)` with any keys and values.
    pub fn from_array(mapping: PhpArray) -> Self {
        Self { mapping }
    }
}

/// `"%s"` of a scalar.
fn display(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl DataTransformerInterface for FixedDataTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        let value = if matches!(value, Value::Null) {
            Value::from("")
        } else {
            value.clone()
        };
        Key::from_value(&value)
            .and_then(|key| self.mapping.get(&key))
            .cloned()
            .ok_or_else(|| {
                Error::transformation_failed(format!(
                    "No mapping for value \"{}\"",
                    display(&value)
                ))
            })
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        self.mapping
            .iter()
            .find(|(_, v)| v.identical(value))
            .map(|(key, _)| key.to_value())
            .ok_or_else(|| {
                Error::transformation_failed(format!(
                    "No reverse mapping for value \"{}\"",
                    display(value)
                ))
            })
    }
}
