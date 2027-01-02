//! The integration tests, built as one binary. Each `tests/*.rs` file is a
//! module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod app_variable_test;
#[cfg(feature = "emoji")]
mod attribute_declarations_test;
mod callables;
mod command;
mod dump_extension_test;
#[cfg(feature = "emoji")]
mod emoji_extension_test;
mod engine;
mod error_renderer;
mod event_listener;
mod expression_extension_test;
mod form;
mod form_extension_field_helpers_test;
mod form_extension_flow_helpers_test;
mod form_flow_fixtures;
mod handler_profiler_recorded;
mod html_sanitizer_extension_test;
mod http_foundation_extension_test;
mod http_kernel_extension_test;
mod import_map_extension_test;
mod loader_objects_recorded;
mod logout_url_extension_test;
mod mime;
mod named_functions_test;
mod node;
mod node_visitor;
mod objects_by_name;
mod php_extension_recorded;
mod profiler_extension_test;
mod routing_extension_test;
mod security_extension_test;
mod serializer_extension_test;
mod service_test;
mod stopwatch_extension_test;
mod template_wrapper_recorded;
mod token_parser;
mod translation;
mod translation_extension_recorded;
mod translation_extension_test;
mod validator;
mod web_link_extension_test;
mod workflow_extension_test;
