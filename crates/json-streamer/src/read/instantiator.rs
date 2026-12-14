//! Port of symfony/json-streamer Read/Instantiator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Instantiator.php

use php_value::{Object, Value};

use crate::exception::Previous;
use crate::{Error, Result};

/// `catch (\TypeError $e) { throw new UnexpectedValueException(
/// $e->getMessage(), previous: $e); }` around a property write.
pub(crate) fn write_property(object: &Object, name: &str, value: Value) -> Result<()> {
    type_error_as_unexpected_value(php_value::reflection::engine::write_property(
        object, name, value,
    ))
}

/// [`write_property`] from a file with `declare(strict_types=1)` (the
/// generated stream readers): no scalar is converted.
pub(crate) fn write_property_strict(object: &Object, name: &str, value: Value) -> Result<()> {
    type_error_as_unexpected_value(php_value::reflection::engine::write_property_strict(
        object, name, value,
    ))
}

fn type_error_as_unexpected_value(
    result: std::result::Result<(), php_value::Thrown>,
) -> Result<()> {
    result.map_err(|thrown| {
        if thrown.class == "TypeError" {
            Error::unexpected_value(thrown.message.to_string_lossy().into_owned())
                .with_previous(Previous::Thrown(thrown))
        } else {
            Error::php(thrown)
        }
    })
}

/// Instantiates a new object and sets its properties: the class must have
/// a constructor without required parameters, and the properties must be
/// public.
#[derive(Debug, Clone, Copy, Default)]
pub struct Instantiator;

impl Instantiator {
    /// `instantiate($className, $properties)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedValueException` for a value of the wrong type, and what
    /// the class (its constructor, a property hook) throws.
    pub fn instantiate(class_name: &str, properties: Vec<(String, Value)>) -> Result<Object> {
        let object = symfony_php_classes::new_instance(class_name, &[]).map_err(Error::php)?;
        for (name, value) in properties {
            write_property(&object, &name, value)?;
        }
        Ok(object)
    }
}
