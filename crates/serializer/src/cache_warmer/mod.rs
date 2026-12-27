//! The `CacheWarmer` namespace.
//!
//! Upstream: none

mod exported_classes;
mod serializer_cache_warmer;

pub use exported_classes::register_exported_classes;
pub use serializer_cache_warmer::{SERIALIZER_CACHE_WARMER, SerializerCacheWarmer};
