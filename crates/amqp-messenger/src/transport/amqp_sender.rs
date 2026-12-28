//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpSender.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, Result, Throwable,
};
use symfony_messenger::stamp::{
    CorrelationStamp, DelayStamp, MessageIdStamp, RedeliveryStamp, SentToFailureTransportStamp,
    TransportMessageIdStamp, stamp,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::amqp_priority_stamp::AmqpPriorityStamp;
use super::amqp_received_stamp::AmqpReceivedStamp;
use super::amqp_stamp::{AmqpStamp, register_classes};
use super::connection::{BatchMessage, ConnectionInterface};
use crate::ext_amqp::is_amqp_exception;
use crate::php::{get, is_set, string_of};

/// AMQP rejects `message_id` and `correlation_id` values longer than 255 bytes.
const MAX_PROPERTY_LENGTH: usize = 255;

/// `new TransportException($e->getMessage(), 0, $e)` for an
/// `\AMQPException`; any other error as it is.
fn transport_exception(e: Throwable) -> Throwable {
    if !is_amqp_exception(&e) {
        return e;
    }
    MessengerException::new(ExceptionClass::Transport, e.message())
        .with_previous(e)
        .into_throwable()
}

/// `$amqpStamp?->getAttributes()[$name] ?? null`, when truthy.
fn attribute(amqp_stamp: Option<&AmqpStamp>, name: &str) -> Option<Value> {
    amqp_stamp
        .and_then(|s| get(s.get_attributes(), name))
        .filter(|v| v.is_truthy())
        .cloned()
}

/// `AmqpStamp::createWithAttributes([$name => $value], $amqpStamp)`.
fn with_attribute(amqp_stamp: Option<&AmqpStamp>, name: &str, value: Value) -> AmqpStamp {
    let mut attributes = PhpArray::new();
    attributes.insert(name, value);
    AmqpStamp::create_with_attributes(&attributes, amqp_stamp)
}

/// Symfony Messenger sender to send messages to AMQP brokers using PHP's AMQP extension.
pub struct AmqpSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

/// `amqp_stamp` with the ids of the message and of its correlation, where
/// it has none and AMQP accepts them.
fn with_ids(envelope: &Envelope, mut amqp_stamp: Option<AmqpStamp>) -> Option<AmqpStamp> {
    let message_id = envelope
        .last_of::<MessageIdStamp>(MessageIdStamp::CLASS)
        .map(|s| s.get_id().clone());
    let correlation_id = envelope
        .last_of::<CorrelationStamp>(CorrelationStamp::CLASS)
        .map(|s| s.get_id().clone());
    for (name, id) in [
        ("message_id", message_id),
        ("correlation_id", correlation_id),
    ] {
        if let Some(id) = id
            && Value::from(id.as_str()).is_truthy()
            && id.len() <= MAX_PROPERTY_LENGTH
            && attribute(amqp_stamp.as_ref(), name).is_none()
        {
            amqp_stamp = Some(with_attribute(
                amqp_stamp.as_ref(),
                name,
                Value::from(id.as_str()),
            ));
        }
    }
    amqp_stamp
}

impl AmqpSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpSender";

    /// `new AmqpSender($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        register_classes();
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
        }
    }

    /// The envelope to return and the arguments of `Connection::publish()`.
    fn get_message(&self, mut envelope: Envelope) -> Result<(Envelope, BatchMessage)> {
        let mut encoded_message = self.serializer.encode(&envelope)?;

        let delay = envelope
            .last_of::<DelayStamp>(DelayStamp::CLASS)
            .map_or(0, |s| s.get_delay());

        let mut amqp_stamp = envelope.last_of::<AmqpStamp>(AmqpStamp::CLASS);
        let mut headers = match get(&encoded_message, "headers") {
            Some(Value::Array(h)) => h.clone(),
            _ => PhpArray::new(),
        };
        if let Some(content_type) = get(&headers, "Content-Type")
            .filter(|v| v.is_truthy())
            .cloned()
        {
            headers.remove(&Key::from("Content-Type"));
            encoded_message.insert("headers", Value::Array(headers.clone()));

            if attribute(amqp_stamp.as_ref(), "content_type").is_none() {
                amqp_stamp = Some(with_attribute(
                    amqp_stamp.as_ref(),
                    "content_type",
                    content_type,
                ));
            }
        }

        if let Some(priority_stamp) =
            envelope.last_of::<AmqpPriorityStamp>(AmqpPriorityStamp::CLASS)
        {
            amqp_stamp = Some(with_attribute(
                amqp_stamp.as_ref(),
                "priority",
                Value::Int(priority_stamp.priority),
            ));
        }

        amqp_stamp = with_ids(&envelope, amqp_stamp);

        if let Some(message_id) = attribute(amqp_stamp.as_ref(), "message_id") {
            envelope = envelope.with(vec![stamp(TransportMessageIdStamp::new(message_id))]);
        }

        if let Some(amqp_received_stamp) =
            envelope.last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
        {
            let is_same_transport = self
                .connection
                .get_queue_names()
                .iter()
                .any(|name| name == amqp_received_stamp.get_queue_name());
            let routing_key = amqp_stamp
                .as_ref()
                .and_then(AmqpStamp::get_routing_key)
                .map(str::to_owned);
            let has_expiration = amqp_stamp
                .as_ref()
                .is_some_and(|s| is_set(s.get_attributes(), "expiration"));
            let retry = is_same_transport
                && envelope.last(RedeliveryStamp::CLASS).is_some()
                && envelope.last(SentToFailureTransportStamp::CLASS).is_none();
            let created = AmqpStamp::create_from_amqp_envelope(
                amqp_received_stamp.get_amqp_envelope(),
                amqp_stamp.as_ref(),
                retry.then(|| amqp_received_stamp.get_queue_name()),
            );

            amqp_stamp = Some(if is_same_transport {
                created
            } else {
                let mut attributes = created.get_attributes().clone();
                if !has_expiration {
                    attributes.remove(&Key::from("expiration"));
                }
                AmqpStamp::new(routing_key, created.get_flags(), attributes)
            });
        }

        let body = get(&encoded_message, "body").map_or_default(string_of);
        let headers = match get(&encoded_message, "headers") {
            Some(Value::Array(h)) => h.clone(),
            _ => PhpArray::new(),
        };

        Ok((
            envelope,
            BatchMessage {
                body,
                headers,
                delay_in_ms: delay,
                amqp_stamp,
            },
        ))
    }
}

impl SenderInterface for AmqpSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let (envelope, message) = self.get_message(envelope)?;

        self.connection
            .publish(
                &message.body,
                &message.headers,
                message.delay_in_ms,
                message.amqp_stamp.as_ref(),
            )
            .map_err(transport_exception)?;

        Ok(envelope)
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl BatchSenderInterface for AmqpSender {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let mut sent = Vec::with_capacity(envelopes.len());
        let mut messages = Vec::with_capacity(envelopes.len());

        for (key, envelope) in envelopes {
            let (envelope, message) = self.get_message(envelope)?;
            sent.push((key.clone(), envelope));
            messages.push((key, message));
        }

        let exceptions = self
            .connection
            .publish_batch(messages)
            .map_err(transport_exception)?;

        if !exceptions.is_empty() {
            sent.retain(|(key, _)| !exceptions.iter().any(|(failed, _)| failed == key));
            return Err(BatchSendFailedException::new(sent, exceptions).into_throwable());
        }

        Ok(sent)
    }
}
