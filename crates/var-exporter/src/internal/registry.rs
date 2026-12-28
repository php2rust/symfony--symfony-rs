//! Port of Symfony\Component\VarExporter\Internal\Registry.php:
//! `Registry::unserialize()`, which `unserialize()`s the given strings
//! with every class allowed and a class lookup that throws
//! `ClassNotFoundException` for a class that does not exist, so that no
//! `__PHP_Incomplete_Class` object is made. The prototypes and factories of
//! code exported by var-exporter < 8.1 are not ported: such code throws
//! ([`crate::legacy_hydrate`]).
//!
//! The classes that `unserialize()` can create are php-value's ([`Classes`]);
//! `stdClass` is always defined.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter Internal/Registry.php

use php2rs_compatibility_tools::value::constants::Registry as Constants;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use crate::Exception;

/// `Internal\Registry`.
#[derive(Debug, Clone, Copy)]
pub struct Registry;

const REGISTRY: &str = "Symfony\\Component\\VarExporter\\Internal\\Registry";
const CLASS_NOT_FOUND: &str = "Symfony\\Component\\VarExporter\\Exception\\ClassNotFoundException";

impl Registry {
    /// `Registry::unserialize($objects, $serializables)`: `objects` with
    /// each entry of `serializables` unserialized under its key.
    ///
    /// # Errors
    ///
    /// `ClassNotFoundException` (`Class "<class>" not found.`) for a class
    /// that `classes` does not define; what a constructor threw.
    pub fn unserialize(
        mut objects: PhpArray,
        serializables: &PhpArray,
        classes: &Classes,
    ) -> Result<PhpArray, Exception> {
        let constants = Constants::empty();
        // getClassReflector(): the class does not exist
        let lookup = |class: &str| -> Result<(), Thrown> {
            Err(Thrown::new(
                CLASS_NOT_FOUND,
                format!("Class \"{class}\" not found."),
                0,
            ))
        };
        let callback = format!("{REGISTRY}::getClassReflector");
        let unserializer = Unserializer::new(classes, &constants)
            .allow_all()
            .callback(&callback, &lookup);
        for (key, value) in serializables.iter() {
            let Value::String(data) = value else {
                continue;
            };
            let value = unserializer
                .unserialize(data.as_bytes())
                .map_err(|thrown| {
                    let message = thrown.message.to_string_lossy().into_owned();
                    if thrown.class == CLASS_NOT_FOUND {
                        Exception::ClassNotFound(message)
                    } else {
                        Exception::Error(message)
                    }
                })?
                .unwrap_or(Value::Bool(false));
            objects.insert(key.clone(), value);
        }
        Ok(objects)
    }
}
