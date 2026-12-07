//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

#[path = "../../dependency-injection/tests/support/containers.rs"]
mod containers;
#[path = "../../dependency-injection/tests/loader_support/mod.rs"]
mod loader_support;

mod equivalence;
mod refusals;
mod runtime_container;
