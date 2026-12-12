//! The integration tests, as one binary.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    reason = "test names keep upstream's method names for the parity table"
)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

mod in_memory_factory_test;
mod main_configuration_test;
