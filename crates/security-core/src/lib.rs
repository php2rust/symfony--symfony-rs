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
pub mod user;
#[cfg(feature = "validator")]
pub mod validator;
#[cfg(feature = "cache")]
mod util;

pub use exception::Error;
