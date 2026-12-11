//! The `DependencyInjection` extension (`Extension/DependencyInjection`):
//! the types, type extensions and guessers of a service container.
//!
//! Upstream: none

pub mod dependency_injection_extension;

pub use dependency_injection_extension::{DependencyInjectionExtension, Services, TypeContainer};
