//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsFairQueueStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsFairQueueStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_messenger::stamp::{
    NON_SENDABLE_STAMP_INTERFACE, SENDER_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface,
};

use super::sender_stamps::string;

/// The message group of a message for a standard queue, which makes it a
/// fair queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmazonSqsFairQueueStamp {
    message_group_id: String,
}

impl AmazonSqsFairQueueStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsFairQueueStamp";

    /// `new AmazonSqsFairQueueStamp(...)`.
    #[must_use]
    pub fn new(message_group_id: impl Into<String>) -> Self {
        Self {
            message_group_id: message_group_id.into(),
        }
    }

    /// `getMessageGroupId()`.
    #[must_use]
    pub fn get_message_group_id(&self) -> &str {
        &self.message_group_id
    }

    /// What `unserialize()` makes of the properties.
    pub(crate) fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        string(properties, Self::CLASS, "messageGroupId").map(Self::new)
    }
}

impl PhpObject for AmazonSqsFairQueueStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0messageGroupId", Self::CLASS),
            Value::from(self.message_group_id.as_str()),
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

impl StampInterface for AmazonSqsFairQueueStamp {}
