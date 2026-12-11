//! The events of `Symfony\Component\Messenger\Event`.
//!
//! Upstream: none

mod send;

pub use send::{MessageSentToTransportsEvent, SendMessageToTransportsEvent};
