//! The compiler pass that wires buses, handlers, receivers and commands.
//!
//! Upstream: none

mod messenger_pass;
pub mod services;

pub use messenger_pass::MessengerPass;
