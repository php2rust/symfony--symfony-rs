//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdTransport.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_messenger::transport::{CloseableTransportInterface, TransportInterface};

use super::beanstalkd_receiver::BeanstalkdReceiver;
use super::beanstalkd_sender::BeanstalkdSender;
use super::beanstalkd_tube_stamp::register_classes;
use super::connection::ConnectionInterface;

/// The Beanstalkd transport: its receiver and sender on one connection.
pub struct BeanstalkdTransport {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
    receiver: OnceLock<BeanstalkdReceiver>,
    sender: OnceLock<BeanstalkdSender>,
}

impl fmt::Debug for BeanstalkdTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BeanstalkdTransport")
            .finish_non_exhaustive()
    }
}

impl BeanstalkdTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransport";

    /// `new BeanstalkdTransport($connection, $serializer)`.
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

    /// The transport's serializer.
    pub const fn serializer(&self) -> &Arc<dyn SerializerInterface> {
        &self.serializer
    }

    fn get_receiver(&self) -> &BeanstalkdReceiver {
        self.receiver.get_or_init(|| {
            BeanstalkdReceiver::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            )
        })
    }

    fn get_sender(&self) -> &BeanstalkdSender {
        self.sender.get_or_init(|| {
            BeanstalkdSender::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            )
        })
    }
}

impl ReceiverInterface for BeanstalkdTransport {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.get_receiver().get(Some(fetch_size.unwrap_or(1)))
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.get_receiver().ack(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.get_receiver().reject(envelope)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }

    fn as_closeable(&self) -> Option<&dyn CloseableTransportInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for BeanstalkdTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.get_receiver().keepalive(envelope, seconds)
    }
}

impl MessageCountAwareInterface for BeanstalkdTransport {
    fn get_message_count(&self) -> Result<i64> {
        self.get_receiver().get_message_count()
    }
}

impl SenderInterface for BeanstalkdTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.get_sender().send(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl CloseableTransportInterface for BeanstalkdTransport {
    fn close(&self) -> Result<()> {
        self.connection.close();
        Ok(())
    }
}

impl TransportInterface for BeanstalkdTransport {}
