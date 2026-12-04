//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod bundle_entry_reader_test;
mod countries_env_var_test;
mod countries_test;
mod countries_with_user_assigned_test;
mod currencies_test;
mod intl_test;
mod json_bundle_reader_test;
mod languages_test;
mod locale_test;
mod locales_test;
mod php_bundle_reader_test;
mod recorded;
mod resource_bundle_test_case;
mod ring_buffer_test;
mod scripts_test;
mod timezones_test;
