//! Port of the receiver interfaces of Symfony\Component\Messenger\Transport\Receiver
//! and of SingleMessageReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Receiver/ReceiverInterface.php Transport/Receiver/ListableReceiverInterface.php Transport/Receiver/MessageCountAwareInterface.php Transport/Receiver/QueueReceiverInterface.php Transport/Receiver/KeepaliveReceiverInterface.php Transport/Receiver/SingleMessageReceiver.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::Value;

use crate::Envelope;
use crate::exception::Result;

/// `ReceiverInterface`.
pub trait ReceiverInterface: Send + Sync {
    /// `get()` (`None`) or `get($fetchSize)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>>;

    /// `ack($envelope)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn ack(&self, envelope: &Envelope) -> Result<()>;

    /// `reject($envelope)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn reject(&self, envelope: &Envelope) -> Result<()>;
}

/// A shared receiver.
pub type Receiver = Arc<dyn ReceiverInterface>;

/// `ListableReceiverInterface`.
pub trait ListableReceiverInterface: ReceiverInterface {
    /// `all($limit)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>>;

    /// `find($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn find(&self, id: &Value) -> Result<Option<Envelope>>;
}

/// `MessageCountAwareInterface`.
pub trait MessageCountAwareInterface: Send + Sync {
    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn get_message_count(&self) -> Result<i64>;
}

/// `QueueReceiverInterface`.
pub trait QueueReceiverInterface: ReceiverInterface {
    /// `getFromQueues($queueNames, $fetchSize)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn get_from_queues(
        &self,
        queue_names: &[String],
        fetch_size: Option<i64>,
    ) -> Result<Vec<Envelope>>;
}

/// `KeepaliveReceiverInterface`.
pub trait KeepaliveReceiverInterface: ReceiverInterface {
    /// `keepalive($envelope, $seconds)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the transport fails.
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()>;
}

/// `SingleMessageReceiver`: gives one envelope once, and passes
/// `ack()` and `reject()` to the receiver it decorates.
pub struct SingleMessageReceiver {
    receiver: Receiver,
    envelope: Envelope,
    has_received: Mutex<bool>,
}

impl SingleMessageReceiver {
    /// `new SingleMessageReceiver($receiver, $envelope)`.
    pub const fn new(receiver: Receiver, envelope: Envelope) -> Self {
        Self {
            receiver,
            envelope,
            has_received: Mutex::new(false),
        }
    }
}

impl ReceiverInterface for SingleMessageReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let mut has_received = self
            .has_received
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *has_received {
            return Ok(Vec::new());
        }
        *has_received = true;
        Ok(vec![self.envelope.clone()])
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.receiver.ack(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.receiver.reject(envelope)
    }
}
