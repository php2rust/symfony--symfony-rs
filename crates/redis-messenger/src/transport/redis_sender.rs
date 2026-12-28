//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\RedisSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/RedisSender.php

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{BatchSendFailedException, Result};
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use super::connection::{ConnectionInterface, NewMessage};

/// Sends messages to the stream.
pub struct RedisSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl RedisSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisSender";

    /// `new RedisSender($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        Self {
            connection,
            serializer,
        }
    }

    /// `getMessage($envelope)`: the arguments of `Connection::add()`.
    fn get_message(&self, envelope: &Envelope) -> Result<NewMessage> {
        let encoded_message = self.serializer.encode(envelope)?;

        Ok(NewMessage {
            body: encoded_message
                .get(&Key::from("body"))
                .cloned()
                .unwrap_or(Value::Null),
            headers: match encoded_message.get(&Key::from("headers")) {
                Some(Value::Null) | None => Value::Array(PhpArray::new()),
                Some(headers) => headers.clone(),
            },
            delay_in_ms: envelope
                .last_of::<DelayStamp>(DelayStamp::CLASS)
                .map_or(0, |stamp| stamp.get_delay()),
        })
    }
}

impl BatchSenderInterface for RedisSender {
    fn send_batch(&self, mut envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let messages = envelopes
            .iter()
            .map(|(key, envelope)| Ok((key.clone(), self.get_message(envelope)?)))
            .collect::<Result<Vec<_>>>()?;
        let batch = self.connection.add_batch(&messages)?;

        let ids: HashMap<Key, String> = batch.ids.into_iter().collect();
        for (key, envelope) in &mut envelopes {
            if let Some(id) = ids.get(key) {
                *envelope = envelope
                    .clone()
                    .with_stamp(TransportMessageIdStamp::new(Value::from(id.as_str())));
            }
        }

        if !batch.exceptions.is_empty() {
            let failed: HashSet<&Key> = batch.exceptions.iter().map(|(key, _)| key).collect();
            envelopes.retain(|(key, _)| !failed.contains(key));

            return Err(BatchSendFailedException::new(envelopes, batch.exceptions).into_throwable());
        }

        Ok(envelopes)
    }
}

impl SenderInterface for RedisSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let message = self.get_message(&envelope)?;
        let id = self
            .connection
            .add(&message.body, &message.headers, message.delay_in_ms)?;

        Ok(envelope.with_stamp(TransportMessageIdStamp::new(Value::from(id.as_str()))))
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
