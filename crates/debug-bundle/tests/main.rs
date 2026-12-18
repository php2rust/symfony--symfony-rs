//! Integration tests of symfony-debug-bundle, ported from the bundle's
//! PHPUnit tests.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "test names keep the PHPUnit method names")]
#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod debug_bundle_test;
mod debug_extension_test;
mod dump_data_collector_pass_test;
mod server_dump_placeholder_command_test;
