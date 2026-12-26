//! The attributes that configure handlers and middleware.
//!
//! Upstream: none

mod as_message_handler;
mod as_message_middleware;

pub use as_message_handler::AsMessageHandler;
pub use as_message_middleware::AsMessageMiddleware;
