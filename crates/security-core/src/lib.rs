//! Port of the symfony/security-core component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod authentication;
pub mod authentication_events;
pub mod authorization;
pub mod dumper;
#[cfg(feature = "event-dispatcher")]
pub mod event;
pub mod exception;
pub mod exception_object;
pub mod php;
pub mod role;
#[cfg(feature = "signature")]
pub mod signature;
pub mod translations;
pub mod user;
#[cfg(feature = "cache")]
mod util;
#[cfg(feature = "validator")]
pub mod validator;

pub use exception::Error;
