//! The `CacheWarmer` namespace: the warmers that 8.2 moved to the
//! components, under their old path ([`crate::moved_classes`]).
//!
//! Upstream: none

pub use symfony_cache::cache_warmer::abstract_php_file_cache_warmer;
pub use symfony_cache::cache_warmer::cache_pool_clearer_cache_warmer::CachePoolClearerCacheWarmer;
pub use symfony_routing::router_cache_warmer::RouterCacheWarmer;
pub use symfony_serializer::cache_warmer::SerializerCacheWarmer;
pub use symfony_translation::translations_cache_warmer::TranslationsCacheWarmer;
pub use symfony_validator::cache_warmer::ValidatorCacheWarmer;
