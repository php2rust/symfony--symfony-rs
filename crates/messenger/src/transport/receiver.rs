//! Port of the receiver interfaces of Symfony\Component\Messenger\Transport\Receiver
//! and of SingleMessageReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Receiver/ReceiverInterface.php Transport/Receiver/ListableReceiverInterface.php Transport/Receiver/MessageCountAwareInterface.php Transport/Receiver/QueueReceiverInterface.php Transport/Receiver/KeepaliveReceiverInterface.php Transport/Receiver/ConnectionKeepaliveReceiverInterface.php Transport/Receiver/SingleMessageReceiver.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;

use super::{CloseableTransportInterface, SetupableTransportInterface};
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

    /// The generator of a receiver that reads each message only when it is
    /// asked for: `get($fetchSize)`, or `getFromQueues($queueNames,
    /// $fetchSize)` with queue names. `None` for a receiver that reads all
    /// of them at once, as [`get()`](Self::get) does.
    fn get_lazily<'a>(
        &'a self,
        _queue_names: Option<&[String]>,
        _fetch_size: i64,
    ) -> Option<LazyEnvelopes<'a>> {
        None
    }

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

    /// `$receiver instanceof QueueReceiverInterface`, as one.
    fn as_queue_receiver(&self) -> Option<&dyn QueueReceiverInterface> {
        None
    }

    /// `$receiver instanceof KeepaliveReceiverInterface`, as one.
    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        None
    }

    /// `$receiver instanceof ConnectionKeepaliveReceiverInterface`: a
    /// receiver whose keepalive applies to its connection, so that the
    /// worker fetches each message of a batch only when it is ready to
    /// handle it.
    fn is_connection_keepalive_receiver(&self) -> bool {
        false
    }

    /// `$receiver instanceof ListableReceiverInterface`, as one.
    fn as_listable_receiver(&self) -> Option<&dyn ListableReceiverInterface> {
        None
    }

    /// `$receiver instanceof MessageCountAwareInterface`, as one.
    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        None
    }

    /// `$receiver instanceof CloseableTransportInterface`, as one.
    fn as_closeable(&self) -> Option<&dyn CloseableTransportInterface> {
        None
    }

    /// `$receiver instanceof SetupableTransportInterface`, as one.
    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        None
    }

    /// `$receiver instanceof SyncTransport`.
    fn is_sync_transport(&self) -> bool {
        false
    }
}

/// The messages of [`ReceiverInterface::get_lazily()`] and
/// [`ListableReceiverInterface::all_lazily()`].
pub type LazyEnvelopes<'a> = Box<dyn Iterator<Item = Result<Envelope>> + 'a>;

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

    /// `all($limit)` of a receiver that gives a generator: the messages are
    /// read while they are consumed. An item is the exception of a read
    /// that failed; nothing follows it.
    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        match self.all(limit) {
            Ok(envelopes) => Box::new(envelopes.into_iter().map(Ok)),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }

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
/// `ack()`, `reject()` and `keepalive()` to the receiver it decorates.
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

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for SingleMessageReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.receiver
            .as_keepalive_receiver()
            .map_or(Ok(()), |receiver| receiver.keepalive(envelope, seconds))
    }
}
