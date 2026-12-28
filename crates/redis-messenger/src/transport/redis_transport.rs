//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\RedisTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/RedisTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_messenger::transport::{
    CloseableTransportInterface, SetupableTransportInterface, TransportInterface,
};

use super::connection::ConnectionInterface;
use super::redis_receiver::RedisReceiver;
use super::redis_sender::RedisSender;

/// The Redis transport: a receiver and a sender on one connection.
pub struct RedisTransport {
    connection: Arc<dyn ConnectionInterface>,
    receiver: RedisReceiver,
    sender: RedisSender,
}

impl RedisTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisTransport";

    /// `new RedisTransport($connection, $serializer)`: a `PhpSerializer`
    /// when none is given.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        let serializer: Arc<dyn SerializerInterface> =
            serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new()));
        Self {
            receiver: RedisReceiver::new(Arc::clone(&connection), Some(Arc::clone(&serializer))),
            sender: RedisSender::new(Arc::clone(&connection), serializer),
            connection,
        }
    }

    /// The connection (upstream's private `$connection`, which
    /// `assertDumpEquals` shows).
    pub fn connection(&self) -> &Arc<dyn ConnectionInterface> {
        &self.connection
    }
}

impl ReceiverInterface for RedisTransport {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.receiver.get(Some(fetch_size.unwrap_or(1)))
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

    fn as_listable_receiver(&self) -> Option<&dyn ListableReceiverInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }

    fn as_closeable(&self) -> Option<&dyn CloseableTransportInterface> {
        Some(self)
    }

    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for RedisTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.receiver.keepalive(envelope, seconds)
    }
}

impl MessageCountAwareInterface for RedisTransport {
    fn get_message_count(&self) -> Result<i64> {
        self.receiver.get_message_count()
    }
}

impl ListableReceiverInterface for RedisTransport {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        self.receiver.all(limit)
    }

    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        self.receiver.all_lazily(limit)
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        self.receiver.find(id)
    }
}

impl SenderInterface for RedisTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.sender.send(envelope)
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl BatchSenderInterface for RedisTransport {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.sender.send_batch(envelopes)
    }
}

impl SetupableTransportInterface for RedisTransport {
    fn setup(&self) -> Result<()> {
        self.connection.setup()
    }
}

impl CloseableTransportInterface for RedisTransport {
    fn close(&self) -> Result<()> {
        self.connection.close();
        Ok(())
    }
}

impl TransportInterface for RedisTransport {}
