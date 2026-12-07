//! symfony/framework-bundle's `DependencyInjection` namespace.
//!
//! Upstream: none

pub mod compiler;
pub mod configuration;
pub mod virtual_request_stack_pass;

pub use configuration::{Configuration, Platform};
pub use virtual_request_stack_pass::VirtualRequestStackPass;
