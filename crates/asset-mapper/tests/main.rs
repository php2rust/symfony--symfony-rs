//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod asset_mapper_bundle_test;
mod asset_mapper_compile_command_test;
mod asset_mapper_compiler_test;
mod asset_mapper_dev_server_subscriber_functional_test;
mod asset_mapper_repository_test;
mod asset_mapper_test;
mod brotli_compressor_test;
mod cached_mapped_asset_factory_test;
mod chain_compressor_test;
mod commands_recorded;
mod compile_debug_commands_recorded;
mod compiled_asset_mapper_config_reader_test;
mod compress_assets_command_test;
mod css_asset_url_compiler_test;
mod debug_assets_mapper_command_test;
mod dependency_injection;
mod dev_server_subscriber_recorded;
mod gzip_compressor_test;
mod import_map_audit_command_test;
mod import_map_auditor_test;
mod import_map_config_reader_test;
mod import_map_entries_test;
mod import_map_entry_test;
mod import_map_generator_test;
mod import_map_install_command_recorded;
mod import_map_manager_test;
mod import_map_outdated_command_test;
mod import_map_renderer_test;
mod import_map_require_command_test;
mod import_map_update_checker_test;
mod import_map_update_command_test;
mod import_map_version_checker_test;
mod java_script_import_path_compiler_test;
mod java_script_import_scanner_test;
mod java_script_import_test;
mod js_delivr_esm_resolver_test;
mod kernel;
mod local_public_assets_filesystem_test;
mod mapped_asset_factory_test;
mod mapped_asset_test;
mod mapper_aware_asset_package_integration_test;
mod mapper_aware_asset_package_test;
mod npm_constraints_recorded;
mod package_update_info_test;
mod public_assets_path_resolver_test;
mod remote_package_downloader_test;
mod remote_package_storage_test;
mod source_mapping_urls_compiler_test;
mod version_problems_recorded;
mod zstandard_compressor_test;
