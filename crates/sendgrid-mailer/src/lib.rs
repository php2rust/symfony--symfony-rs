//! Port of symfony/sendgrid-mailer: the Sendgrid transports and webhook of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod header;
pub mod remote_event;
pub mod transport;
pub mod webhook;
