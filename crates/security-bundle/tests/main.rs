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
// Other crates' tests share files of this directory: they name this crate
// by its dependency key.
extern crate php2rs_rustfony_security_bundle as symfony_security_bundle;

mod abstract_factory_test;
mod application_objects;
mod cache_warmer;
mod command;
mod compiler;
mod complete_configuration;
mod controller;
mod data_collector;
mod debug;
mod definitions;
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
mod objects_by_name;
mod oidc_factory_test;
mod passes_recorded;
mod remember_me;
mod routes;
mod routing;
mod security;
mod security_bundle_test;
mod security_extension_test;
mod security_test;
mod services_by_name;
