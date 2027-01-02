//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod array_node_definition_test;
mod array_node_test;
mod array_shape_generator_test;
mod base_node_test;
mod boolean_node_definition_test;
mod boolean_node_test;
mod class_existence_resource_test;
mod composer_resource_test;
mod config_cache_factory_test;
mod config_cache_test;
mod default_value_conversions;
mod definition_file_loader_test;
mod delegating_loader_test;
mod directory_resource_test;
mod embedded_glob_test;
mod embedded_xml_test;
mod enum_node_definition_test;
mod enum_node_test;
mod expr_builder_test;
mod file_existence_resource_test;
mod file_loader_test;
mod file_locator_test;
mod file_resource_test;
mod finalization_test;
mod float_node_test;
mod glob_resource_test;
mod integer_node_test;
mod json_schema_dumper_test;
mod loader_load_exception_test;
mod loader_resolver_test;
mod loader_test;
mod merge_test;
mod node_builder_test;
mod node_definition_test;
mod normalization_test;
mod numeric_node_definition_test;
mod objects_by_name;
mod prototyped_array_node_test;
mod recorded;
mod recorded_builder;
mod recorded_cache;
mod recorded_definition_loader;
mod recorded_dumpers;
mod recorded_loaders;
mod recorded_xml_utils;
mod reflection_class_resource_test;
mod resource_checker_config_cache_test;
mod scalar_node_test;
mod self_checking_resource_checker_test;
mod string_node_definition_test;
mod string_node_test;
mod tree_builder_test;
mod xml_reference_dumper_test;
mod xml_utils_test;
mod yaml_reference_dumper_test;
