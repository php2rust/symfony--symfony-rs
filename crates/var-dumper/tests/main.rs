//! The integration tests, built as one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod caster_test;
mod cli_dumper_test;
mod common;
mod connection_test;
mod contextualized_dumper_test;
mod data_test;
mod date_caster_test;
mod dom_caster_test;
mod dom_objects_test;
mod exception_caster_test;
mod functions_test;
mod html_dumper_test;
mod intl_caster_test;
mod openssl_caster_test;
mod pdo_caster_test;
mod reflection_caster_test;
mod server_dumper_test;
mod spl_caster_test;
mod sqlite_caster_test;
mod stub_caster_test;
mod stub_test;
mod symfony_caster_test;
mod var_cloner_test;
mod var_dumper_test_trait_test;
mod xml_reader_caster_test;
