//! Port of symfony/postal-mailer: the Postal API transport of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
