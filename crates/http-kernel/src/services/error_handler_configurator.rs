//! `debug.error_handler_configurator` as a service: the container gives the
//! configurator, and the program configures its error handler with it, as
//! `FrameworkBundle::boot()` does in PHP.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_error_handler::engine::E_ALL;
use symfony_error_handler::error_handler::{Levels, Logger};

use super::{add, argument, type_error};
use crate::attribute::log_level;
use crate::debug::error_handler_configurator::ErrorHandlerConfigurator;

/// `ErrorHandlerConfigurator::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Debug\\ErrorHandlerConfigurator";

#[derive(Debug)]
struct ConfiguratorObject(Arc<ErrorHandlerConfigurator>);

impl PhpObject for ConfiguratorObject {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The configurator that the service `value` holds.
#[must_use]
pub fn error_handler_configurator_of(value: &Value) -> Option<Arc<ErrorHandlerConfigurator>> {
    let object = value.as_object()?.downcast_ref::<ConfiguratorObject>()?;
    Some(Arc::clone(&object.0))
}

/// Declares the constructor to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, CLASS, |arguments| {
        let is_true = |position, name| match argument(arguments, position, name) {
            Value::Null => true,
            value => value.is_truthy(),
        };
        let throw_at = match arguments.get(&Key::Int(2)) {
            None => Some(E_ALL),
            Some(Value::Int(throw_at)) => Some(*throw_at),
            Some(_) => None,
        };
        let configurator = ErrorHandlerConfigurator::new(
            logger(arguments, 0, "logger")?,
            levels(&argument(arguments, 1, "levels"))?,
            throw_at,
            is_true(3, "scream"),
            is_true(4, "scope"),
            logger(arguments, 5, "deprecationLogger")?,
        );
        Ok(Value::Object(Arc::new(ConfiguratorObject(Arc::new(
            configurator,
        )))))
    });
}

/// A `?LoggerInterface` argument.
fn logger(arguments: &PhpArray, position: i64, name: &str) -> Result<Option<Logger>> {
    let value = argument(arguments, position, name);
    if value.is_null() {
        return Ok(None);
    }
    logger_of(&value)
        .map(Some)
        .ok_or_else(|| type_error(CLASS, position, name, "?Psr\\Log\\LoggerInterface", &value))
}

/// `array|int|null $levels`.
fn levels(value: &Value) -> Result<Option<Levels>> {
    match value {
        Value::Null => Ok(None),
        Value::Int(mask) => Ok(Some(Levels::Mask(*mask))),
        Value::Array(map) => map
            .iter()
            .map(|(key, level)| {
                level
                    .to_php_string()
                    .and_then(|level| log_level(&level.to_string_lossy()))
                    .and_then(|level| Some((key.as_int()?, level)))
            })
            .collect::<Option<_>>()
            .map(|levels| Some(Levels::Map(levels)))
            .ok_or_else(|| {
                let of = "a map from error types to log levels";
                type_error(CLASS, 1, "levels", of, value)
            }),
        _ => Err(type_error(CLASS, 1, "levels", "array|int|null", value)),
    }
}
