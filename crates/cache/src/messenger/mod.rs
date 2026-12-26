//! The `Messenger` namespace: [`EarlyExpirationMessage`], the message that
//! names a cache item to compute again, its pool and its computation
//! service; [`EarlyExpirationDispatcher`], the callback wrapper that sends
//! it; [`EarlyExpirationHandler`], which computes and saves the item.
//!
//! Upstream: none

mod early_expiration_dispatcher;
mod early_expiration_handler;
mod early_expiration_message;
mod early_expiration_result;
mod value_call;

pub use early_expiration_dispatcher::{
    EarlyExpirationBus, EarlyExpirationDispatcher, EarlyExpirationEnvelope,
};
pub use early_expiration_handler::{CallbackObject, ComputeFn, EarlyExpirationHandler};
pub use early_expiration_message::{EarlyExpirationMessage, MessageCallback};
pub use early_expiration_result::EarlyExpirationResult;
pub use value_call::get;
