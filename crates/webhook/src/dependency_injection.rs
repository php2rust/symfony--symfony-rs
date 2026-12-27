//! `DependencyInjection/`: the compiler pass of the bundle.
//!
//! Upstream: none

mod remove_missing_dependencies_pass;

pub use self::remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
