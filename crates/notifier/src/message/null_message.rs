//! Port of symfony/notifier Message/NullMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/NullMessage.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use super::{MessageInterface, SharedMessage, SharedOptions, text};

/// `final class NullMessage implements MessageInterface`: a message that
/// answers as the message it decorates.
#[derive(Debug)]
pub struct NullMessage {
    decorated: SharedMessage,
}

impl NullMessage {
    /// `NullMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Message\\NullMessage";

    /// `new NullMessage($message)`.
    pub fn new(message: SharedMessage) -> Self {
        Self { decorated: message }
    }

    /// The decorated message.
    pub fn decorated(&self) -> &SharedMessage {
        &self.decorated
    }
}

impl MessageInterface for NullMessage {
    fn recipient_id(&self) -> Option<String> {
        self.decorated.recipient_id()
    }

    fn subject(&self) -> String {
        self.decorated.subject()
    }

    fn options(&self) -> Option<SharedOptions> {
        self.decorated.options()
    }

    fn transport(&self) -> Option<String> {
        self.decorated.transport()
    }
}

impl PhpObject for NullMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "decoratedMessage",
            php2rs_compatibility_tools::value::Value::from(self.decorated.class()),
        );
        properties.insert("transport", text(self.decorated.transport()));
        properties
    }
}
