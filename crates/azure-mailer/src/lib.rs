//! Port of symfony/azure-mailer: the Azure Communication Services API
//! transport and webhook of symfony/mailer.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod remote_event;
pub mod transport;
pub mod webhook;
