//! Port of symfony/zoho-cpaas-mailer: the Zoho `CPaaS` transports of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
