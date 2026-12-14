//! The `Console` namespace: the application that runs a kernel's
//! commands, the descriptors of its debug commands, and the run-time
//! constructors of the messenger services that run commands.
//!
//! Upstream: none

pub mod application;
pub mod descriptor;
pub mod helper;
pub mod services;

pub use application::Application;
