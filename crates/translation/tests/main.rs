//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]
#![allow(clippy::unwrap_used, reason = "a failed call fails the test")]
#![allow(
    clippy::disallowed_types,
    reason = "the translator takes its loaders and formatter as shared handles"
)]

mod common;

mod catalogue_message_catalogue_test;
mod identity_translator_test;
mod locale_fallback_provider_test;
mod merge_operation_test;
mod message_catalogue_test;
mod message_formatter_test;
mod qt_file_loader_test;
mod recorded_catalogue;
mod recorded_qt;
mod recorded_xliff;
mod target_operation_test;
mod translatable_test;
mod translator_test;
mod xliff_file_loader_test;
mod xliff_utils_test;
