//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpTransport.php

use std::sync::{Arc, OnceLock};

use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, MessageCountAwareInterface, QueueReceiverInterface,
    ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_messenger::transport::{
    CloseableTransportInterface, SetupableTransportInterface, TransportInterface,
};

use super::amqp_receiver::AmqpReceiver;
use super::amqp_sender::AmqpSender;
use super::amqp_stamp::register_classes;
use super::connection::ConnectionInterface;

/// The AMQP transport: its receiver and sender on one connection.
pub struct AmqpTransport {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
    receiver: OnceLock<AmqpReceiver>,
    sender: OnceLock<AmqpSender>,
}

impl AmqpTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransport";

    /// `new AmqpTransport($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        register_classes();
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
            receiver: OnceLock::new(),
            sender: OnceLock::new(),
        }
    }

    /// The transport's connection.
    pub const fn connection(&self) -> &Arc<dyn ConnectionInterface> {
        &self.connection
    }

    fn get_receiver(&self) -> &AmqpReceiver {
        self.receiver.get_or_init(|| {
            AmqpReceiver::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            )
        })
    }

    fn get_sender(&self) -> &AmqpSender {
        self.sender.get_or_init(|| {
            AmqpSender::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            )
        })
    }
}

impl ReceiverInterface for AmqpTransport {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.get_receiver().get(Some(fetch_size.unwrap_or(1)))
    }

    fn get_lazily<'a>(
        &'a self,
        queue_names: Option<&[String]>,
        fetch_size: i64,
    ) -> Option<LazyEnvelopes<'a>> {
        self.get_receiver().get_lazily(queue_names, fetch_size)
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.get_receiver().ack(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.get_receiver().reject(envelope)
    }

    fn as_queue_receiver(&self) -> Option<&dyn QueueReceiverInterface> {
        Some(self)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }

    fn is_connection_keepalive_receiver(&self) -> bool {
        true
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

impl QueueReceiverInterface for AmqpTransport {
    fn get_from_queues(
        &self,
        queue_names: &[String],
        fetch_size: Option<i64>,
    ) -> Result<Vec<Envelope>> {
        self.get_receiver()
            .get_from_queues(queue_names, Some(fetch_size.unwrap_or(1)))
    }
}

impl KeepaliveReceiverInterface for AmqpTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.get_receiver().keepalive(envelope, seconds)
    }
}

impl MessageCountAwareInterface for AmqpTransport {
    fn get_message_count(&self) -> Result<i64> {
        self.get_receiver().get_message_count()
    }
}

impl SenderInterface for AmqpTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.get_sender().send(envelope)
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl BatchSenderInterface for AmqpTransport {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.get_sender().send_batch(envelopes)
    }
}

impl SetupableTransportInterface for AmqpTransport {
    fn setup(&self) -> Result<()> {
        self.connection.setup()
    }
}

impl CloseableTransportInterface for AmqpTransport {
    fn close(&self) -> Result<()> {
        self.connection.close()
    }
}

impl TransportInterface for AmqpTransport {}
