//! Port of the symfony/security-bundle package. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod dependency_injection;
mod php;
pub mod resources;
mod security_bundle;

pub use security_bundle::SecurityBundle;
