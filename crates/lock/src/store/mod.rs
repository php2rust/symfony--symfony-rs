//! The stores.
//!
//! Upstream: none

pub mod combined_store;
#[cfg(any(feature = "pdo", feature = "doctrine-dbal"))]
mod connection_registry;
#[cfg(any(feature = "pdo", feature = "doctrine-dbal"))]
pub mod database_table_trait;
#[cfg(feature = "doctrine-dbal")]
pub mod doctrine_dbal_mysql_store;
#[cfg(feature = "doctrine-dbal")]
pub mod doctrine_dbal_postgre_sql_store;
#[cfg(feature = "doctrine-dbal")]
pub mod doctrine_dbal_store;
pub mod expiring_store_trait;
pub mod flock_store;
pub mod in_memory_store;
#[cfg(feature = "memcached")]
pub mod memcached_store;
#[cfg(feature = "mongodb")]
pub mod mongo_db_store;
#[cfg(feature = "pdo")]
pub mod mysql_store;
pub mod null_store;
#[cfg(feature = "pdo")]
pub mod pdo_store;
#[cfg(feature = "pdo")]
pub mod postgre_sql_store;
#[cfg(feature = "redis")]
pub mod redis_store;
pub mod semaphore_store;
pub mod store_factory;
#[cfg(feature = "zookeeper")]
pub mod zookeeper_store;

pub use combined_store::CombinedStore;
#[cfg(feature = "doctrine-dbal")]
pub use doctrine_dbal_mysql_store::DoctrineDbalMysqlStore;
#[cfg(feature = "doctrine-dbal")]
pub use doctrine_dbal_postgre_sql_store::DoctrineDbalPostgreSqlStore;
#[cfg(feature = "doctrine-dbal")]
pub use doctrine_dbal_store::DoctrineDbalStore;
pub use flock_store::FlockStore;
pub use in_memory_store::InMemoryStore;
#[cfg(feature = "memcached")]
pub use memcached_store::MemcachedStore;
#[cfg(feature = "mongodb")]
pub use mongo_db_store::MongoDbStore;
#[cfg(feature = "pdo")]
pub use mysql_store::MysqlStore;
pub use null_store::NullStore;
#[cfg(feature = "pdo")]
pub use pdo_store::PdoStore;
#[cfg(feature = "pdo")]
pub use postgre_sql_store::PostgreSqlStore;
#[cfg(feature = "redis")]
pub use redis_store::RedisStore;
pub use semaphore_store::SemaphoreStore;
pub use store_factory::StoreFactory;
#[cfg(feature = "zookeeper")]
pub use zookeeper_store::ZookeeperStore;
