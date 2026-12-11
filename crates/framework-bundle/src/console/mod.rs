//! The `Console` namespace: the application that runs a kernel's
//! commands, and the descriptors of its debug commands.
//!
//! Upstream: none

pub mod application;
pub mod descriptor;
pub mod helper;

pub use application::Application;
