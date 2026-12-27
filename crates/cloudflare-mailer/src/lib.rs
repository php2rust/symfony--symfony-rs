//! Port of symfony/cloudflare-mailer: the Cloudflare transports of
//! symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
