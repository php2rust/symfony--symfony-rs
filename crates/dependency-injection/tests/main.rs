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

// Other crates' tests share files of this directory: they name this crate
// by its dependency key.
extern crate php2rs_rustfony_dependency_injection as symfony_dependency_injection;

#[path = "support/containers.rs"]
mod containers;
mod loader_support;
mod support;

mod abstract_argument_test;
mod abstract_bundle_test;
mod abstract_configurator_test;
mod abstract_extension_test;
mod abstract_kernel_test;
mod abstract_recursive_pass_test;
mod add_behavior_describing_tags_pass_test;
mod alias_deprecated_public_services_pass_test;
mod alias_test;
mod analyze_service_references_pass_test;
mod app_reference_test;
mod attribute_autoconfiguration_pass_test;
mod attribute_objects_test;
mod auto_alias_service_pass_test;
mod autowire_callable_test;
mod autowire_inline_test;
mod autowire_locator_test;
mod autowire_method_of_test;
mod autowire_pass_test;
mod autowire_required_methods_pass_test;
mod autowire_required_properties_pass_test;
mod autowire_test;
mod autowiring_failed_exception_test;
mod before_after_sorter_test;
mod booted_builder_env;
mod booted_builder_initialized;
mod booted_builder_lazy_ghost;
mod booted_builder_set;
mod check_alias_validity_pass_test;
mod check_arguments_validity_pass_test;
mod check_circular_references_pass_test;
mod check_definition_validity_pass_test;
mod check_exception_on_invalid_reference_behavior_pass_test;
mod check_factory_builder_circular_reference_pass_test;
mod check_reference_validity_pass_test;
mod check_type_declarations_pass_test;
mod child_definition_test;
mod closure_loader_test;
mod closure_test;
mod container_bag_object_test;
mod container_bag_test;
mod container_builder_test;
mod container_configurator_test;
mod container_link;
mod container_parameters_resource_test;
mod container_test;
mod decorator_service_pass_test;
mod definition_error_exception_pass_test;
mod definition_test;
mod directory_loader_test;
mod embedded_files_test;
mod embedded_mapping_files_test;
mod env_closure;
mod env_closure_argument_test;
mod env_configurator_test;
mod env_placeholder_parameter_bag_test;
mod env_var_processor_test;
mod env_var_processor_vectors;
mod expression_language_test;
mod extension_compiler_pass_test;
mod extension_config_trees_test;
mod extension_test;
mod file_loader_test;
mod frozen_parameter_bag_test;
mod glob_file_loader_test;
mod graphviz_dumper_test;
mod ini_file_loader_test;
mod inline_service_definitions_pass_test;
mod integration_callable_attributes_test;
mod integration_test;
mod interface_order_recorded;
mod invalid_parameter_type_exception_test;
mod json_schema_config_dump_pass_test;
mod kernel_file_locator_test;
mod kernel_test;
mod lazy_closure_test;
mod lazy_proxy_argument_test;
mod lazy_service_dumper_test;
mod lazy_service_instantiator_test;
mod loader_resolver_test;
mod merge_extension_configuration_pass_test;
mod parameter_bag_test;
mod parameter_bag_vectors;
mod parameter_test;
mod pass_config_test;
mod php_config_reference_dump_pass_test;
mod php_file_loader_test;
mod priority_tagged_service_trait_test;
mod recorded_abstract_extension;
mod recorded_classes_test;
mod recorded_create_service;
mod recorded_hash;
mod recorded_kernel_bundle;
mod recorded_services_bundle;
mod reference_test;
mod register_autoconfigure_attributes_pass_test;
mod register_callable_services_pass_test;
mod register_env_var_processors_pass_test;
mod register_reverse_container_pass_test;
mod register_service_subscribers_pass_test;
mod remove_build_parameters_pass_test;
mod remove_missing_dependencies_pass_test;
mod remove_unused_definitions_pass_test;
mod replace_alias_by_actual_definition_pass_test;
mod resettable_service_pass_test;
mod resolve_autowire_inline_attributes_pass_test;
mod resolve_bindings_pass_test;
mod resolve_child_definitions_pass_test;
mod resolve_class_pass_test;
mod resolve_decorator_stack_pass_test;
mod resolve_env_placeholders_pass_test;
mod resolve_factory_class_pass_test;
mod resolve_hot_path_pass_test;
mod resolve_instanceof_conditionals_pass_test;
mod resolve_invalid_references_pass_test;
mod resolve_lazy_proxy_pass_test;
mod resolve_named_arguments_pass_test;
mod resolve_no_preload_pass_test;
mod resolve_parameter_place_holders_pass_test;
mod resolve_references_to_aliases_pass_test;
mod resolve_tagged_class_map_argument_pass_test;
mod resolve_tagged_iterator_argument_pass_test;
mod rewindable_generator_test;
mod service_locator_tag_pass_test;
mod service_locator_test;
mod service_subscriber_trait_test;
mod services_bundle_test;
mod services_resetter_test;
mod static_env_var_loader_test;
mod tag_decorator_pass_test;
mod tagged_class_map_argument_test;
mod tagged_iterator_argument_test;
mod undefined_extension_handler_test;
mod validate_env_placeholders_pass_test;
mod will_be_available;
mod xml_dumper_test;
mod yaml_dumper_test;
mod yaml_file_loader_test;
