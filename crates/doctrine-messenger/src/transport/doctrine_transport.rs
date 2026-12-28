//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\DoctrineTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/DoctrineTransport.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::Value;
use php2rust_doctrine_dbal::schema::Schema;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{SetupableTransportInterface, TransportInterface};

use super::connection::{ConnectionInterface, ExecuteStatement};
use super::dbal::DbalConnection;
use super::doctrine_receiver::DoctrineReceiver;
use super::doctrine_sender::DoctrineSender;

/// The Doctrine transport: a receiver and a sender on one connection.
pub struct DoctrineTransport {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
    receiver: OnceLock<DoctrineReceiver>,
    sender: OnceLock<DoctrineSender>,
}

impl DoctrineTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\DoctrineTransport";

    /// `new DoctrineTransport($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        Self {
            connection,
            serializer,
            receiver: OnceLock::new(),
            sender: OnceLock::new(),
        }
    }

    /// The connection (upstream's private `$connection`).
    pub fn connection(&self) -> &Arc<dyn ConnectionInterface> {
        &self.connection
    }

    /// `configureSchema($schema, $forConnection, $isSameDatabase)`: adds
    /// the table to the schema if this transport uses this connection.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    pub fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &dyn DbalConnection,
        is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> bool,
    ) -> Result<Schema> {
        self.connection
            .configure_schema(schema, for_connection, is_same_database)
    }

    fn get_receiver(&self) -> &DoctrineReceiver {
        self.receiver.get_or_init(|| {
            DoctrineReceiver::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            )
        })
    }

    fn get_sender(&self) -> &DoctrineSender {
        self.sender.get_or_init(|| {
            DoctrineSender::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            )
        })
    }
}

impl ReceiverInterface for DoctrineTransport {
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

impl KeepaliveReceiverInterface for DoctrineTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.get_receiver().keepalive(envelope, seconds)
    }
}

impl MessageCountAwareInterface for DoctrineTransport {
    fn get_message_count(&self) -> Result<i64> {
        self.get_receiver().get_message_count()
    }
}

impl ListableReceiverInterface for DoctrineTransport {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        self.get_receiver().all(limit)
    }

    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        self.get_receiver().all_lazily(limit)
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        self.get_receiver().find(id)
    }
}

impl SenderInterface for DoctrineTransport {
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

impl BatchSenderInterface for DoctrineTransport {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.get_sender().send_batch(envelopes)
    }
}

impl SetupableTransportInterface for DoctrineTransport {
    fn setup(&self) -> Result<()> {
        self.connection.setup()
    }
}

impl TransportInterface for DoctrineTransport {}
