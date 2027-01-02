//! The integration tests, as one binary.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests keep upstream's PHPUnit names and fail by panicking"
)]

mod code_extension_test;
mod collector_panels_test;
mod configuration_test;
mod content_security_policy_handler_test;
mod icon_test;
mod mailer_panel_test;
mod messenger_panel_test;
mod minify_test;
mod panel_caller_excerpt_test;
mod named_functions_test;
mod panel_macro_calls_test;
mod profiler_controller_kernel_test;
mod profiler_controller_test;
mod profiler_link_log_listener_test;
mod router_controller_test;
#[path = "../../security-bundle/tests/routes.rs"]
mod security_routes;
mod security_toolbar_test;
mod support;
mod template_manager_test;
mod web_debug_toolbar_listener_test;
mod web_debug_toolbar_streamed_response_listener_test;
mod web_profiler_bundle_kernel;
mod web_profiler_extension_di_test;
mod web_profiler_extension_test;
mod workflow_panel_test;
