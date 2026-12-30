//! Tests of symfony-doctrine-bridge: the upstream tests, ported. One
//! binary; each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod argument_resolver;
mod cache_warmer;
mod console;
mod container_aware_event_manager_test;
mod data_collector;
mod dependency_injection;
mod doctrine_caster_test;
mod doctrine_test_helper;
mod entity_classes_test;
mod entity_property_writer_test;
mod entity_resolver_mocks;
mod form;
mod id_generator;
mod manager_registry_test;
mod messenger;
mod middleware;
mod mocks;
mod object_mapper;
mod schema_listener;
mod security;
mod serializer;
mod types;
mod user_classes;
mod validator;
