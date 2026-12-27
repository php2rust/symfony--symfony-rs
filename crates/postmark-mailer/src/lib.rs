//! Port of symfony/postmark-mailer: the Postmark transports and webhook of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod event;
pub mod remote_event;
pub mod transport;
pub mod webhook;
