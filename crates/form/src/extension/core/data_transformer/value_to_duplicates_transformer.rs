//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\ValueToDuplicatesTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/ValueToDuplicatesTransformer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php::{implode_keys, isset_offset};

/// `ValueToDuplicatesTransformer`: one value under each of the keys, and
/// back when all of them hold the same value.
#[derive(Debug, Clone, Default)]
pub struct ValueToDuplicatesTransformer {
    keys: Vec<Key>,
}

impl ValueToDuplicatesTransformer {
    /// `new ValueToDuplicatesTransformer($keys)`.
    pub const fn new(keys: Vec<Key>) -> Self {
        Self { keys }
    }
}

impl DataTransformerInterface for ValueToDuplicatesTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        let mut result = PhpArray::new();
        for key in &self.keys {
            result.insert(key.clone(), value.clone());
        }
        Ok(Value::from(result))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let Value::Array(array) = value else {
            return Err(Error::transformation_failed("Expected an array."));
        };

        // `current($array)`: the first element, or false when empty.
        let result = array.first().map_or(Value::Bool(false), |(_, v)| v.clone());
        let mut empty_keys = Vec::new();

        for key in &self.keys {
            match isset_offset(value, key) {
                Some(Value::Bool(false)) | None => empty_keys.push(key.clone()),
                Some(Value::Array(a)) if a.is_empty() => empty_keys.push(key.clone()),
                Some(element) => {
                    if !element.identical(&result) {
                        return Err(Error::transformation_failed(
                            "All values in the array should be the same.",
                        ));
                    }
                }
            }
        }

        if !empty_keys.is_empty() {
            if empty_keys.len() == self.keys.len() {
                // All keys empty
                return Ok(Value::Null);
            }

            return Err(Error::transformation_failed(format!(
                "The keys \"{}\" should not be empty.",
                implode_keys(&empty_keys)
            )));
        }

        Ok(result)
    }
}
