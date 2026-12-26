//! Port of Symfony\Component\Messenger\Failure: the messages of the
//! failure transports, and the messages to dispatch on failure.
//!
//! Upstream: none

mod failed_message_filter;
mod failed_message_repository;
mod failure_message_dispatcher;

pub use failed_message_filter::FailedMessageFilter;
#[cfg(feature = "console")]
pub(crate) use failed_message_repository::AcceptIncomplete;
pub use failed_message_repository::{FailedMessageRepository, FailureTransports};
pub use failure_message_dispatcher::FailureMessageDispatcher;
