//! Port of symfony/mailchimp-mailer: the Mandrill transports and the
//! Mailchimp webhook of symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod remote_event;
pub mod transport;
pub mod webhook;
