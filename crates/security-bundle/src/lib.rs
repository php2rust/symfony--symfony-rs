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

pub mod debug;
pub mod dependency_injection;
pub mod event_listener;
mod php;
pub mod resources;
pub mod security;
mod security_bundle;

pub use security_bundle::SecurityBundle;
