//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsReceivedStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

/// The receipt handle of a message the receiver got.
#[derive(Debug, Clone, PartialEq)]
pub struct AmazonSqsReceivedStamp {
    id: String,
    system_attributes: PhpArray,
}

impl AmazonSqsReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsReceivedStamp";

    /// `new AmazonSqsReceivedStamp(...)`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            system_attributes: PhpArray::new(),
        }
    }

    /// The constructor's `$systemAttributes`.
    #[must_use]
    pub fn with_system_attributes(mut self, system_attributes: PhpArray) -> Self {
        self.system_attributes = system_attributes;
        self
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getSystemAttributes()`: the SQS system attributes (e.g.
    /// `ApproximateReceiveCount`, `SentTimestamp`).
    #[must_use]
    pub const fn get_system_attributes(&self) -> &PhpArray {
        &self.system_attributes
    }
}

impl PhpObject for AmazonSqsReceivedStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0id", Self::CLASS),
            Value::from(self.id.as_str()),
        );
        properties.insert(
            format!("\0{}\0systemAttributes", Self::CLASS),
            Value::Array(self.system_attributes.clone()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for AmazonSqsReceivedStamp {}
