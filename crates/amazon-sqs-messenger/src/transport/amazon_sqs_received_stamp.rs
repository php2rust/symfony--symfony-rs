//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsReceivedStamp.php

use php_value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

/// The receipt handle of a message the receiver got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmazonSqsReceivedStamp {
    id: String,
}

impl AmazonSqsReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsReceivedStamp";

    /// `new AmazonSqsReceivedStamp(...)`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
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
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for AmazonSqsReceivedStamp {}
