//! The compiler pass that wires buses, handlers, receivers and commands.
//!
//! Upstream: none

mod messenger_pass;
mod remove_missing_dependencies_pass;
pub mod services;

pub use messenger_pass::MessengerPass;
pub use remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
