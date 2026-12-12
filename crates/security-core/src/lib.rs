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
pub mod exception;
pub mod php;
pub mod role;
pub mod user;

pub use exception::Error;
