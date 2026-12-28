//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\AmpSqlSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/AmpSqlSender.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result};
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use super::connection::{Connection, Message};

/// Sends messages to the table.
pub struct AmpSqlSender {
    connection: Arc<Connection>,
    serializer: Arc<dyn SerializerInterface>,
}

impl AmpSqlSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlSender";

    /// `new AmpSqlSender($connection, $serializer)`.
    pub fn new(connection: Arc<Connection>, serializer: Arc<dyn SerializerInterface>) -> Self {
        Self {
            connection,
            serializer,
        }
    }

    /// `getMessage($envelope)`: the arguments of [`Connection::send()`].
    fn get_message(&self, envelope: &Envelope) -> Result<Message> {
        let encoded_message = self.serializer.encode(envelope).map_err(|_| {
            // the error may have the contents of the message
            MessengerException::new(
                ExceptionClass::Transport,
                "Could not encode the message for AMPHP SQL.",
            )
            .into_throwable()
        })?;

        let body = encoded_message
            .get(&Key::from("body"))
            .and_then(|body| php2rs_compatibility_tools::value::ops::to_string(body).ok())
            .unwrap_or_else(PhpString::default);
        let headers = match encoded_message.get(&Key::from("headers")) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        let delay = envelope
            .last_of::<DelayStamp>(DelayStamp::CLASS)
            .map_or(0, |stamp| stamp.get_delay());

        Ok((body, headers, delay))
    }
}

impl SenderInterface for AmpSqlSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let id = self.connection.send(&self.get_message(&envelope)?)?;

        Ok(envelope.with_stamp(TransportMessageIdStamp::new(id)))
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl BatchSenderInterface for AmpSqlSender {
    fn send_batch(&self, mut envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let messages = envelopes
            .iter()
            .map(|(key, envelope)| Ok((key.clone(), self.get_message(envelope)?)))
            .collect::<Result<Vec<_>>>()?;
        let mut ids: HashMap<Key, Value> =
            self.connection.send_batch(&messages)?.into_iter().collect();

        for (key, envelope) in &mut envelopes {
            if let Some(id) = ids.remove(key) {
                *envelope = envelope
                    .clone()
                    .with_stamp(TransportMessageIdStamp::new(id));
            }
        }

        Ok(envelopes)
    }
}
