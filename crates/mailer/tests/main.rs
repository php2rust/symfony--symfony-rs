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

mod abstract_api_transport_test;
mod abstract_transport_test;
mod command;
#[cfg(feature = "data-collector")]
mod data_collector;
#[cfg(feature = "dependency-injection")]
mod dependency_injection;
mod dsn_test;
mod envelope_test;
mod event_listener;
mod failover_transport_test;
mod header;
#[cfg(feature = "dependency-injection")]
mod mailer_bundle_test;
#[cfg(feature = "dependency-injection")]
mod mailer_services_test;
mod mailer_test;
#[cfg(feature = "messenger")]
mod message_events_test;
#[cfg(feature = "messenger")]
mod message_handler_test;
#[cfg(feature = "messenger")]
mod messenger_support;
mod native_transport_factory_test;
mod null_transport_factory_test;
mod null_transport_test;
#[cfg(feature = "dependency-injection")]
mod objects_by_name;
mod remote_template_email_test;
mod round_robin_transport_test;
mod sendmail_transport_factory_test;
mod sendmail_transport_test;
mod sent_message_test;
mod smtp;
mod support;
mod tls_server;
mod transport_test;
mod transports_test;
mod unsupported_scheme_exception_test;
