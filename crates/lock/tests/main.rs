//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

// Other crates' tests share files of this directory: they name this crate
// by its dependency key.
extern crate php2rs_rustfony_lock as symfony_lock;

mod abstract_redis_store_test_case;
mod abstract_store_test_case;
mod blocking_store_test_trait;
mod bundle;
mod combined_store_test;
mod consensus_strategy_test;
mod database_support;
#[cfg(feature = "dependency-injection")]
mod dependency_injection_test;
mod doctrine_dbal_mysql_store_test;
mod doctrine_dbal_postgre_sql_store_test;
mod doctrine_dbal_store_test;
mod expiring_store_test_trait;
mod flock_store_remove_on_release_test;
mod flock_store_test;
mod fresh_key_test_trait;
mod in_memory_store_test;
mod key_test;
mod lock_factory_test;
mod lock_key_normalizer_test;
mod lock_test;
mod lockable_trait_test;
mod memcached_store_test;
mod mongo_db_store_dsn_test;
mod mongo_db_store_factory_test;
mod mongo_db_store_test;
mod mysql_daylight_saving_time_test_trait;
mod mysql_store_test;
mod null_store_test;
mod pdo_store_test;
mod postgre_sql_store_test;
mod predis_store_with_exceptions_test;
mod predis_store_without_exceptions_test;
mod redis_array_store_test;
mod redis_cluster_store_test;
mod redis_proxy_store_factory_test;
mod redis_store_test;
mod shared_lock_store_test_trait;
mod store_factory_test;
mod support;
mod unanimous_strategy_test;
mod unserializable_test_trait;
mod zookeeper_store_connection_test;
mod zookeeper_store_factory_test;
mod zookeeper_store_test;
