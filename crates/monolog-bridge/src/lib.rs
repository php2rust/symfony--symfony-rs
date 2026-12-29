//! Port of the symfony/monolog-bridge component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod command;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod formatter;
pub mod handler;
mod php;
pub mod processor;
