//! The `data_collector.translation` service of `FrameworkBundle`'s
//! `translation_debug.php` in a booted container: a
//! [`TranslationDataCollector`] over `translator.data_collector`, and its
//! read-back from a profiler storage.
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

use super::translation_data_collector::TranslationDataCollector;
use crate::data_collector_translator::TranslatorBag;
use crate::dependency_injection::services::{DATA_COLLECTOR_TRANSLATOR, translator_bag_of};

/// `new TranslationDataCollector($translator)`.
fn construct(arguments: &PhpArray) -> Result<Value, Error> {
    let class = TranslationDataCollector::CLASS;
    let given = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("translator")))
        .cloned()
        .unwrap_or_default();
    let translator = translator_bag_of(&given)
        .and_then(TranslatorBag::data_collector_translator)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{class}::__construct(): Argument #1 ($translator) must be of type {DATA_COLLECTOR_TRANSLATOR}, {} given",
                    given.debug_type()
                ),
            )
        })?;
    Ok(collector_value(
        class,
        collector(Box::new(TranslationDataCollector::new(translator))),
        LATE_COLLECTOR,
        Vec::new(),
        None,
    ))
}

/// Gives the registry the constructor of `TranslationDataCollector`, and
/// lets profiler storages read it back.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = TranslationDataCollector::CLASS;
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(construct);
    registry.add_class(metadata);
    register_collector_class(
        class,
        Arc::new(|data| Box::new(TranslationDataCollector::from_serialized(data))),
    );
}
