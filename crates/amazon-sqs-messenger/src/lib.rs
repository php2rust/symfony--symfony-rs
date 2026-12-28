//! Port of symfony/amazon-sqs-messenger: the Amazon SQS transport of
//! symfony/messenger, on the Rust port of async-aws.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod message_deduplication_aware_interface;
pub mod message_group_aware_interface;
pub mod middleware;
pub mod transport;

pub use message_deduplication_aware_interface::MessageDeduplicationAwareInterface;
pub use message_group_aware_interface::MessageGroupAwareInterface;
