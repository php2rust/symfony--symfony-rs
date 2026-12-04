//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

#[path = "../../../src/Symfony/Component/DependencyInjection/tests/support/containers.rs"]
mod containers;
#[path = "../../../src/Symfony/Component/DependencyInjection/tests/loader_support/mod.rs"]
mod loader_support;

mod equivalence;
mod refusals;
