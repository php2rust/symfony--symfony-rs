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

mod class_def;
mod command;
mod common;
mod constraint_test;
mod constraint_validator_factory_test;
mod constraint_validator_test;
mod constraint_violation_list_test;
mod constraint_violation_test;
mod constraints;
mod container_constraint_validator_factory_test;
mod data_collector;
mod dependency_injection;
mod exception;
mod fixtures;
mod mapping;
mod objects_by_name;
mod php;
mod resources;
mod test;
mod util;
mod validation_bundle_test;
mod validation_test;
mod validator;
mod validator_builder_test;
mod validator_cache_warmer_test;
mod violation;
mod violation_objects_recorded;
