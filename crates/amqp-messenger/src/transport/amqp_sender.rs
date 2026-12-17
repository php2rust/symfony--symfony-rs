//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpSender.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result};
use symfony_messenger::stamp::{
    DelayStamp, RedeliveryStamp, SentToFailureTransportStamp, TransportMessageIdStamp, stamp,
};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::amqp_priority_stamp::AmqpPriorityStamp;
use super::amqp_received_stamp::AmqpReceivedStamp;
use super::amqp_stamp::AmqpStamp;
use super::connection::ConnectionInterface;
use crate::ext_amqp::is_amqp_exception;
use crate::php::{get, is_set, string_of};

/// Symfony Messenger sender to send messages to AMQP brokers using PHP's AMQP extension.
pub struct AmqpSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl AmqpSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpSender";

    /// `new AmqpSender($connection, $serializer)`.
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

impl SenderInterface for AmqpSender {
    fn send(&self, mut envelope: Envelope) -> Result<Envelope> {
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

            if !amqp_stamp
                .as_ref()
                .and_then(|s| get(s.get_attributes(), "content_type"))
                .is_some_and(Value::is_truthy)
            {
                let mut attributes = PhpArray::new();
                attributes.insert("content_type", content_type);
                amqp_stamp = Some(AmqpStamp::create_with_attributes(
                    &attributes,
                    amqp_stamp.as_ref(),
                ));
            }
        }

        if let Some(priority_stamp) =
            envelope.last_of::<AmqpPriorityStamp>(AmqpPriorityStamp::CLASS)
        {
            let mut attributes = PhpArray::new();
            attributes.insert("priority", Value::Int(priority_stamp.priority));
            amqp_stamp = Some(AmqpStamp::create_with_attributes(
                &attributes,
                amqp_stamp.as_ref(),
            ));
        }

        if let Some(message_id) = amqp_stamp
            .as_ref()
            .and_then(|s| get(s.get_attributes(), "message_id"))
            .filter(|v| v.is_truthy())
            .cloned()
        {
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
        if let Err(e) = self
            .connection
            .publish(&body, &headers, delay, amqp_stamp.as_ref())
        {
            if is_amqp_exception(&e) {
                return Err(
                    MessengerException::new(ExceptionClass::Transport, e.message())
                        .with_previous(e)
                        .into_throwable(),
                );
            }
            return Err(e);
        }

        Ok(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
