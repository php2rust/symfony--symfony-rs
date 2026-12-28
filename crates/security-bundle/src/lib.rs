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

pub mod cache_warmer;
#[cfg(feature = "console")]
pub mod command;
pub mod controller;
pub mod data_collector;
pub mod debug;
pub mod dependency_injection;
pub mod event_listener;
pub mod login_link;
mod php;
pub mod remember_me;
pub mod resources;
pub mod routing;
pub mod security;
mod security_bundle;
pub mod security_helper;
pub mod services;

pub use security_bundle::SecurityBundle;
pub use security_helper::Security;

/// The Rust constructors of the security services that a request uses
/// (see [`services`]). `SecurityBundle::build()` gives them to the
/// classes its container's registry declares.
#[must_use]
pub fn run_time_classes() -> symfony_dependency_injection::class_metadata::ClassRegistry {
    let mut registry = symfony_dependency_injection::class_metadata::ClassRegistry::new();
    services::register_classes(&mut registry);
    registry
}
