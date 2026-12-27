//! Port of symfony/turbo-smtp-mailer: the `TurboSMTP` transports and webhook of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod remote_event;
pub mod transport;
pub mod webhook;
