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
mod autowiring_types_test;
mod bundle_paths_test;
mod cache_attribute_listener_test;
mod cache_clear_command_test;
mod cache_pool_clear_command_test;
mod cache_pool_clear_functional_test;
mod cache_pool_clearer_cache_warmer;
mod cache_pool_delete_command_test;
mod cache_pool_invalidate_tags_command_test;
mod cache_pool_list_functional_test;
mod cache_pools_test;
mod cache_prune_command_test;
mod command_mocks;
mod config_debug_command_test;
mod config_dump_reference_command_test;
mod configuration_recorded;
mod configuration_test;
mod console_application_test;
mod console_argument_resolver_test;
mod console_profiler_test;
mod container_debug_command_test;
mod container_dump_test;
mod container_lint_command_test;
mod container_services_boot_test;
mod controller;
mod debug_autowiring_command_test;
mod deprecate_json_streamer_value_transformer_tag_pass;
mod descriptor;
mod dotenv_vault_test;
mod dump;
mod error_handler_web_test_case;
mod error_logger_compiler_pass;
mod error_renderer_test;
mod event_dispatcher_debug_command_test;
mod extension_recorded;
mod form_validation_recorded;
mod fragment_test;
mod framework_bundle;
mod functional_api_attributes;
mod functional_app;
mod functional_bundle_paths;
mod functional_cache_attribute_controller;
mod functional_config_bundles;
mod functional_console_commands;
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
mod json_path_pass;
mod json_streamer_test;
mod kernel_browser_test;
mod kernel_recorded;
mod kernel_test_case_fresh_cache_test;
mod kernel_test_case_http_cache_test;
mod kernel_test_case_test;
mod mailer_test;
mod micro_kernel_trait;
mod mime_type_guesser_boot_test;
mod notification_test;
mod object_mapper_test;
mod passes_vectors;
mod php_config_reference_dump_pass;
mod profiler_pass;
mod profiler_test;
mod property_info_test;
mod psr4_routing_test;
mod router_cache_warmer_test;
mod router_data_collector_test;
mod router_debug_command_test;
mod router_match_command_test;
mod routing_attribute_route_controller_loader_test;
mod routing_condition_service_test;
mod routing_delegating_loader_test;
mod routing_files_test;
mod routing_redirectable_compiled_url_matcher_test;
mod routing_router_test;
mod run_command_test;
mod runtime_mode_error_renderer_selector_test;
mod scheduler_test;
mod secrets_command;
mod security_recorded;
mod security_test;
mod serializer_cache_warmer_test;
mod serializer_error_renderer_test;
mod serializer_test;
mod service_files_recorded;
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
mod translation_command;
mod translation_debug_functional_test;
mod translator_test;
mod type_info_test;
mod uid_test;
mod unused_tags_pass;
mod validator_cache_warmer_test;
mod web_test_case_create_client;
mod web_test_case_tear_down_test;
mod web_test_case_test;
mod xliff_lint_command_test;
mod yaml_lint_command_test;
