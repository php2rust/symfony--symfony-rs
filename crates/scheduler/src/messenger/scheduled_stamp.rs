//! Port of Messenger/ScheduledStamp.php: the stamp on each message the
//! scheduler transport gives, with the message's context.
//!
//! Upstream: symfony/scheduler Messenger/ScheduledStamp.php

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::StampInterface;

use crate::generator::MessageContext;

/// `ScheduledStamp` (final).
#[derive(Debug, Clone)]
pub struct ScheduledStamp {
    /// `$messageContext` (readonly).
    pub message_context: MessageContext,
}

impl ScheduledStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Messenger\\ScheduledStamp";

    /// `new ScheduledStamp($messageContext)`.
    pub const fn new(message_context: MessageContext) -> Self {
        Self { message_context }
    }
}

/// `MessageContext` as the stamp's property: its name and id. The trigger
/// and the dates are not PHP values in this port.
#[derive(Debug)]
struct MessageContextObject {
    name: String,
    id: String,
}

impl PhpObject for MessageContextObject {
    fn class(&self) -> &str {
        MessageContext::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("name", Value::from(self.name.as_str()));
        properties.insert("id", Value::from(self.id.as_str()));
        properties
    }
}

impl PhpObject for ScheduledStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "messageContext",
            Value::Object(Arc::new(MessageContextObject {
                name: self.message_context.name.clone(),
                id: self.message_context.id.clone(),
            })),
        );
        properties
    }
}

impl StampInterface for ScheduledStamp {}
