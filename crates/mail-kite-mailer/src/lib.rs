//! Port of symfony/mail-kite-mailer: the `MailKite` transports of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
