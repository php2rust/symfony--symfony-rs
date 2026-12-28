//! Port of Symfony\Component\Notifier\Tests\Transport\DummyMessage.php: a
//! message that no bridge supports (the bridges' tests use it).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Tests/Transport/DummyMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};

use crate::message::{MessageInterface, SharedMessage, SharedOptions};

/// `class DummyMessage implements MessageInterface`.
#[derive(Debug, Default)]
pub struct DummyMessage;

impl DummyMessage {
    /// `DummyMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Tests\\Transport\\DummyMessage";

    /// `new DummyMessage()`.
    #[must_use]
    pub fn shared() -> SharedMessage {
        Arc::new(Self)
    }
}

impl MessageInterface for DummyMessage {
    fn recipient_id(&self) -> Option<String> {
        Some("recipient_id".to_owned())
    }

    fn subject(&self) -> String {
        "subject".to_owned()
    }

    fn options(&self) -> Option<SharedOptions> {
        None
    }

    fn transport(&self) -> Option<String> {
        None
    }
}

impl PhpObject for DummyMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}
