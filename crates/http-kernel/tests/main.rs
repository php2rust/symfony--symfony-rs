//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

#[path = "common/attribute_kernel.rs"]
mod attribute_kernel;
#[path = "common/event_fixtures.rs"]
mod event_fixtures;
#[path = "common/expression_controllers.rs"]
mod expression_controllers;
mod flatten_exception_recorded;
#[path = "common/http_cache.rs"]
mod http_cache;
#[path = "common/method_mock.rs"]
mod method_mock;
#[path = "common/payload_fixtures.rs"]
mod payload_fixtures;
#[path = "common/request_equals.rs"]
mod request_equals;
#[path = "common/sessions.rs"]
mod sessions;
#[path = "common/controller_resolver_test_class.rs"]
mod test_class;

mod abstract_surrogate_test;
mod add_request_formats_listener_test;
mod argument_metadata_factory_test;
mod argument_metadata_test;
mod argument_resolver_recorded;
mod argument_resolver_test;
mod as_controller_attribute_listener_test;
mod backed_enum_value_resolver_test;
mod bundle_recorded;
mod bundle_test;
mod cache_attribute_listener_test;
mod cache_test;
mod cache_warmer_aggregate_test;
mod cache_warmer_test;
mod chain_cache_clearer_test;
mod cli_request_test;
mod config_data_collector_test;
mod config_file_locator_test;
mod container_controller_resolver_test;
mod controller_argument_value_resolver_pass_test;
mod controller_arguments_event_test;
mod controller_attribute_event_test;
mod controller_attributes_listener_pass_test;
mod controller_attributes_listener_test;
mod controller_event_test;
mod controller_resolver_recorded;
mod controller_resolver_test;
mod controller_resolver_this;
mod data_collector_test;
mod date_time_value_resolver_test;
mod debug_handlers_listener_test;
mod deprecated_classes_test;
mod disallow_robots_indexing_listener_test;
mod dump_data_collector_test;
mod dump_listener_test;
mod error_controller_test;
mod error_handler_configurator_test;
mod error_listener_test;
mod esi_fragment_renderer_test;
mod esi_test;
mod event_data_collector_test;
mod event_object_recorded;
mod exception_data_collector_test;
mod exception_event_test;
mod expression_collector_test;
mod expression_functions_recorded;
mod expression_lint_command_test;
mod file_profiler_storage_test;
mod flatten_exception_test;
mod fragment_handler_test;
mod fragment_listener_test;
mod fragment_renderer_pass_test;
mod fragment_services_test;
mod fragment_uri_generator_test;
mod hinclude_fragment_renderer_test;
mod http_cache_methods_recorded;
mod http_cache_test;
mod http_exception_test;
mod http_kernel_browser_test;
mod http_kernel_test;
mod inline_fragment_renderer_test;
mod is_signature_valid_attribute_listener_test;
mod kernel_test;
mod kernel_unserialize_trampoline_test;
mod lifecycle;
mod lifecycle_recorded;
mod locale_aware_listener_test;
mod locale_listener_test;
mod lock_attribute_listener_test;
mod lock_value_resolver_test;
mod logger_data_collector_test;
mod logger_pass_test;
mod logger_test;
mod memory_data_collector_test;
mod merge_extension_configuration_pass_test;
mod moved_classes_test;
mod not_tagged_controller_value_resolver_test;
mod object_controllers_recorded;
mod profiler_csv_test;
mod profiler_listener_test;
mod profiler_test;
mod psr6_cache_clearer_test;
mod query_parameter_value_resolver_test;
mod rate_limit_attribute_listener_test;
mod rate_limit_value_resolver_test;
mod register_compiled_expression_languages_pass_test;
mod register_controller_argument_locators_pass_test;
mod register_locale_aware_services_pass_test;
mod remove_empty_controller_argument_locators_pass_test;
mod request_attribute_value_resolver_test;
mod request_context_provider_test;
mod request_data_collector_test;
mod request_header_value_resolver_test;
mod request_payload_value_resolver_stand_in;
mod request_payload_value_resolver_test;
mod request_value_resolver_test;
mod response_cache_strategy_test;
mod response_listener_recorded;
mod response_listener_test;
mod routable_fragment_renderer_test;
mod router_data_collector_test;
mod router_listener_recorded;
mod router_listener_test;
mod serialize_controller_result_cache_warmer_test;
mod serialize_controller_result_listener_test;
mod service_value_resolver_test;
mod session_listener_test;
mod session_value_resolver_test;
mod ssi_fragment_renderer_test;
mod ssi_test;
mod store_test;
mod sub_request_handler_test;
mod surrogate_listener_test;
mod thrown_recorded;
mod time_data_collector_test;
mod traceable_event_dispatcher_test;
mod traceable_resolvers_test;
mod traceable_value_resolver_test;
mod uid_value_resolver_test;
mod uploaded_file_denormalizer_test;
mod uploaded_file_value_resolver_test;
mod validate_request_listener_test;
mod virtual_request_stack_test;
mod with_log_level_test;
