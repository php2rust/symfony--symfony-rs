//! Port of symfony/mongodb-messenger: the MongoDB transport of
//! symfony/messenger.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod stamp;
pub mod transport;
