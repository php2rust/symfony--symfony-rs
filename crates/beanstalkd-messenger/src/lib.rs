//! Port of symfony/beanstalkd-messenger: the Beanstalkd transport of
//! symfony/messenger, on php2rust's port of pda/pheanstalk.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod transport;
