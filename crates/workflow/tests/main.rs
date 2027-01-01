//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod arc_test;
mod attribute;
#[cfg(feature = "console")]
mod command;
#[cfg(all(feature = "data-collector", feature = "security"))]
mod data_collector;
mod debug;
mod definition_builder_test;
mod definition_test;
#[cfg(feature = "dependency-injection")]
mod dependency_injection;
mod dumper;
mod event;
mod event_listener;
mod fixtures;
mod in_memory_metadata_store_test;
mod instance_of_support_strategy_test;
mod marking_test;
mod method_marking_store_test;
mod objects_by_name;
mod properties_marking_store_test;
mod registry_test;
mod state_machine_test;
mod transition_test;
mod validator;
mod workflow_builder;
#[cfg(all(
    feature = "dependency-injection",
    feature = "console",
    feature = "data-collector",
    feature = "security"
))]
mod workflow_bundle_test;
mod workflow_test;
mod workflow_trait_test;
