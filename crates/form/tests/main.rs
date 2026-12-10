//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

// The macros of `common` are used by the modules after it.
#[macro_use]
mod common;

mod callback_transformer_test;
mod choice_list;
mod compound_form_test;
mod extension;
mod fixtures;
mod form_builder_test;
mod form_config_test;
mod mocks;
mod resolved_form_type_test;
mod simple_form_test;
mod util;
