//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpReceiver.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, MessageCountAwareInterface, QueueReceiverInterface,
    ReceiverInterface,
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
    last_queue_name: Mutex<Option<String>>,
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
            last_queue_name: Mutex::new(None),
        }
    }

    /// The generator of `getFromQueues($queueNames, $fetchSize)`.
    fn envelopes(&self, queue_names: &[String], fetch_size: i64) -> AmqpEnvelopes<'_> {
        let fetch_size = fetch_size.max(1);
        let known = self.connection.get_queue_names();
        let mut active_queues: VecDeque<String> = VecDeque::new();
        for name in queue_names {
            if known.contains(name) && !active_queues.contains(name) {
                active_queues.push_back(name.clone());
            }
        }

        if 0 < self.connection.get_prefetch_count() {
            return AmqpEnvelopes {
                receiver: self,
                step: Step::Consume(active_queues.into(), fetch_size),
            };
        }

        let last_queue_name = self.last_queue_name();
        if let Some(i) = active_queues
            .iter()
            .position(|name| Some(name) == last_queue_name.as_ref())
        {
            active_queues.rotate_left(i + 1);
        }
        drop(last_queue_name);

        AmqpEnvelopes {
            receiver: self,
            step: Step::Get(active_queues, fetch_size),
        }
    }

    fn last_queue_name(&self) -> MutexGuard<'_, Option<String>> {
        self.last_queue_name
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn consume(&self, queue_names: &[String], fetch_size: i64) -> Result<Consumed> {
        match self.connection.consume(queue_names, fetch_size) {
            Err(e) if is_amqp_connection_exception(&e) => {
                // reconnect once, as get_envelope() does
                self.connection.clear();
                self.connection.consume(queue_names, fetch_size)
            }
            messages => messages,
        }
        .map(Vec::into_iter)
        .map_err(transport_exception)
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

        self.create_envelope(queue_name, amqp_envelope).map(Some)
    }

    fn create_envelope(&self, queue_name: &str, amqp_envelope: AmqpEnvelope) -> Result<Envelope> {
        let body = amqp_envelope.get_body().clone();
        let id = amqp_envelope
            .get_message_id()
            .filter(|id| !id.is_empty() && *id != "0")
            .map(str::to_owned);
        let headers = amqp_envelope.get_headers().clone();
        let mut extra = PhpArray::new();
        extra.insert("routing_key", Value::from(amqp_envelope.get_routing_key()));
        let mut stamps: Vec<Stamp> = vec![stamp(AmqpReceivedStamp::new(amqp_envelope, queue_name))];
        if let Some(id) = id {
            stamps.push(stamp(TransportMessageIdStamp::new(Value::from(
                id.as_str(),
            ))));
        }

        let mut data = PhpArray::new();
        data.insert("body", Value::String(body));
        data.insert("headers", Value::Array(headers));
        data.insert("extra", Value::Array(extra));

        match self.serializer.decode(&data) {
            Ok(envelope) => Ok(envelope
                .without_all(TransportMessageIdStamp::CLASS)
                .with(stamps)),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                let code = php2rs_compatibility_tools::value::ops::to_int(&e.code());
                let message: PhpString = e.message();
                let exception =
                    MessengerException::new(ExceptionClass::MessageDecodingFailed(data), message)
                        .with_code(code)
                        .with_previous(e);
                Ok(Envelope::new(Arc::new(exception), Vec::new()).with(stamps))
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

/// What `consume()` gave: the queue and the message.
type Consumed = std::vec::IntoIter<(String, AmqpEnvelope)>;

/// Where [`AmqpEnvelopes`] is.
enum Step {
    /// `getFromQueues()`: the queues to ask, and how many messages are left
    /// to give.
    Get(VecDeque<String>, i64),
    /// `consumeFromQueues()`, before `consume()`.
    Consume(Vec<String>, i64),
    /// `consumeFromQueues()`, after it.
    Consumed(Consumed),
}

/// The generator of `getFromQueues()`: it reads each message when it is
/// asked for.
struct AmqpEnvelopes<'a> {
    receiver: &'a AmqpReceiver,
    step: Step,
}

impl AmqpEnvelopes<'_> {
    fn next_envelope(&mut self) -> Result<Option<Envelope>> {
        if let Step::Consume(queue_names, fetch_size) = &self.step {
            self.step = Step::Consumed(self.receiver.consume(queue_names, *fetch_size)?);
        }

        match &mut self.step {
            Step::Get(queue_names, remaining) => {
                if *remaining <= 0 {
                    return Ok(None);
                }

                while let Some(queue_name) = queue_names.pop_front() {
                    let Some(envelope) = self.receiver.get_envelope(&queue_name)? else {
                        continue;
                    };

                    *self.receiver.last_queue_name() = Some(queue_name.clone());
                    *remaining -= 1;
                    queue_names.push_back(queue_name);

                    return Ok(Some(envelope));
                }

                Ok(None)
            }
            Step::Consume(..) => Ok(None),
            Step::Consumed(messages) => messages
                .next()
                .map(|(queue_name, amqp_envelope)| {
                    self.receiver.create_envelope(&queue_name, amqp_envelope)
                })
                .transpose(),
        }
    }
}

impl Iterator for AmqpEnvelopes<'_> {
    type Item = Result<Envelope>;

    fn next(&mut self) -> Option<Self::Item> {
        let envelope = self.next_envelope();
        if envelope.is_err() {
            // a generator that threw is finished
            self.step = Step::Get(VecDeque::new(), 0);
        }
        envelope.transpose()
    }
}

impl ReceiverInterface for AmqpReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let fetch_size = fetch_size.unwrap_or(1).max(1);
        self.get_from_queues(&self.connection.get_queue_names(), Some(fetch_size))
    }

    fn get_lazily<'a>(
        &'a self,
        queue_names: Option<&[String]>,
        fetch_size: i64,
    ) -> Option<LazyEnvelopes<'a>> {
        Some(Box::new(match queue_names {
            Some(queue_names) => self.envelopes(queue_names, fetch_size),
            None => self.envelopes(&self.connection.get_queue_names(), fetch_size),
        }))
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

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }

    fn is_connection_keepalive_receiver(&self) -> bool {
        true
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
        self.envelopes(queue_names, fetch_size.unwrap_or(1))
            .collect()
    }
}

impl KeepaliveReceiverInterface for AmqpReceiver {
    /// AMQP has no per-message deadline to extend, so `seconds` is not used: the
    /// frame sent here only tells the broker that the connection is still alive.
    fn keepalive(&self, envelope: &Envelope, _seconds: Option<i64>) -> Result<()> {
        Self::find_amqp_stamp(envelope)?;

        self.connection.keepalive().map_err(transport_exception)
    }
}

impl MessageCountAwareInterface for AmqpReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection
            .count_messages_in_queues()
            .map_err(transport_exception)
    }
}
