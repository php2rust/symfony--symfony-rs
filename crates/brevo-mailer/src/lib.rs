//! Port of symfony/brevo-mailer: the Brevo transports and webhook of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod remote_event;
pub mod transport;
pub mod webhook;
