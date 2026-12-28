//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpPriorityStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpPriorityStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{STAMP_INTERFACE, StampInterface};

/// Apply this stamp to set the per-message priority on an AMQP queue.
///
/// The queue MUST be declared with the "x-max-priority" argument for the broker to honour this value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmqpPriorityStamp {
    pub priority: i64,
}

impl AmqpPriorityStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpPriorityStamp";

    /// `new AmqpPriorityStamp($priority)`.
    #[must_use]
    pub const fn new(priority: i64) -> Self {
        Self { priority }
    }
}

impl PhpObject for AmqpPriorityStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("priority", Value::Int(self.priority));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE
    }
}

impl StampInterface for AmqpPriorityStamp {}
