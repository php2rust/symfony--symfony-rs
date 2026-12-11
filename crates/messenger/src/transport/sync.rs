//! Port of Symfony\Component\Messenger\Transport\Sync: a transport that
//! handles messages at once, on the bus.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Sync/SyncTransport.php Transport/Sync/SyncTransportFactory.php

use std::sync::Arc;

use php_value::PhpArray;

use super::receiver::ReceiverInterface;
use super::sender::SenderInterface;
use super::serialization::SerializerInterface;
use super::{Transport, TransportFactoryInterface, TransportInterface};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::message_bus::MessageBusInterface;
use crate::stamp::{ReceivedStamp, SentStamp};

/// `SyncTransport`: `send()` dispatches the message on the bus as a
/// received message.
pub struct SyncTransport {
    message_bus: Arc<dyn MessageBusInterface>,
}

impl SyncTransport {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Transport\\Sync\\SyncTransport";

    /// `new SyncTransport($messageBus)`.
    pub const fn new(message_bus: Arc<dyn MessageBusInterface>) -> Self {
        Self { message_bus }
    }
}

fn invalid_argument(message: &str) -> crate::exception::Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into()
}

impl ReceiverInterface for SyncTransport {
    fn is_sync_transport(&self) -> bool {
        true
    }

    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Err(invalid_argument(
            "You cannot receive messages from the Messenger SyncTransport.",
        ))
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Err(invalid_argument(
            "You cannot call ack() on the Messenger SyncTransport.",
        ))
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Err(invalid_argument(
            "You cannot call reject() on the Messenger SyncTransport.",
        ))
    }
}

impl SenderInterface for SyncTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let alias = envelope.last_of::<SentStamp>(SentStamp::CLASS).map_or_else(
            || "sync".to_owned(),
            |sent| match sent.get_sender_alias() {
                Some(alias) if !alias.is_empty() && alias != "0" => alias.clone(),
                _ => sent.get_sender_class().clone(),
            },
        );

        let envelope = envelope.with_stamp(ReceivedStamp::new(alias));

        self.message_bus
            .dispatch(envelope.into_object(), Vec::new())
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl TransportInterface for SyncTransport {}

/// `SyncTransportFactory`: `sync://` DSNs.
pub struct SyncTransportFactory {
    message_bus: Arc<dyn MessageBusInterface>,
}

impl SyncTransportFactory {
    /// `new SyncTransportFactory($messageBus)`.
    pub const fn new(message_bus: Arc<dyn MessageBusInterface>) -> Self {
        Self { message_bus }
    }
}

impl TransportFactoryInterface for SyncTransportFactory {
    fn create_transport(
        &self,
        _dsn: &str,
        _options: &PhpArray,
        _serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        Ok(Arc::new(SyncTransport::new(Arc::clone(&self.message_bus))))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("sync://")
    }
}
