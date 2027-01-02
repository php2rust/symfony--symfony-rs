//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod attribute_fixtures;
mod common;
mod loader_fixtures;
mod url_matcher;

mod add_expression_language_providers_pass_test;
mod attribute_class_loader_test;
mod attribute_directory_loader_test;
mod attribute_file_loader_test;
mod attribute_route_controller_loader_test;
mod attribute_route_test;
mod attribute_services_loader_test;
mod closure_loader_test;
mod compiled_redirectable_url_matcher_test;
mod compiled_route_test;
mod compiled_url_generator_dumper_test;
mod compiled_url_generator_recorded;
mod compiled_url_matcher_dumper_test;
mod compiled_url_matcher_recorded;
mod compiled_url_matcher_test;
mod container_loader_test;
mod container_router_test;
mod delegating_loader_test;
mod directory_loader_test;
mod embedded_files_test;
mod enum_requirement_test;
mod expression_language_provider_test;
mod find_class_recorded;
mod from_request_recorded;
mod glob_file_loader_test;
mod host_trait_test;
mod object_loader_test;
mod objects_by_name;
mod php_file_loader_test;
mod prefix_trait_test;
mod psr4_directory_loader_test;
mod redirect_controller_test;
mod redirect_in;
mod redirectable_compiled_url_matcher_test;
mod redirectable_url_matcher_test;
mod request_context_recorded;
mod request_context_resetter_test;
mod request_context_test;
mod requirement_test;
mod route_collection_test;
mod route_compiler_test;
mod route_objects_by_name;
mod route_recorded;
mod route_test;
mod router_bundle_test;
mod router_cache_warmer_test;
mod router_match_command_test;
mod router_test;
mod routing_controller_pass_test;
mod routing_resolver_pass_test;
mod static_prefix_collection_test;
mod traceable_url_matcher_test;
mod upstream;
mod url_generator_recorded;
mod url_generator_test;
mod url_helper_test;
mod url_matcher_recorded;
mod url_matcher_test;
mod yaml_file_loader_test;
