//! Port of Symfony\Component\Translation\Loader\ArrayLoader.php: messages
//! from a PHP array, nested keys joined with dots.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/ArrayLoader.php

use php_value::{Key, PhpArray, Value};

use super::xliff_file_loader::LoaderInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// `ArrayLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArrayLoader;

impl LoaderInterface for ArrayLoader {
    fn load(
        &self,
        resource: &Value,
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let Value::Array(resource) = resource else {
            return Err(Error::new(
                Class::TypeError,
                format!(
                    "Symfony\\Component\\Translation\\Loader\\ArrayLoader::flatten(): Argument #1 ($messages) must be of type array, {} given",
                    resource.debug_type()
                ),
            ));
        };
        let resource = flatten(resource);
        let catalogue = MessageCatalogue::new(locale, PhpArray::new());
        catalogue.add(&resource, domain);

        Ok(catalogue)
    }
}

/// Flattens an nested array of translations.
///
/// The scheme used is:
/// `'key' => ['key2' => ['key3' => 'value']]`
/// Becomes:
/// `'key.key2.key3' => 'value'`
fn flatten(messages: &PhpArray) -> PhpArray {
    let mut result = PhpArray::new();
    for (key, value) in messages.iter() {
        if let Value::Array(nested) = value {
            for (k, v) in flatten(nested).iter() {
                if !matches!(v, Value::Null) {
                    let mut joined = key.bytes().into_owned();
                    joined.push(b'.');
                    joined.extend_from_slice(&k.bytes());
                    result.insert(Key::from_bytes(&joined), v.clone());
                }
            }
        } else if !matches!(value, Value::Null) {
            result.insert(key.clone(), value.clone());
        }
    }

    result
}
