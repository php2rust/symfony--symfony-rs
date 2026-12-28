//! Port of Symfony\Component\Translation\Loader\ArrayLoader.php: messages
//! from a PHP array, nested keys joined with `.`, `null` values left out.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/ArrayLoader.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::LoaderInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// `ArrayLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArrayLoader;

impl ArrayLoader {
    /// `load($resource, $locale, $domain)` of an array.
    pub fn load_array(resource: &PhpArray, locale: &[u8], domain: &[u8]) -> MessageCatalogue {
        let messages = flatten(resource);
        let catalogue = MessageCatalogue::new(locale, PhpArray::new());
        catalogue.add(&messages, domain);
        catalogue
    }
}

/// `"$key.$k"` as PHP builds it from two array keys.
fn joined(key: &Key, k: &Key) -> Key {
    let mut bytes = key_bytes(key);
    bytes.push(b'.');
    bytes.extend_from_slice(&key_bytes(k));
    Key::from_bytes(&bytes)
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `flatten()`: nested arrays joined with `.`; `null` values left out.
fn flatten(messages: &PhpArray) -> PhpArray {
    let mut result = PhpArray::new();
    for (key, value) in messages.iter() {
        match value {
            Value::Array(inner) => {
                for (k, v) in flatten(inner).iter() {
                    if !v.is_null() {
                        result.insert(joined(key, k), v.clone());
                    }
                }
            }
            Value::Null => {}
            other => result.insert(key.clone(), other.clone()),
        }
    }
    result
}

impl LoaderInterface for ArrayLoader {
    /// A string is not an array: `flatten()`'s `TypeError`.
    fn load(
        &self,
        _resource: &[u8],
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        Err(type_error("string"))
    }

    fn load_value(
        &self,
        resource: &Value,
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        match resource {
            Value::Array(array) => Ok(Self::load_array(array, locale, domain)),
            other => Err(type_error(&other.debug_type())),
        }
    }
}

fn type_error(given: &str) -> Error {
    Error::new(
        Class::TypeError,
        format!(
            "Symfony\\Component\\Translation\\Loader\\ArrayLoader::flatten(): Argument #1 ($messages) must be of type array, {given} given"
        ),
    )
}
