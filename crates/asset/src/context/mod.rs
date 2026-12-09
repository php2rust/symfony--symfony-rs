//! `Context\*`: what a package knows of the current request.
//!
//! Upstream: none

mod context_interface;
mod null_context;
mod request_stack_context;

pub use context_interface::ContextInterface;
pub use null_context::NullContext;
pub use request_stack_context::RequestStackContext;
