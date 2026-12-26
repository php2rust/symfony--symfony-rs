//! The tests of `Tests/Validator`.
//!
//! Upstream: none

mod user_password_test;
mod user_password_validator_test;
#[cfg(all(feature = "expression-language", feature = "http-foundation"))]
mod when_with_security_test;
