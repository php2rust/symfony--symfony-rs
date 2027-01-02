//! The cache component's container integration (`DependencyInjection/`):
//! the compiler passes that configure the `cache.pool` services, and the
//! class metadata of the system cache pools ([`register_classes`]).
//!
//! Upstream: none

mod cache_collector_pass;
mod cache_pool_clearer_pass;
mod cache_pool_pass;
mod cache_pool_pruner_pass;
pub mod connection_services;
#[cfg(feature = "data-collector")]
pub mod data_collector_services;
#[cfg(feature = "doctrine-dbal")]
pub mod doctrine_dbal_services;
#[cfg(feature = "pdo")]
pub mod pdo_services;
pub mod pool_services;
#[cfg(feature = "redis")]
pub mod redis_services;
mod system_cache;

pub use cache_collector_pass::CacheCollectorPass;
pub use cache_pool_clearer_pass::CachePoolClearerPass;
pub(crate) use cache_pool_pass::APP_SERVICES;
pub use cache_pool_pass::CachePoolPass;
pub use cache_pool_pruner_pass::CachePoolPrunerPass;
#[cfg(feature = "data-collector")]
pub use data_collector_services::{TraceableAdapterObject, TraceableTagAwareAdapterObject};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use system_cache::{TagAwarePool, pool_of, register_classes, tag_aware_pool_of};

/// `PruneableInterface::class`.
pub(crate) const PRUNEABLE_INTERFACE: &str = "Symfony\\Component\\Cache\\PruneableInterface";

/// `$array[0]` of a tag's attribute sets, as an array (`[]` when absent).
pub(crate) fn first_attributes(tags: &PhpArray) -> PhpArray {
    tags.get(&Key::Int(0))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `$attributes[$name] ?? null`, `null` for a `null` value too.
pub(crate) fn attribute(attributes: &PhpArray, name: &str) -> Option<Value> {
    attributes
        .get(&Key::from(name))
        .filter(|v| !v.is_null())
        .cloned()
}

/// `(string) $value` of an id: a string, or a `Reference`'s id.
pub(crate) fn id_string(value: &Value) -> String {
    symfony_dependency_injection::Reference::from_value(value).map_or_else(
        || {
            value
                .as_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        },
        ToString::to_string,
    )
}
