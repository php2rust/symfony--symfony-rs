//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\RedisReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/RedisReceiver.php

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::json::decode_assoc;
use php_value::serialize::{Classes, unserialize};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, MessageCountAwareInterface,
    ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::connection::{ConnectionInterface, Message};
use super::redis_received_stamp::RedisReceivedStamp;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// Reads messages from the stream.
pub struct RedisReceiver {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    php_value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

/// `MessageDecodingFailedException::wrap($encodedEnvelope, $message,
/// $code, $previous)`.
fn wrap(
    encoded: &PhpArray,
    message: impl Into<PhpString>,
    code: i64,
    previous: Option<Throwable>,
) -> Envelope {
    let mut exception = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(encoded.clone()),
        message,
    )
    .with_code(code);
    if let Some(previous) = previous {
        exception = exception.with_previous(previous);
    }
    Envelope::new(Arc::new(exception), Vec::new())
}

impl RedisReceiver {
    /// `new RedisReceiver($connection, $serializer)`: a `PhpSerializer`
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

    fn stamps(id: &Value) -> Vec<Stamp> {
        vec![
            stamp(RedisReceivedStamp::new(string_of(id))),
            stamp(TransportMessageIdStamp::new(id.clone())),
        ]
    }

    /// The envelope to decode: `body` and `headers` when both are there.
    fn encoded_envelope(redis_envelope: &PhpArray) -> PhpArray {
        let body = redis_envelope.get(&Key::from("body"));
        let headers = redis_envelope.get(&Key::from("headers"));
        match (body, headers) {
            (Some(body), Some(headers)) => {
                let mut encoded = PhpArray::new();
                encoded.insert(
                    "body",
                    match body {
                        Value::String(_) => body.clone(),
                        _ => Value::Null,
                    },
                );
                encoded.insert("headers", headers.clone());
                encoded
            }
            _ => redis_envelope.clone(),
        }
    }

    /// `createEnvelopeFromData($id, $json)`.
    fn create_envelope_from_data(
        &self,
        id: &Value,
        json: Option<Value>,
    ) -> Result<Option<Envelope>> {
        let Some(json) = json else {
            return Ok(None);
        };
        let json = php_value::ops::to_string(&json).unwrap_or_default();

        let Ok(Value::Array(redis_envelope)) = decode_assoc(json.as_bytes(), 512, false) else {
            return Ok(None);
        };

        let envelope = match self
            .serializer
            .decode(&Self::encoded_envelope(&redis_envelope))
        {
            Ok(envelope) => envelope,
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => return Ok(None),
            Err(e) => return Err(e),
        };

        let id = Value::from(string_of(id));
        Ok(Some(
            envelope
                .without_all(TransportMessageIdStamp::CLASS)
                .with(Self::stamps(&id)),
        ))
    }

    /// `getMessageField($data)`.
    fn get_message_field(data: &Value) -> Option<Value> {
        let Value::Array(data) = data else {
            return None;
        };
        let message = data
            .get(&Key::from("message"))
            .filter(|v| !matches!(v, Value::Null))
            .cloned()?;

        // entries added when the PHP serializer of the Redis extension was the default hold a serialized string
        if let Value::String(s) = &message
            && s.as_bytes().starts_with(b"s:")
            && let Some(unserialized @ Value::String(_)) =
                unserialize(s.as_bytes(), &Classes::new(), &Registry::empty())
        {
            return Some(unserialized);
        }

        Some(message)
    }

    /// `findRedisReceivedStampId($envelope)`.
    fn find_redis_received_stamp_id(envelope: &Envelope) -> Result<String> {
        envelope
            .last_of::<RedisReceivedStamp>(RedisReceivedStamp::CLASS)
            .map(|stamp| stamp.get_id().to_owned())
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No RedisReceivedStamp found on the Envelope.",
                )
                .into_throwable()
            })
    }

    fn decode_message(&self, message: &Message) -> Result<Envelope> {
        let stamps = Self::stamps(&message.id);
        let Value::Array(data) = &message.data else {
            return Ok(wrap(
                &PhpArray::new(),
                "Could not decode the Redis stream entry: its \"message\" field should contain a JSON object.",
                0,
                None,
            )
            .with(stamps));
        };

        let json = Self::get_message_field(&message.data).map_or_else(Default::default, |v| {
            php_value::ops::to_string(&v).unwrap_or_default()
        });
        let Ok(Value::Array(redis_envelope)) = decode_assoc(json.as_bytes(), 512, false) else {
            return Ok(wrap(
                data,
                "Could not decode the Redis stream entry: its \"message\" field should contain a JSON object.",
                0,
                None,
            )
            .with(stamps));
        };

        let encoded = Self::encoded_envelope(&redis_envelope);
        match self.serializer.decode(&encoded) {
            Ok(envelope) => Ok(envelope
                .without_all(TransportMessageIdStamp::CLASS)
                .with(stamps)),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                let code = php_value::ops::to_int(&e.code());
                Ok(wrap(&encoded, e.message(), code, Some(e)).with(stamps))
            }
            Err(e) => Err(e),
        }
    }
}

impl ReceiverInterface for RedisReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let fetch_size = fetch_size.map_or(1, |n| n.max(1));

        loop {
            let Some(messages) = self.connection.get(fetch_size)? else {
                return Ok(Vec::new());
            };

            let mut envelopes = Vec::new();
            let mut should_retry = false;

            for message in &messages {
                if matches!(message.data, Value::Null) {
                    should_retry = true;

                    if let Err(e) = self.connection.reject(&string_of(&message.id))
                        && (!e.is_a(TRANSPORT_EXCEPTION) || e.previous().is_some())
                    {
                        return Err(e);
                    }

                    continue;
                }

                envelopes.push(self.decode_message(message)?);
            }

            if envelopes.is_empty() && should_retry {
                continue;
            }

            return Ok(envelopes);
        }
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .ack(&Self::find_redis_received_stamp_id(envelope)?)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .reject(&Self::find_redis_received_stamp_id(envelope)?)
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
}

impl KeepaliveReceiverInterface for RedisReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.connection
            .keepalive(&Self::find_redis_received_stamp_id(envelope)?, seconds)
    }
}

impl MessageCountAwareInterface for RedisReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection.get_message_count()
    }
}

impl ListableReceiverInterface for RedisReceiver {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        let messages = self.connection.find_all(limit)?;

        let mut envelopes = Vec::new();
        for message in &messages {
            let data = match &message.data {
                Value::Null => Value::Array(PhpArray::new()),
                other => other.clone(),
            };
            if let Some(envelope) =
                self.create_envelope_from_data(&message.id, Self::get_message_field(&data))?
            {
                envelopes.push(envelope);
            }
        }

        Ok(envelopes)
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        let Some(message) = self.connection.find(id)? else {
            return Ok(None);
        };

        let data = match &message.data {
            Value::Null => Value::Array(PhpArray::new()),
            other => other.clone(),
        };
        self.create_envelope_from_data(&message.id, Self::get_message_field(&data))
    }
}
