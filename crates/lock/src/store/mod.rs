//! The stores.
//!
//! Upstream: none

pub mod combined_store;
pub mod expiring_store_trait;
pub mod flock_store;
pub mod in_memory_store;
pub mod null_store;
#[cfg(feature = "redis")]
pub mod redis_store;
pub mod semaphore_store;
pub mod store_factory;

pub use combined_store::CombinedStore;
pub use flock_store::FlockStore;
pub use in_memory_store::InMemoryStore;
pub use null_store::NullStore;
#[cfg(feature = "redis")]
pub use redis_store::RedisStore;
pub use semaphore_store::SemaphoreStore;
pub use store_factory::StoreFactory;
