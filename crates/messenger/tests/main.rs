//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod dispatch_after_current_bus_middleware_test;
mod envelope_test;
mod handle_message_middleware_test;
mod handle_trait_test;
mod handler_failed_exception_test;
mod handler_test;
mod in_memory_transport_factory_test;
mod in_memory_transport_test;
mod message_bus_test;
mod retry_test;
mod routable_message_bus_test;
mod send_message_middleware_test;
mod senders_locator_test;
mod simple_middleware_test;
mod single_message_receiver_test;
mod stamp_test;
mod support;
mod sync_transport_test;
mod transport_factory_test;
