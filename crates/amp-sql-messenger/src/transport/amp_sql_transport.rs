//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\AmpSqlTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/AmpSqlTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{
    CloseableTransportInterface, SetupableTransportInterface, TransportInterface,
};

use super::amp_sql_receiver::AmpSqlReceiver;
use super::amp_sql_sender::AmpSqlSender;
use super::connection::Connection;

/// The SQL transport: a receiver and a sender on one connection.
pub struct AmpSqlTransport {
    connection: Arc<Connection>,
    receiver: AmpSqlReceiver,
    sender: AmpSqlSender,
}

impl AmpSqlTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlTransport";

    /// `new AmpSqlTransport($connection, $serializer)`.
    pub fn new(connection: Arc<Connection>, serializer: Arc<dyn SerializerInterface>) -> Self {
        Self {
            receiver: AmpSqlReceiver::new(Arc::clone(&connection), Arc::clone(&serializer)),
            sender: AmpSqlSender::new(Arc::clone(&connection), serializer),
            connection,
        }
    }
}

impl ReceiverInterface for AmpSqlTransport {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.receiver.get(fetch_size)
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

    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        Some(self)
    }

    fn as_closeable(&self) -> Option<&dyn CloseableTransportInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for AmpSqlTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.receiver.keepalive(envelope, seconds)
    }
}

impl MessageCountAwareInterface for AmpSqlTransport {
    fn get_message_count(&self) -> Result<i64> {
        self.receiver.get_message_count()
    }
}

impl ListableReceiverInterface for AmpSqlTransport {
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

impl SenderInterface for AmpSqlTransport {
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

impl BatchSenderInterface for AmpSqlTransport {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.sender.send_batch(envelopes)
    }
}

impl SetupableTransportInterface for AmpSqlTransport {
    fn setup(&self) -> Result<()> {
        self.connection.setup()
    }
}

impl CloseableTransportInterface for AmpSqlTransport {
    fn close(&self) -> Result<()> {
        self.connection.close();
        Ok(())
    }
}

impl TransportInterface for AmpSqlTransport {}
