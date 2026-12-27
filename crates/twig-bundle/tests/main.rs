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

// The recorders' dump of a container, shared with symfony-framework-bundle's
// tests: the same recorder makes both crates' vectors.
mod attribute_extension_pass;
mod bridge_services_test;
mod configuration_test;
mod controller;
#[path = "../../framework-bundle/tests/dump.rs"]
mod dump;
mod extension_pass_test;
mod extension_recorded;
mod form_services_test;
mod form_themes_warmup_test;
mod functional;
mod lazy_extension_pass_test;
mod lazy_extension_test;
mod lint_command_test;
mod moved_classes_test;
mod safe_class_pass_test;
mod service_files_recorded;
mod services_test;
mod template_cache_warmer;
mod template_iterator_test;
mod template_route_processor_test;
mod template_route_test;
mod twig_bundle;
mod twig_environment_pass_test;
mod twig_extension_test;
mod twig_loader_pass_test;
