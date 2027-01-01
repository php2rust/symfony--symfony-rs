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

mod command;
mod common;
mod data_collector;

mod dependency_injection;
mod dumper;
mod exception;
mod provider;

mod array_converter_test;
mod catalogue_message_catalogue_test;
mod csv_file_loader_test;
mod data_collector_translator_test;
mod embedded_files_test;
mod html_translator_test;
mod icu_dat_file_loader_test;
mod icu_res_file_loader_test;
mod identity_translator_test;
mod ini_file_loader_test;
mod intl_formatter_test;
mod json_file_loader_test;
mod locale_fallback_provider_test;
mod locale_switcher_test;
mod logging_translator_service_test;
mod logging_translator_test;
mod merge_operation_test;
mod message_catalogue_test;
mod message_formatter_test;
mod mo_file_loader_test;
mod objects_by_name;
mod php_ast_extractor_test;
mod php_file_loader_test;
mod po_file_loader_test;
mod pseudo_localization_translator_test;
mod qt_file_loader_test;
mod recorded_catalogue;
mod recorded_cdata;
mod recorded_qt;
mod recorded_translator;
mod recorded_xliff;
mod static_message_test;
mod target_operation_test;
mod translatable_test;
mod translation_bundle_test;
mod translation_lint_command_test;
mod translation_provider_test_case;
mod translation_pull_command_test;
mod translation_push_command_test;
mod translation_services_test;
mod translation_writer_test;
mod translator_bag_test;
mod translator_cache_test;
mod translator_test;
mod translator_threads;
mod xliff_file_loader_test;
mod xliff_lint_command_test;
mod xliff_update_sources_command_test;
mod xliff_utils_test;
mod yaml_file_loader_test;
