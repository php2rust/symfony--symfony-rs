//! The `CacheWarmer` namespace: what the cache warmers share that write
//! the PHP file of a [`crate::php_array_adapter::PhpArrayAdapter`], and
//! the export of `TypeInfo`'s types into such a file.
//!
//! Upstream: none

pub mod abstract_php_file_cache_warmer;
pub mod cache_pool_clearer_cache_warmer;
mod exported_types;
pub mod serialize_controller_result_cache_warmer;

pub use exported_types::register_exported_types;
