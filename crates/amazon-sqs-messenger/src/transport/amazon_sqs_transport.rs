//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsTransport.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! `ResetInterface::reset()` is the inherent [`AmazonSqsTransport::reset`].
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsTransport.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use async_aws_core::SharedLogger;
use php2rs_compatibility_tools::value::Key;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, Result,
};
use symfony_messenger::stamp::{RedeliveryStamp, SentForRetryStamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_messenger::transport::{
    CloseableTransportInterface, SetupableTransportInterface, TransportInterface,
};

use super::amazon_sqs_receiver::{AmazonSqsReceiver, wrap_async_aws};
use super::amazon_sqs_sender::AmazonSqsSender;
use super::connection::ConnectionInterface;
use super::sender_stamps::register_classes;

/// A lock already holding `value`, when there is one.
fn once<T>(value: Option<T>) -> OnceLock<T> {
    let lock = OnceLock::new();
    if let Some(value) = value {
        let _set = lock.set(value);
    }
    lock
}

/// The Amazon SQS transport: its receiver and sender on one connection.
pub struct AmazonSqsTransport {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
    receiver: OnceLock<Arc<dyn ReceiverInterface>>,
    sender: OnceLock<Arc<dyn SenderInterface>>,
    handle_retries: bool,
    logger: Option<SharedLogger>,
}

impl fmt::Debug for AmazonSqsTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AmazonSqsTransport")
            .field("handle_retries", &self.handle_retries)
            .finish_non_exhaustive()
    }
}

impl AmazonSqsTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsTransport";

    /// `new AmazonSqsTransport($connection, $serializer, $receiver,
    /// $sender, $handleRetries)`. The receiver must be message count
    /// aware, as upstream's `ReceiverInterface&MessageCountAwareInterface`
    /// type asks.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
        receiver: Option<Arc<dyn ReceiverInterface>>,
        sender: Option<Arc<dyn SenderInterface>>,
        handle_retries: bool,
    ) -> Self {
        register_classes();
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
            receiver: once(receiver),
            sender: once(sender),
            handle_retries,
            logger: None,
        }
    }

    /// The constructor's `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Option<SharedLogger>) -> Self {
        self.logger = logger;
        self
    }

    /// The transport's connection.
    pub const fn connection(&self) -> &Arc<dyn ConnectionInterface> {
        &self.connection
    }

    /// `reset()`.
    ///
    /// # Errors
    ///
    /// A `TransportException` for an async-aws exception.
    pub fn reset(&self) -> Result<()> {
        self.connection.reset().map_err(wrap_async_aws)
    }

    fn get_receiver(&self) -> &Arc<dyn ReceiverInterface> {
        self.receiver.get_or_init(|| {
            Arc::new(AmazonSqsReceiver::new(
                Arc::clone(&self.connection),
                Some(Arc::clone(&self.serializer)),
            ))
        })
    }

    fn get_sender(&self) -> &Arc<dyn SenderInterface> {
        self.sender.get_or_init(|| {
            Arc::new(
                AmazonSqsSender::new(Arc::clone(&self.connection), Arc::clone(&self.serializer))
                    .with_logger(self.logger.clone()),
            )
        })
    }

    fn is_redelivered(envelope: &Envelope) -> bool {
        0 < RedeliveryStamp::get_retry_count_from_envelope(envelope)
    }
}

impl ReceiverInterface for AmazonSqsTransport {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.get_receiver().get(Some(fetch_size.unwrap_or(1)))
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        if !self.handle_retries
            && envelope
                .last_of::<SentForRetryStamp>(SentForRetryStamp::CLASS)
                .is_some_and(|stamp| *stamp.is_sent())
        {
            return self.get_receiver().reject(envelope);
        }

        self.get_receiver().ack(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.get_receiver().reject(envelope)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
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

impl KeepaliveReceiverInterface for AmazonSqsTransport {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        match self.get_receiver().as_keepalive_receiver() {
            Some(receiver) => receiver.keepalive(envelope, seconds),
            None => Ok(()),
        }
    }
}

impl MessageCountAwareInterface for AmazonSqsTransport {
    fn get_message_count(&self) -> Result<i64> {
        match self.get_receiver().as_message_count_aware() {
            Some(receiver) => receiver.get_message_count(),
            None => Err(MessengerException::new(
                ExceptionClass::Logic,
                "The receiver of the Amazon SQS transport is not message count aware.",
            )
            .into_throwable()),
        }
    }
}

impl SenderInterface for AmazonSqsTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        if !self.handle_retries && Self::is_redelivered(&envelope) {
            return Ok(envelope);
        }

        self.get_sender().send(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }
}

impl BatchSenderInterface for AmazonSqsTransport {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        if let Some(sender) = self.get_sender().as_batch_sender()
            && (self.handle_retries
                || !envelopes
                    .iter()
                    .any(|(_, envelope)| Self::is_redelivered(envelope)))
        {
            return sender.send_batch(envelopes);
        }

        let keys: Vec<Key> = envelopes.iter().map(|(key, _)| key.clone()).collect();
        let mut sent = KeyedEnvelopes::with_capacity(envelopes.len());

        for (key, envelope) in envelopes {
            match self.send(envelope) {
                Ok(envelope) => sent.push((key, envelope)),
                Err(e) => {
                    let exceptions = keys
                        .into_iter()
                        .skip(sent.len())
                        .map(|key| (key, Arc::clone(&e)))
                        .collect();
                    return Err(BatchSendFailedException::new(sent, exceptions).into_throwable());
                }
            }
        }

        Ok(sent)
    }
}

impl SetupableTransportInterface for AmazonSqsTransport {
    fn setup(&self) -> Result<()> {
        self.connection.setup().map_err(wrap_async_aws)
    }
}

impl CloseableTransportInterface for AmazonSqsTransport {
    fn close(&self) -> Result<()> {
        self.reset()
    }
}

impl TransportInterface for AmazonSqsTransport {}
