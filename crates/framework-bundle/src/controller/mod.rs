//! The controller helpers: `AbstractController`, the base class of
//! application controllers, and `ControllerHelper`, the same methods for
//! a class that takes them by composition.
//!
//! Upstream: none

pub mod abstract_controller;
pub mod controller_helper;

pub use abstract_controller::{AbstractController, Error};
pub use controller_helper::ControllerHelper;
