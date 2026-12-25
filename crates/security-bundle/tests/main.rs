//! The integration tests, as one binary.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    reason = "test names keep upstream's method names for the parity table"
)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

// The recorders' dump of a container, shared with symfony-framework-bundle's
// tests.
mod abstract_factory_test;
mod cache_warmer;
mod command;
mod compiler;
mod complete_configuration;
mod data_collector;
mod debug;
#[path = "../../framework-bundle/tests/dump.rs"]
mod dump;
mod event_listener;
mod extension_recorded;
mod factory;
mod functional;
mod impersonate_url_generator_test;
mod in_memory_factory_test;
mod login_link;
mod main_configuration_test;
mod passes_recorded;
mod remember_me;
mod routing;
mod security;
mod security_extension_test;
mod security_test;
