//! Port of symfony/amqp-messenger: the AMQP transport of
//! symfony/messenger, on the `lapin` client.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod ext_amqp;
pub mod lapin_client;
mod php;
pub mod transport;
