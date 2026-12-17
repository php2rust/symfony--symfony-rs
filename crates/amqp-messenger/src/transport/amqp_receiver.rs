//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpReceiver.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    MessageCountAwareInterface, QueueReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::amqp_received_stamp::AmqpReceivedStamp;
use super::connection::ConnectionInterface;
use crate::ext_amqp::{
    AMQP_NOPARAM, AmqpEnvelope, is_amqp_connection_exception, is_amqp_exception,
};

const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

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

/// Symfony Messenger receiver to get messages from AMQP brokers using PHP's AMQP extension.
pub struct AmqpReceiver {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl AmqpReceiver {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpReceiver";

    /// `new AmqpReceiver($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
        }
    }

    fn get_envelope(&self, queue_name: &str) -> Result<Option<Envelope>> {
        let amqp_envelope = match self.connection.get(queue_name) {
            Ok(envelope) => envelope,
            Err(e) if is_amqp_connection_exception(&e) => {
                // Try to reconnect once to accommodate need for one of the nodes in cluster needing to stop serving the
                // traffic. This may happen for example when one of the nodes in cluster is going into maintenance node.
                // see https://github.com/php-amqplib/php-amqplib/issues/1161
                self.connection
                    .queue(queue_name)
                    .and_then(|queue| queue.get_connection().reconnect())
                    .and_then(|()| self.connection.get(queue_name))
                    .map_err(transport_exception)?
            }
            Err(e) => return Err(transport_exception(e)),
        };

        let Some(amqp_envelope) = amqp_envelope else {
            return Ok(None);
        };

        let body = amqp_envelope.get_body().clone();
        let id = amqp_envelope
            .get_message_id()
            .filter(|id| !id.is_empty() && *id != "0")
            .map(str::to_owned);
        let headers = amqp_envelope.get_headers().clone();
        let mut stamps: Vec<Stamp> = vec![stamp(AmqpReceivedStamp::new(amqp_envelope, queue_name))];
        if let Some(id) = id {
            stamps.push(stamp(TransportMessageIdStamp::new(Value::from(
                id.as_str(),
            ))));
        }

        let mut data = PhpArray::new();
        data.insert("body", Value::String(body));
        data.insert("headers", Value::Array(headers));

        match self.serializer.decode(&data) {
            Ok(envelope) => Ok(Some(
                envelope
                    .without_all(TransportMessageIdStamp::CLASS)
                    .with(stamps),
            )),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                let code = php_value::ops::to_int(&e.code());
                let message: PhpString = e.message();
                let exception =
                    MessengerException::new(ExceptionClass::MessageDecodingFailed(data), message)
                        .with_code(code)
                        .with_previous(e);
                Ok(Some(
                    Envelope::new(Arc::new(exception), Vec::new()).with(stamps),
                ))
            }
            Err(e) => Err(e),
        }
    }

    fn reject_amqp_envelope(&self, amqp_envelope: &AmqpEnvelope, queue_name: &str) -> Result<()> {
        match self
            .connection
            .nack(amqp_envelope, queue_name, AMQP_NOPARAM)
        {
            Ok(_) => Ok(()),
            Err(e) if is_amqp_connection_exception(&e) => self
                .connection
                .queue(queue_name)
                .and_then(|queue| queue.get_connection().reconnect())
                .and_then(|()| {
                    self.connection
                        .nack(amqp_envelope, queue_name, AMQP_NOPARAM)
                })
                .map(|_| ())
                .map_err(transport_exception),
            Err(e) => Err(transport_exception(e)),
        }
    }

    fn find_amqp_stamp(envelope: &Envelope) -> Result<AmqpReceivedStamp> {
        envelope
            .last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No \"AmqpReceivedStamp\" stamp found on the Envelope.",
                )
                .into_throwable()
            })
    }
}

impl ReceiverInterface for AmqpReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let fetch_size = fetch_size.unwrap_or(1).max(1);
        self.get_from_queues(&self.connection.get_queue_names(), Some(fetch_size))
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        let acked = Self::find_amqp_stamp(envelope).and_then(|stamp| {
            self.connection
                .ack(stamp.get_amqp_envelope(), stamp.get_queue_name())
        });
        match acked {
            Ok(_) => Ok(()),
            Err(e) if is_amqp_connection_exception(&e) => Self::find_amqp_stamp(envelope)
                .and_then(|stamp| {
                    self.connection
                        .queue(stamp.get_queue_name())
                        .and_then(|queue| queue.get_connection().reconnect())
                        .and_then(|()| {
                            self.connection
                                .ack(stamp.get_amqp_envelope(), stamp.get_queue_name())
                        })
                })
                .map(|_| ())
                .map_err(transport_exception),
            Err(e) => Err(transport_exception(e)),
        }
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        let stamp = Self::find_amqp_stamp(envelope)?;
        self.reject_amqp_envelope(stamp.get_amqp_envelope(), stamp.get_queue_name())
    }

    fn as_queue_receiver(&self) -> Option<&dyn QueueReceiverInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }
}

impl QueueReceiverInterface for AmqpReceiver {
    fn get_from_queues(
        &self,
        queue_names: &[String],
        fetch_size: Option<i64>,
    ) -> Result<Vec<Envelope>> {
        let fetch_size = fetch_size.unwrap_or(1).max(1);
        let known = self.connection.get_queue_names();
        let queue_names: Vec<String> = queue_names
            .iter()
            .filter(|name| known.contains(name))
            .cloned()
            .collect();
        let mut remaining = fetch_size;
        let mut active_queues = queue_names;
        let mut first_round = true;
        let mut envelopes = Vec::new();

        while !active_queues.is_empty() && (remaining > 0 || first_round) {
            let mut exhausted = Vec::new();
            for (i, queue_name) in active_queues.iter().enumerate() {
                let Some(envelope) = self.get_envelope(queue_name)? else {
                    exhausted.push(i);
                    continue;
                };

                envelopes.push(envelope);
                remaining -= 1;

                if remaining <= 0 && !first_round {
                    return Ok(envelopes);
                }
            }

            first_round = false;
            for i in exhausted.into_iter().rev() {
                active_queues.remove(i);
            }
        }

        Ok(envelopes)
    }
}

impl MessageCountAwareInterface for AmqpReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection
            .count_messages_in_queues()
            .map_err(transport_exception)
    }
}
