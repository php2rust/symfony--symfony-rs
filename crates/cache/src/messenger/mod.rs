//! The `Messenger` namespace: [`EarlyExpirationMessage`], the message that
//! names a cache item to compute again, its pool and its computation
//! service; [`EarlyExpirationDispatcher`], the callback wrapper that sends
//! it; [`EarlyExpirationHandler`], which computes and saves the item.
//!
//! Upstream: none

mod early_expiration_dispatcher;
mod early_expiration_handler;
mod early_expiration_message;

pub use early_expiration_dispatcher::{EarlyExpirationBus, EarlyExpirationDispatcher};
pub use early_expiration_handler::{CallbackObject, ComputeFn, EarlyExpirationHandler};
pub use early_expiration_message::{EarlyExpirationMessage, MessageCallback};
