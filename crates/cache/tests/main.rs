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

mod abstract_adapter_create_adapter_test;
mod abstract_adapter_create_system_cache_test;
mod abstract_pdo_adapter_test_case;
mod abstract_redis_session_handler_test_case;
mod adapter_test_case;
mod apcu_adapter_test;
mod array_adapter;
mod cache_bundle_test;
mod cache_collector_pass_test;
mod cache_data_collector_test;
mod cache_item;
mod cache_pool_clearer_pass_test;
mod cache_pool_pass_test;
mod cache_pool_pruner_pass_test;
mod chain_adapter_early_expiration_test;
mod chain_adapter_test;
mod command;
mod contracts_trait_test;
mod couchbase_collection_adapter_test;
mod default_marshaller_test;
mod deflate_marshaller_test;
mod dependency_injection;
mod doctrine_dbal_adapter_test;
mod doctrine_dbal_servers_test;
mod doctrine_dbal_services_test;
mod early_expiration;
mod early_expiration_dispatcher_test;
mod early_expiration_handler_test;
mod early_expiration_message_test;
mod external_adapter;
mod fastlz_test;
mod filesystem_adapter_test;
mod filesystem_tag_aware_adapter_test;
mod lock_registry_test;
mod max_id_length_adapter_test;
mod memcached_adapter_test;
mod memcached_session_handler_test;
mod mongo_db_adapter_dsn_test;
mod mongo_db_adapter_test;
mod mongo_db_tag_aware_adapter_test;
mod namespaced_proxy_adapter_test;
mod null_adapter;
mod objects_by_name;
mod pdo_adapter_test;
mod pdo_servers_test;
mod pdo_tag_aware_adapter_test;
mod php;
mod php_array_adapter_test;
mod php_array_adapter_with_fallback_test;
mod php_couchbase_test;
mod php_files_adapter_append_only_test;
mod php_files_adapter_objects;
mod php_files_adapter_recorded;
mod php_files_adapter_test;
mod php_memcached_test;
mod pool_services_test;
mod pool_stub;
mod predis_adapter_sentinel_test;
mod predis_adapter_test;
mod predis_cluster_adapter_test;
mod predis_cluster_session_handler_test;
mod predis_redis_cluster_adapter_test;
mod predis_redis_replication_adapter_test;
mod predis_replication_adapter_test;
mod predis_session_handler_test;
mod predis_tag_aware_adapter_test;
mod predis_tag_aware_cluster_adapter_test;
mod predis_tag_aware_replication_adapter_test;
mod proxy_adapter_and_redis_adapter_test;
mod proxy_adapter_test;
mod psr16_adapter_test;
mod psr16_cache_proxy_test;
mod psr16_cache_test;
mod redis_adapter_sentinel_test;
mod redis_adapter_test;
mod redis_array_adapter_test;
mod redis_array_session_handler_test;
mod redis_cluster_adapter_test;
mod redis_cluster_session_handler_test;
mod redis_session_handler_test;
mod redis_tag_aware_adapter_policy_test;
mod redis_tag_aware_adapter_test;
mod redis_tag_aware_array_adapter_test;
mod redis_tag_aware_cluster_adapter_test;
mod redis_tag_aware_prune_test_trait;
mod redis_tls_test;
mod redis_trait_tcp_keepalive_test;
mod redis_trait_test;
mod reset_adapters;
mod session_handler_factory_test;
mod sodium_marshaller_test;
mod tag_aware_adapter_test;
mod tag_aware_and_proxy_adapter_integration_test;
mod tag_aware_test_trait;
mod traceable_adapter_early_expiration_test;
mod traceable_adapter_test;
mod traceable_tag_aware_adapter_test;
