//! The `Event` namespace: the events transports and the mailer dispatch.
//!
//! Upstream: none

pub mod failed_message_event;
pub mod message_event;
pub mod message_events;
pub mod sent_message_event;

pub use failed_message_event::FailedMessageEvent;
pub use message_event::MessageEvent;
pub use message_events::MessageEvents;
pub use sent_message_event::SentMessageEvent;
