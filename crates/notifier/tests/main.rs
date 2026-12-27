//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod abstract_channel_test;
mod abstract_transport_factory_test;
mod abstract_transport_test;
mod browser_channel_test;
mod channel_policy_test;
mod chatter_test;
mod desktop_message_test;
mod dsn_test;
mod email_message_test;
mod failed_message_event_test;
mod failover_transport_test;
mod multiple_exclusive_options_used_exception_test;
mod notification_logger_listener_test;
#[cfg(feature = "dependency-injection")]
mod notifier_bundle_test;
#[cfg(feature = "dependency-injection")]
mod notifier_services_test;
mod notifier_test;
mod null_message_test;
mod null_transport_factory_test;
mod null_transport_test;
mod push_message_test;
mod recipient_test;
mod send_failed_message_to_notifier_listener_test;
mod sent_message_event_test;
mod sent_message_test;
mod sms_message_test;
mod support;
mod texter_test;
mod transport_test;
mod transports_test;
mod unsupported_scheme_exception_test;
