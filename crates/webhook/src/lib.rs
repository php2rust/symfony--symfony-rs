//! Port of the symfony/webhook component. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod client;
pub mod controller;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
pub mod hash;
pub mod messenger;
pub mod server;
pub mod standard_webhooks_signature;
pub mod subscriber;
pub mod test;

pub use exception::{Error, Exception, ExceptionClass, Result};
pub use subscriber::Subscriber;
