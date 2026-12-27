//! Port of symfony/puffer-post-mailer: the `PufferPost` API transport of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
