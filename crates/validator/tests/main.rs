//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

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
mod php;
mod resources;
mod test;
mod util;
mod validation_test;
mod validator;
mod validator_builder_test;
mod violation;
