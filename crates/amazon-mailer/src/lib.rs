//! Port of symfony/amazon-mailer: Amazon SES (API, HTTP and SMTP) transports for symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
