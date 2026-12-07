//! The `DependencyInjection` namespace of `HttpKernel`: its extensions and
//! compiler passes.
//!
//! Upstream: none

pub mod configurable_extension;
pub mod extension;
pub mod merge_extension_configuration_pass;

pub use configurable_extension::{ConfigurableExtension, ConfigurableExtensionSubclass};
pub use extension::Extension;
pub use merge_extension_configuration_pass::MergeExtensionConfigurationPass;
