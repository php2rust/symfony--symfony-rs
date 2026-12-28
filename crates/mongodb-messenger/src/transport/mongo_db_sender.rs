//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Transport\MongoDbSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Transport/MongoDbSender.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{BatchSendFailedException, Result};
use symfony_messenger::stamp::{
    DelayStamp, RedeliveryStamp, SentToFailureTransportStamp, TransportMessageIdStamp,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use super::connection::{ConnectionInterface, Message};
use crate::stamp::{MongoDbReceivedStamp, MongoDbSessionStamp};

/// Sends messages to the collection.
pub struct MongoDbSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl MongoDbSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\MongoDbSender";

    /// `new MongoDbSender($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        Self {
            connection,
            serializer,
        }
    }

    /// `getMessage($envelope)`: the arguments of `Connection::send()`.
    fn get_message(&self, envelope: &Envelope) -> Result<Message> {
        let encoded_message = self.serializer.encode(envelope)?;

        let received = envelope.last_of::<MongoDbReceivedStamp>(MongoDbReceivedStamp::CLASS);
        // a retry of a message claimed from another queue goes back to the queue it was received from, not to the queue of this transport
        let is_retry = envelope
            .last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS)
            .is_some()
            && envelope
                .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
                .is_none();

        Ok(Message {
            body: encoded_message
                .get(&Key::from("body"))
                .and_then(|body| ops::to_string(body).ok())
                .unwrap_or_default(),
            headers: match encoded_message.get(&Key::from("headers")) {
                Some(Value::Array(headers)) => headers.clone(),
                _ => PhpArray::new(),
            },
            delay: envelope
                .last_of::<DelayStamp>(DelayStamp::CLASS)
                .map_or(0, |stamp| stamp.get_delay()),
            session: envelope
                .last_of::<MongoDbSessionStamp>(MongoDbSessionStamp::CLASS)
                .map(|stamp| Arc::clone(stamp.get_session())),
            queue_name: received
                .filter(|_| is_retry)
                .and_then(|stamp| stamp.get_queue_name().map(str::to_owned)),
        })
    }
}

impl SenderInterface for MongoDbSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let id = self.connection.send(&self.get_message(&envelope)?)?;

        Ok(envelope.with_stamp(TransportMessageIdStamp::new(Value::from(id.to_string()))))
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl BatchSenderInterface for MongoDbSender {
    fn send_batch(&self, mut envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let messages = envelopes
            .iter()
            .map(|(key, envelope)| Ok((key.clone(), self.get_message(envelope)?)))
            .collect::<Result<Vec<_>>>()?;
        let sent = self.connection.send_batch(&messages)?;

        for (key, envelope) in &mut envelopes {
            if let Some((_, id)) = sent.ids.iter().find(|(sent, _)| sent == key) {
                *envelope = envelope
                    .clone()
                    .with_stamp(TransportMessageIdStamp::new(Value::from(id.to_string())));
            }
        }

        if !sent.exceptions.is_empty() {
            envelopes.retain(|(key, _)| sent.exceptions.iter().all(|(failed, _)| failed != key));
            return Err(BatchSendFailedException::new(envelopes, sent.exceptions).into_throwable());
        }

        Ok(envelopes)
    }
}
