//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsFifoStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsFifoStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_messenger::stamp::{
    NON_SENDABLE_STAMP_INTERFACE, SENDER_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface,
};

use super::sender_stamps::nullable_string;

/// The message group and deduplication ids of a message for a FIFO queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmazonSqsFifoStamp {
    message_group_id: Option<String>,
    message_deduplication_id: Option<String>,
}

impl AmazonSqsFifoStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsFifoStamp";

    /// `new AmazonSqsFifoStamp(...)`.
    #[must_use]
    pub fn new(message_group_id: Option<String>, message_deduplication_id: Option<String>) -> Self {
        Self {
            message_group_id,
            message_deduplication_id,
        }
    }

    /// `getMessageGroupId()`.
    #[must_use]
    pub fn get_message_group_id(&self) -> Option<&str> {
        self.message_group_id.as_deref()
    }

    /// `getMessageDeduplicationId()`.
    #[must_use]
    pub fn get_message_deduplication_id(&self) -> Option<&str> {
        self.message_deduplication_id.as_deref()
    }

    /// What `unserialize()` makes of the properties.
    pub(crate) fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        Ok(Self::new(
            nullable_string(properties, Self::CLASS, "messageGroupId")?,
            nullable_string(properties, Self::CLASS, "messageDeduplicationId")?,
        ))
    }
}

impl PhpObject for AmazonSqsFifoStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0messageGroupId", Self::CLASS),
            self.message_group_id
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        properties.insert(
            format!("\0{}\0messageDeduplicationId", Self::CLASS),
            self.message_deduplication_id
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS
            || class == STAMP_INTERFACE
            || class == NON_SENDABLE_STAMP_INTERFACE
            || class == SENDER_STAMP_INTERFACE
    }
}

impl StampInterface for AmazonSqsFifoStamp {}
