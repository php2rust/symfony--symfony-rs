//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\ArrayToPartsTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/ArrayToPartsTransformer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php::{implode_keys, isset_offset};

/// `ArrayToPartsTransformer`: splits an array into parts, each with the
/// original keys that the part mapping gives it.
#[derive(Debug, Clone, Default)]
pub struct ArrayToPartsTransformer {
    part_mapping: Vec<(Key, Vec<Key>)>,
}

impl ArrayToPartsTransformer {
    /// `new ArrayToPartsTransformer($partMapping)`: each part key with its
    /// original keys, in the mapping's order.
    pub const fn new(part_mapping: Vec<(Key, Vec<Key>)>) -> Self {
        Self { part_mapping }
    }
}

impl DataTransformerInterface for ArrayToPartsTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        let array = match value {
            Value::Null => PhpArray::new(),
            Value::Array(array) => array.clone(),
            _ => return Err(Error::transformation_failed("Expected an array.")),
        };

        let mut result = PhpArray::new();
        for (part_key, original_keys) in &self.part_mapping {
            if array.is_empty() {
                result.insert(part_key.clone(), Value::Null);
            } else {
                let mut part = PhpArray::new();
                for (key, value) in array.iter() {
                    if original_keys.contains(key) {
                        part.insert(key.clone(), value.clone());
                    }
                }
                result.insert(part_key.clone(), Value::from(part));
            }
        }

        Ok(Value::from(result))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let Value::Array(array) = value else {
            return Err(Error::transformation_failed("Expected an array."));
        };

        let mut result = PhpArray::new();
        let mut empty_keys = Vec::new();

        for (part_key, original_keys) in &self.part_mapping {
            match array.get(part_key).filter(|part| part.is_truthy()) {
                Some(part) => {
                    for original_key in original_keys {
                        if let Some(value) = isset_offset(part, original_key) {
                            result.insert(original_key.clone(), value);
                        }
                    }
                }
                None => empty_keys.push(part_key.clone()),
            }
        }

        if !empty_keys.is_empty() {
            if empty_keys.len() == self.part_mapping.len() {
                // All parts empty
                return Ok(Value::Null);
            }

            return Err(Error::transformation_failed(format!(
                "The keys \"{}\" should not be empty.",
                implode_keys(&empty_keys)
            )));
        }

        Ok(Value::from(result))
    }
}
