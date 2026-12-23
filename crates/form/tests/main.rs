//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

// The macros of `common` are used by the modules after it.
#[macro_use]
mod common;

mod abstract_extension_test;
mod abstract_request_handler_test_case;
mod button_builder_test;
mod button_test;
mod callable;
mod callback_transformer_test;
mod choice_list;
mod command;
mod compound_form_performance_test;
mod compound_form_test;
mod console;
mod dependency_injection;
mod enum_form_type_guesser_test;
mod extension;
mod fixtures;
mod flow;
mod form_builder_test;
mod form_config_test;
mod form_error_iterator_test;
mod form_factory_builder_test;
mod form_factory_test;
mod form_registry_test;
mod form_renderer_csrf_test;
mod form_renderer_test;
mod form_view_object;
mod guess;
mod missing_data_handler_test;
mod mocks;
mod native_request_handler_test;
mod resolved_form_type_test;
mod resources;
mod simple_form_test;
mod util;
