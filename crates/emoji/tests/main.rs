//! The integration tests of symfony-emoji, one binary.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "the test names are PHPUnit's; the test helpers read known recorded data"
)]

mod emoji_transliterator_test;
mod oracle;
