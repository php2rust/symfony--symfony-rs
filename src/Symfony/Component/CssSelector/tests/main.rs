//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file and each `tests/*/main.rs` is a module; the
//! shared helpers are compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code; a panic is a test failure"
)]

mod common;

mod css_selector_converter_test;
#[path = "node/main.rs"]
mod node;
#[path = "parser/main.rs"]
mod parser;
mod vectors;
#[path = "xpath/main.rs"]
mod xpath;
