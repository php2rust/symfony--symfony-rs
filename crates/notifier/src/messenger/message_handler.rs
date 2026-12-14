//! Port of symfony/notifier Messenger/MessageHandler.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Messenger/MessageHandler.php

use crate::Result;
use crate::message::{SentMessage, SharedMessage};
use crate::transport::SharedTransport;

/// `final class MessageHandler`.
#[derive(Clone)]
pub struct MessageHandler {
    transport: SharedTransport,
}

impl MessageHandler {
    /// `MessageHandler::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Messenger\\MessageHandler";

    /// `new MessageHandler($transport)`.
    pub fn new(transport: SharedTransport) -> Self {
        Self { transport }
    }

    /// `__invoke($message)`.
    ///
    /// # Errors
    ///
    /// What the transport throws.
    pub fn invoke(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
        self.transport.send(message)
    }
}
