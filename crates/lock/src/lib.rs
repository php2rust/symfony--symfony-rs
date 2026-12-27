//! Port of the symfony/lock component. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
pub mod key;
pub mod lock;
pub mod lock_factory;
pub mod lock_interface;
#[cfg(feature = "console")]
pub mod lockable_trait;
/// ext-mongodb's `MongoDB\Driver\Manager` (feature `mongodb`): the
/// workspace's `symfony-php-mongodb`.
#[cfg(feature = "mongodb")]
pub use symfony_php_mongodb as mongodb;
pub mod no_lock;
/// PHP's `\PDO` (feature `pdo`): the workspace's `symfony-php-pdo`.
#[cfg(feature = "pdo")]
pub use symfony_php_pdo as pdo;
#[cfg(feature = "http-kernel")]
mod http_kernel;
pub mod persisting_store_interface;
pub mod php;
#[cfg(feature = "rate-limiter")]
mod rate_limiter;
#[cfg(feature = "serializer")]
pub mod serializer;
pub mod store;
pub mod strategy;
#[cfg(feature = "zookeeper")]
pub mod zookeeper;

pub use exception::{Exception, ExceptionClass};
pub use key::Key;
pub use lock::{Lock, Logger, Store};
pub use lock_factory::LockFactory;
pub use lock_interface::{LockInterface, SharedLockInterface};
pub use no_lock::NoLock;
pub use persisting_store_interface::{
    BlockingSharedLockStoreInterface, BlockingStoreInterface, CloseableStore,
    PersistingStoreInterface, SharedLockStoreInterface,
};
