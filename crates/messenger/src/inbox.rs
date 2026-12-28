//! Port of Symfony\Component\Messenger\Inbox\InboxInterface.php: records
//! the messages that a consumer handles, so that a redelivered message is
//! not handled twice.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Inbox/InboxInterface.php

use std::any::Any;

use crate::exception::Result;
use crate::transport::SetupableTransportInterface;

/// `InboxInterface`. The record is written in the database transaction of
/// the handlers, and is committed or rolled back with their changes.
pub trait InboxInterface: Send + Sync {
    /// `record($consumer, $messageId)`: `false` when the consumer
    /// recorded the message already.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn record(&self, consumer: &str, message_id: &str) -> Result<bool>;

    /// `$inbox instanceof SetupableTransportInterface`, as one.
    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        None
    }

    /// The inbox itself, for `$inbox instanceof` its class; `None` for an
    /// inbox that no caller asks for its class.
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }

    /// `forget($consumer, $messageId)`: removes the record of a message.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn forget(&self, consumer: &str, message_id: &str) -> Result<()>;
}
