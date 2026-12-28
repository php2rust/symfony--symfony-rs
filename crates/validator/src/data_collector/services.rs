//! The `data_collector.validator` service of `FrameworkBundle`'s
//! `validator_debug.php` in a booted container: a
//! [`ValidatorDataCollector`] over `debug.validator`, and its read-back
//! from a profiler storage.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::services::{
    LATE_COLLECTOR, collector_value, register_collector_class,
};

use super::validator_data_collector::{CLASS, ValidatorDataCollector};
use crate::dependency_injection::validator_services::{
    TRACEABLE_VALIDATOR, TraceableValidatorObject,
};

/// `new ValidatorDataCollector($validator)`.
fn construct(arguments: &PhpArray) -> Result<Value, Error> {
    let given = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("validator")))
        .cloned()
        .unwrap_or(Value::Null);
    let validator = TraceableValidatorObject::of(&given).ok_or_else(|| {
        Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{CLASS}::__construct(): Argument #1 ($validator) must be of type {TRACEABLE_VALIDATOR}, {} given",
                given.debug_type()
            ),
        )
    })?;
    Ok(collector_value(
        CLASS,
        collector(Box::new(ValidatorDataCollector::new(validator))),
        LATE_COLLECTOR,
        Vec::new(),
        None,
    ))
}

/// Gives the registry the constructor of `ValidatorDataCollector`, and
/// lets profiler storages read it back.
pub fn register_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(construct);
    registry.add_class(metadata);
    register_collector_class(
        CLASS,
        Arc::new(|data| Box::new(ValidatorDataCollector::from_serialized(data))),
    );
}
