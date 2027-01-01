//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod compile_listeners_pass;
mod compiled_event_dispatcher;
mod compiled_event_dispatcher_test;
mod event_dispatcher;
mod generic_event;
mod immutable_event_dispatcher;
mod kernel_test;
mod objects_by_name;
mod register_listeners_pass;
mod register_listeners_pass_vectors;
mod traceable_event_dispatcher;
mod wrapped_listener;
