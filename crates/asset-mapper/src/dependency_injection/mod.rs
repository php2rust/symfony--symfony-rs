//! `Symfony\Component\AssetMapper\DependencyInjection`, and the run-time
//! constructors of the component's services.
//!
//! Upstream: none

mod remove_missing_dependencies_pass;
pub mod services;

pub use remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
pub use services::register_classes;
