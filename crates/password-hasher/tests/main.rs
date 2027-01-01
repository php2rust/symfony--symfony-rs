//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod command;
mod exception;
mod message_digest_password_hasher;
mod migrating_password_hasher;
mod native_password_hasher;
mod objects_by_name;
mod password_hasher_factory;
mod pbkdf2_password_hasher;
mod php;
mod plaintext_password_hasher;
mod sodium_password_hasher;
mod user_password_hasher;
