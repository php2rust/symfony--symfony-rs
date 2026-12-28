//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\DoctrineSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/DoctrineSender.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::connection::{ConnectionInterface, NewMessage, wrap_dbal};

/// Sends messages to the table.
pub struct DoctrineSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl DoctrineSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\DoctrineSender";

    /// `new DoctrineSender($connection, $serializer)`: a `PhpSerializer`
    /// when none is given.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
        }
    }
}

/// The encoded message and its delay, as the arguments of
/// `Connection::send()`.
fn new_message(serializer: &dyn SerializerInterface, envelope: &Envelope) -> Result<NewMessage> {
    let encoded_message = serializer.encode(envelope)?;

    let delay = envelope
        .last_of::<DelayStamp>(DelayStamp::CLASS)
        .map_or(0, |stamp| stamp.get_delay());

    let headers = match encoded_message.get(&Key::from("headers")) {
        Some(Value::Null) | None => Value::Array(PhpArray::new()),
        Some(headers) => headers.clone(),
    };
    let body = encoded_message
        .get(&Key::from("body"))
        .and_then(|body| php2rs_compatibility_tools::value::ops::to_string(body).ok())
        .unwrap_or_else(PhpString::default);

    Ok(NewMessage {
        body,
        headers,
        delay,
    })
}

impl SenderInterface for DoctrineSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let message = new_message(self.serializer.as_ref(), &envelope)?;
        let id = self
            .connection
            .send(&message.body, &message.headers, message.delay)
            .map_err(wrap_dbal)?;

        Ok(envelope.with_stamp(TransportMessageIdStamp::new(Value::from(id.as_str()))))
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl BatchSenderInterface for DoctrineSender {
    fn send_batch(&self, mut envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let messages = envelopes
            .iter()
            .map(|(key, envelope)| {
                Ok((
                    key.clone(),
                    new_message(self.serializer.as_ref(), envelope)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;

        let ids: HashMap<Key, String> = self
            .connection
            .send_batch(&messages)
            .map_err(wrap_dbal)?
            .into_iter()
            .collect();

        for (key, envelope) in &mut envelopes {
            if let Some(id) = ids.get(key) {
                *envelope = envelope
                    .clone()
                    .with_stamp(TransportMessageIdStamp::new(Value::from(id.as_str())));
            }
        }

        Ok(envelopes)
    }
}
