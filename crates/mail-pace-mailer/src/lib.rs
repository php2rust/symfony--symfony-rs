//! Port of symfony/mail-pace-mailer: the `MailPace` transports of symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
