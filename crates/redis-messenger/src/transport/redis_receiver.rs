//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\RedisReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/RedisReceiver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::json::{JsonError, decode_assoc};
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, ReceiverInterface,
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
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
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

    /// `createEnvelopeFromData($id, $data)`.
    fn create_envelope_from_data(&self, id: &Value, data: &Value) -> Result<Option<Envelope>> {
        let Value::Array(data) = data else {
            return Ok(None);
        };

        let Ok(Some(redis_envelope)) = Self::decode_redis_envelope(data) else {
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

    /// `decodeRedisEnvelope($data)`: `null` as `None`, and the
    /// `\JsonException` as an error.
    fn decode_redis_envelope(data: &PhpArray) -> std::result::Result<Option<PhpArray>, JsonError> {
        let field = |name: &str| {
            data.get(&Key::from(name))
                .filter(|value| !matches!(value, Value::Null))
        };

        if let Some(message) = field("message") {
            let Value::String(message) = message else {
                return Ok(None);
            };

            // entries added when the PHP serializer of the Redis extension was the default hold a serialized string
            let unserialized = message
                .as_bytes()
                .starts_with(b"s:")
                .then(|| unserialize(message.as_bytes(), &Classes::new(), &Registry::empty()))
                .flatten();
            let json = match &unserialized {
                Some(Value::String(unserialized)) => unserialized,
                _ => message,
            };

            return Ok(match decode_assoc(json.as_bytes(), 512, true)? {
                Value::Array(redis_envelope) => Some(redis_envelope),
                _ => None,
            });
        }

        let Some(body) = field("body") else {
            return Ok(None);
        };
        let headers = match field("headers") {
            None => PhpArray::new(),
            Some(Value::String(headers)) => match decode_assoc(headers.as_bytes(), 512, true)? {
                Value::Array(headers) => headers,
                _ => PhpArray::new(),
            },
            Some(_) => return Ok(None),
        };

        let mut redis_envelope = PhpArray::new();
        redis_envelope.insert("body", body.clone());
        redis_envelope.insert("headers", Value::Array(headers));
        Ok(Some(redis_envelope))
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
        let data = match &message.data {
            Value::Array(data) => data.clone(),
            _ => PhpArray::new(),
        };

        // no serializer checks an entry that is not an envelope, so its failure keeps only the fields that are strings:
        // a failure transport would read "headers" that the Redis extension turned into an array as the type and stamps of a message
        let entry = || {
            let mut entry = PhpArray::new();
            for (key, value) in data.iter() {
                if matches!(value, Value::String(_)) {
                    entry.insert(key.clone(), value.clone());
                }
            }
            entry
        };

        let redis_envelope = match Self::decode_redis_envelope(&data) {
            Ok(Some(redis_envelope)) => redis_envelope,
            Ok(None) => {
                return Ok(wrap(
                    &entry(),
                    "Could not decode the Redis stream entry: it should have either a \"message\" field that contains a JSON object or a \"body\" field.",
                    0,
                    None,
                )
                .with(stamps));
            }
            Err(e) => {
                let exception: Throwable = Arc::new(Thrown::new(
                    "JsonException",
                    PhpString::from(e.message()),
                    e.code(),
                ));

                return Ok(wrap(
                    &entry(),
                    format!("Could not decode the Redis stream entry: {}", e.message()),
                    e.code(),
                    Some(exception),
                )
                .with(stamps));
            }
        };

        let encoded = Self::encoded_envelope(&redis_envelope);
        match self.serializer.decode(&encoded) {
            Ok(envelope) => Ok(envelope
                .without_all(TransportMessageIdStamp::CLASS)
                .with(stamps)),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                let code = php2rs_compatibility_tools::value::ops::to_int(&e.code());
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
            let mut reject_failure = None;

            for message in &messages {
                if matches!(message.data, Value::Null) {
                    should_retry = true;

                    if let Err(e) = self.connection.reject(&string_of(&message.id)) {
                        if !e.is_a(TRANSPORT_EXCEPTION) {
                            return Err(e);
                        }
                        // the other messages of the batch are in flight already: fail only when none can be returned
                        if e.previous().is_some() {
                            reject_failure.get_or_insert(e);
                        }
                    }

                    continue;
                }

                envelopes.push(self.decode_message(message)?);
            }

            if envelopes.is_empty() {
                if let Some(e) = reject_failure {
                    return Err(e);
                }

                if should_retry {
                    continue;
                }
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
        self.all_lazily(limit).collect()
    }

    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        let messages: Box<dyn Iterator<Item = Result<Message>>> = match limit {
            None => self.connection.find_all_in_batches(),
            limit => match self.connection.find_all(limit) {
                Ok(messages) => Box::new(messages.into_iter().map(Ok)),
                Err(e) => return Box::new(std::iter::once(Err(e))),
            },
        };

        Box::new(messages.filter_map(|message| {
            message
                .and_then(|message| self.create_envelope_from_data(&message.id, &message.data))
                .transpose()
        }))
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        let Some(message) = self.connection.find(id)? else {
            return Ok(None);
        };

        self.create_envelope_from_data(&message.id, &message.data)
    }
}
