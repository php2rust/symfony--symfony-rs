//! The semaphore stores.
//!
//! Upstream: none

#[cfg(feature = "lock")]
pub mod lock_store;
#[cfg(feature = "redis")]
pub mod redis_store;
pub mod store_factory;

#[cfg(feature = "lock")]
pub use lock_store::LockStore;
#[cfg(feature = "redis")]
pub use redis_store::RedisStore;
pub use store_factory::StoreFactory;
