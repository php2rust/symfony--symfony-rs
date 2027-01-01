//! Port of symfony/cache: [`CacheItem`], the component's exceptions, the
//! adapter interfaces, [`ArrayAdapter`], [`NullAdapter`], [`PhpArrayAdapter`],
//! [`PhpFilesAdapter`], [`FilesystemAdapter`] with [`DefaultMarshaller`], [`TagAwareAdapter`],
//! [`ProxyAdapter`], [`ChainAdapter`], [`TraceableAdapter`], and the
//! `ResettableInterface` and
//! `PruneableInterface` markers.
//!
//! Keys are PHP strings (bytes), values php-value `Value`s, errors psr-cache
//! `Throwable`s (an [`exception::Exception`] for the component's own).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache ResettableInterface.php PruneableInterface.php

#![forbid(unsafe_code)]

pub mod abstract_adapter;
pub mod abstract_tag_aware_adapter;
pub mod adapter;
pub mod apcu_adapter;
pub mod array_adapter;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod cache_item;
#[cfg(feature = "dependency-injection")]
pub mod cache_warmer;
pub mod chain_adapter;
#[cfg(feature = "dependency-injection")]
pub mod command;
pub mod connection;
mod contracts_trait;
#[cfg(feature = "couchbase")]
pub mod couchbase_collection_adapter;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod deflate_marshaller;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
#[cfg(feature = "doctrine-dbal")]
pub mod doctrine_dbal_adapter;
pub mod exception;
pub mod fastlz;
pub mod filesystem_adapter;
pub mod filesystem_common;
pub mod filesystem_tag_aware_adapter;
pub mod lock_registry;
pub mod marshaller;
#[cfg(feature = "memcached")]
pub mod memcached_adapter;
#[cfg(feature = "messenger")]
pub mod messenger;
#[cfg(feature = "mongodb")]
pub mod mongo_db_adapter;
#[cfg(feature = "mongodb")]
pub mod mongo_db_tag_aware_adapter;
#[cfg(feature = "mongodb")]
mod mongo_db_trait;
pub mod null_adapter;
pub mod object_methods;
pub mod parameter_normalizer;
#[cfg(feature = "pdo")]
pub mod pdo_adapter;
#[cfg(feature = "pdo")]
pub mod pdo_tag_aware_adapter;
pub mod php_apcu;
pub mod php_array_adapter;
#[cfg(feature = "couchbase")]
pub mod php_couchbase;
pub mod php_files_adapter;
#[cfg(feature = "memcached")]
pub mod php_memcached;
#[cfg(feature = "redis")]
pub mod php_redis;
#[cfg(feature = "redis")]
pub mod php_redis_cluster;
pub mod proxy_adapter;
#[cfg(feature = "simple-cache")]
pub mod psr16_adapter;
#[cfg(feature = "simple-cache")]
pub mod psr16_cache;
#[cfg(feature = "redis")]
pub mod redis_adapter;
#[cfg(feature = "redis")]
pub mod redis_tag_aware_adapter;
#[cfg(feature = "redis")]
pub mod redis_trait;
#[cfg(feature = "session")]
pub mod session;
#[cfg(feature = "sodium")]
pub mod sodium_marshaller;
pub mod tag_aware_adapter;
pub mod tag_aware_marshaller;
pub mod traceable_adapter;
pub mod value_wrapper;

pub use abstract_adapter::AbstractAdapter;
pub use adapter::{AdapterInterface, TagAwareAdapterInterface};
pub use array_adapter::ArrayAdapter;
pub use cache_item::CacheItem;
pub use chain_adapter::ChainAdapter;
pub use contracts_trait::{
    CallbackWrapper, CallbackWrapperObject, ChainAdapterCallback, WrapperContext,
};
pub use exception::Exception;
pub use filesystem_adapter::FilesystemAdapter;
pub use filesystem_tag_aware_adapter::FilesystemTagAwareAdapter;
pub use marshaller::{DefaultMarshaller, MarshallerInterface};
pub use null_adapter::NullAdapter;
pub use object_methods::CacheItemObject;
pub use php_array_adapter::PhpArrayAdapter;
pub use php_files_adapter::PhpFilesAdapter;
pub use proxy_adapter::ProxyAdapter;
pub use tag_aware_adapter::TagAwareAdapter;
pub use tag_aware_marshaller::TagAwareMarshaller;
pub use traceable_adapter::{TraceableAdapter, TraceableTagAwareAdapter};

/// `ResettableInterface` (symfony/service-contracts' `ResetInterface`):
/// a pool that can be reset to its initial state.
pub trait ResettableInterface {
    /// `reset()`.
    fn reset(&self);

    /// `reset($shutdown)`: `shutdown` is whether the pool is being shut
    /// down. A pool whose `reset()` has no argument ignores the flag.
    fn reset_with(&self, _shutdown: bool) {
        self.reset();
    }

    /// `$pool instanceof ShutdownInterface` (symfony/service-contracts):
    /// the pools that wrap another one forward the flag only to these.
    fn is_shutdown_aware(&self) -> bool {
        false
    }
}

/// `PruneableInterface`: a pool that can delete its expired items.
pub trait PruneableInterface {
    /// `prune()`: `true` on success.
    fn prune(&self) -> bool;
}
