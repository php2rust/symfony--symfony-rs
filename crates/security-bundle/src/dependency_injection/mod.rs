//! The bundle's dependency injection: the `security` configuration tree
//! and the factories that add to it.
//!
//! Upstream: none

pub mod compiler;
pub mod main_configuration;
pub mod security;
pub mod security_extension;

pub use main_configuration::MainConfiguration;
pub use security_extension::SecurityExtension;
