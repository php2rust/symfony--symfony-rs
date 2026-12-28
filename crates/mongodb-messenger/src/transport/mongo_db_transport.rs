//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Transport\MongoDbTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Transport/MongoDbTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, QueueReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{SetupableTransportInterface, TransportInterface};

use super::connection::ConnectionInterface;
use super::mongo_db_receiver::MongoDbReceiver;
use super::mongo_db_sender::MongoDbSender;

/// The MongoDB transport: a receiver and a sender on one connection.
pub struct MongoDbTransport {
    connection: Arc<dyn ConnectionInterface>,
    receiver: MongoDbReceiver,
    sender: MongoDbSender,
}

impl MongoDbTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\MongoDbTransport";

    /// `new MongoDbTransport($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        Self {
            receiver: MongoDbReceiver::new(Arc::clone(&connection), Arc::clone(&serializer)),
            sender: MongoDbSender::new(Arc::clone(&connection), serializer),
            connection,
        }
    }
}

impl ReceiverInterface for MongoDbTransport {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.receiver.get(fetch_size)
    }

    fn get_lazily<'a>(
        &'a self,
        queue_names: Option<&[String]>,
        fetch_size: i64,
    ) -> Option<LazyEnvelopes<'a>> {
        self.receiver.get_lazily(queue_names, fetch_size)
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.receiver.ack(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.receiver.reject(envelope)
    }

    fn as_queue_receiver(&self) -> Option<&dyn QueueReceiverInterface> {
        Some(self)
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

    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        Some(self)
    }
}

impl QueueReceiverInterface for MongoDbTransport {
    fn get_from_queues(
        &self,
        queue_names: &[String],
        fetch_size: Option<i64>,
    ) -> Result<Vec<Envelope>> {
        self.receiver.get_from_queues(queue_names, fetch_size)
    }
}

impl KeepaliveReceiverInterface for MongoDbTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.receiver.keepalive(envelope, seconds)
    }
}

impl MessageCountAwareInterface for MongoDbTransport {
    fn get_message_count(&self) -> Result<i64> {
        self.receiver.get_message_count()
    }
}

impl ListableReceiverInterface for MongoDbTransport {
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

impl SenderInterface for MongoDbTransport {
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

impl BatchSenderInterface for MongoDbTransport {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.sender.send_batch(envelopes)
    }
}

impl SetupableTransportInterface for MongoDbTransport {
    fn setup(&self) -> Result<()> {
        self.connection.setup()
    }
}

impl TransportInterface for MongoDbTransport {}
