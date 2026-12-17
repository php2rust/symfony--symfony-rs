//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\DoctrineSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/DoctrineSender.php

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::connection::{ConnectionInterface, wrap_dbal};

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

impl SenderInterface for DoctrineSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let encoded_message = self.serializer.encode(&envelope)?;

        let delay = envelope
            .last_of::<DelayStamp>(DelayStamp::CLASS)
            .map_or(0, |stamp| stamp.get_delay());

        let headers = match encoded_message.get(&Key::from("headers")) {
            Some(Value::Null) | None => Value::Array(PhpArray::new()),
            Some(headers) => headers.clone(),
        };
        let body = encoded_message
            .get(&Key::from("body"))
            .and_then(|body| php_value::ops::to_string(body).ok())
            .unwrap_or_else(PhpString::default);
        let id = self
            .connection
            .send(&body, &headers, delay)
            .map_err(wrap_dbal)?;

        Ok(envelope.with_stamp(TransportMessageIdStamp::new(Value::from(id.as_str()))))
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
