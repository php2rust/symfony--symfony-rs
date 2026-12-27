//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a panic fails the test, as an exception does in PHPUnit"
)]

mod command;
mod factory;
mod map_input_test;
mod uid_bundle_test;
mod uid_value_resolver_test;
mod ulid_test;
mod uuid47_transformer_test;
mod uuid_test;
