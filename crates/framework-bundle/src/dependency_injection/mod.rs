//! symfony/framework-bundle's `DependencyInjection` namespace.
//!
//! Upstream: none

pub mod compiler;
pub mod configuration;
pub mod framework_extension;
pub mod virtual_request_stack_pass;

pub use configuration::{Configuration, Platform};
pub use framework_extension::FrameworkExtension;
pub use virtual_request_stack_pass::VirtualRequestStackPass;
