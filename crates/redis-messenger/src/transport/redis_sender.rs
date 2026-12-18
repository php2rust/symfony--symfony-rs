//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\RedisSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/RedisSender.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::SerializerInterface;

use super::connection::ConnectionInterface;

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
}

impl SenderInterface for RedisSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let encoded_message = self.serializer.encode(&envelope)?;

        let delay_in_ms = envelope
            .last_of::<DelayStamp>(DelayStamp::CLASS)
            .map_or(0, |stamp| stamp.get_delay());

        let headers = match encoded_message.get(&Key::from("headers")) {
            Some(Value::Null) | None => Value::Array(PhpArray::new()),
            Some(headers) => headers.clone(),
        };
        let body = encoded_message
            .get(&Key::from("body"))
            .cloned()
            .unwrap_or(Value::Null);
        let id = self.connection.add(&body, &headers, delay_in_ms)?;

        Ok(envelope.with_stamp(TransportMessageIdStamp::new(Value::from(id.as_str()))))
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
