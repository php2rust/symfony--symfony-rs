//! The `Messenger` namespace: [`EarlyExpirationMessage`], the message that
//! names a cache item to compute again, its pool and its computation
//! service.
//!
//! `EarlyExpirationDispatcher` and `EarlyExpirationHandler` are not ported:
//! the dispatcher is a pool's callback wrapper, and a Rust pool's callback
//! is a closure that no container can name; the handler calls the
//! computation service with the item as a PHP object.
//!
//! Upstream: none

mod early_expiration_message;

pub use early_expiration_message::{EarlyExpirationMessage, MessageCallback};
