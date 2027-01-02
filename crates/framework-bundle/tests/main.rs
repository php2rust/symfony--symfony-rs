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

// chmod() of the fixture files: Unix permissions.
#[cfg(unix)]
mod about_command_test;
mod annotated_controller_test;
mod api_attributes_test;
mod assets_install_command_test;
mod autowiring_types_test;
mod browser_kit_assertions_trait_test;
mod bundle_paths_test;
mod cache_attribute_listener_test;
mod cache_clear_command_test;
mod cache_pool_clear_functional_test;
mod cache_pool_list_functional_test;
mod cache_pools_test;
mod command_mocks;
mod compiler_passes;
mod config_debug_command_test;
mod config_dump_reference_command_test;
mod configuration_recorded;
mod configuration_test;
mod configure_container_test;
mod console_application_test;
mod console_argument_resolver_test;
mod console_locale_listener_test;
mod console_locale_test;
mod console_profiler_test;
mod container_debug_command_test;
mod container_dump_test;
mod container_lint_command_test;
mod container_services_boot_test;
mod controller;
mod debug_autoconfiguration_command_test;
mod debug_autowiring_command_test;
mod descriptor;
mod dotenv_vault_test;
mod dump;
mod error_handler_web_test_case;
mod error_logger_compiler_pass;
mod error_renderer_test;
mod event_dispatcher_debug_command_test;
mod expression_language_functional_test;
mod extension_recorded;
mod form_validation_recorded;
mod fragment_test;
mod framework_bundle;
mod functional_api_attributes;
mod functional_app;
mod functional_bundle_paths;
mod functional_cache_attribute_controller;
mod functional_client;
mod functional_config_bundles;
mod functional_console_commands;
mod functional_controllers;
mod functional_email_controller;
mod functional_fragment_controller;
mod functional_http_client;
mod functional_notifier;
mod functional_routing_condition_bundle;
mod functional_security_controller;
mod functional_serializer;
mod functional_session_controller;
mod functional_sub_request_controller;
mod functional_test_bundle;
mod functional_uid_controller;
mod held_services;
mod http_cache_test;
mod http_client_test;
mod json_streamer_test;
mod kernel_browser_test;
mod kernel_recorded;
mod kernel_test_case_fresh_cache_test;
mod kernel_test_case_http_cache_test;
mod kernel_test_case_test;
mod mailer_test;
mod messenger_middleware_test;
mod messenger_test;
mod micro_kernel_trait;
mod mime_type_guesser_boot_test;
mod moved_classes_test;
mod notification_test;
mod object_mapper_test;
mod own_router_recorded;
mod passes_vectors;
mod profiler_pass;
mod profiler_test;
mod property_info_test;
mod psr4_routing_test;
mod rate_limiter_functional_test;
mod router_data_collector_test;
mod router_debug_command_test;
mod routing_condition_service_test;
mod routing_files_test;
mod run_command_test;
mod runtime_mode_error_renderer_selector_test;
mod scheduler_test;
mod secrets_command;
mod secrets_functional_test;
mod security_recorded;
mod security_test;
mod serializer_error_renderer_test;
mod serializer_test;
mod service_constructors_test;
mod service_files_recorded;
mod session_clear_command_test;
mod session_handler_services_test;
mod session_test;
mod slugger_locale_aware_test;
mod sodium_vault_test;
mod sub_requests_test;
mod test_browser_token_test;
mod test_container;
mod test_kernel_recorded;
mod test_service_container_ref_passes;
mod test_service_container_test;
mod translation_debug_functional_test;
mod type_info_test;
mod uid_test;
mod unused_tags_pass;
mod web_test_case_create_client;
mod web_test_case_tear_down_test;
mod web_test_case_test;
mod webhook_test;
mod workflow_test;
mod xliff_lint_command_test;
mod xliff_lint_functional_test;
mod yaml_lint_command_test;
mod yaml_lint_schema_resolver_test;
