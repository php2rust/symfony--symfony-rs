//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpReceivedStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

use crate::ext_amqp::AmqpEnvelope;

/// Stamp applied when a message is received from Amqp.
#[derive(Debug, Clone, PartialEq)]
pub struct AmqpReceivedStamp {
    amqp_envelope: AmqpEnvelope,
    queue_name: String,
}

impl AmqpReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpReceivedStamp";

    /// `new AmqpReceivedStamp($amqpEnvelope, $queueName)`.
    pub fn new(amqp_envelope: AmqpEnvelope, queue_name: impl Into<String>) -> Self {
        Self {
            amqp_envelope,
            queue_name: queue_name.into(),
        }
    }

    /// `getAmqpEnvelope()`.
    #[must_use]
    pub const fn get_amqp_envelope(&self) -> &AmqpEnvelope {
        &self.amqp_envelope
    }

    /// `getQueueName()`.
    #[must_use]
    pub fn get_queue_name(&self) -> &str {
        &self.queue_name
    }
}

impl PhpObject for AmqpReceivedStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0queueName", Self::CLASS),
            Value::from(self.queue_name.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for AmqpReceivedStamp {
    fn is_amqp_redelivery(&self) -> bool {
        self.amqp_envelope.is_redelivery()
    }
}
