//! Port of Symfony\Component\Messenger\Transport\InMemory: a transport
//! that keeps its messages in memory, for tests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/InMemory/InMemoryTransport.php Transport/InMemory/InMemoryTransportFactory.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_clock::php::{DateTimeImmutable, DateTimeZone};

use super::receiver::{ListableReceiverInterface, MessageCountAwareInterface, ReceiverInterface};
use super::sender::SenderInterface;
use super::serialization::SerializerInterface;
use super::{Transport, TransportFactoryInterface, TransportInterface};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result};
use crate::stamp::{DelayStamp, ReceivedStamp, TransportMessageIdStamp, TrustStamp};

/// An envelope as the transport keeps it: itself, or the serializer's
/// array (with the serializer that decodes it).
#[derive(Clone)]
enum Encoded {
    Envelope(Envelope),
    Array(PhpArray, Arc<dyn SerializerInterface>),
}

impl Encoded {
    fn decode(&self) -> Result<Envelope> {
        match self {
            Self::Envelope(envelope) => Ok(envelope.clone()),
            Self::Array(array, serializer) => serializer.decode(array),
        }
    }
}

#[derive(Clone)]
struct State {
    sent: Vec<Encoded>,
    acknowledged: Vec<Encoded>,
    rejected: Vec<Encoded>,
    /// `$queue`: id => encoded envelope, in insertion order.
    queue: Vec<(Key, Encoded)>,
    next_id: i64,
    /// `$availableAt`: id => the date (UTC) a delayed message is due.
    available_at: Vec<(Key, DateTimeImmutable)>,
}

impl State {
    fn remove(&mut self, id: &Key) {
        self.queue.retain(|(key, _)| key != id);
        self.available_at.retain(|(key, _)| key != id);
    }
}

/// `InMemoryTransport`.
pub struct InMemoryTransport {
    serializer: Option<Arc<dyn SerializerInterface>>,
    clock: Option<Arc<dyn PsrClockInterface>>,
    state: Mutex<State>,
}

/// `clone $transport`: the copy keeps the messages when the transport is
/// reset.
impl Clone for InMemoryTransport {
    fn clone(&self) -> Self {
        Self {
            serializer: self.serializer.clone(),
            clock: self.clock.clone(),
            state: Mutex::new(self.state().clone()),
        }
    }
}

impl InMemoryTransport {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\InMemory\\InMemoryTransport";

    /// `new InMemoryTransport($serializer, $clock)`.
    pub const fn new(
        serializer: Option<Arc<dyn SerializerInterface>>,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Self {
        Self {
            serializer,
            clock,
            state: Mutex::new(State {
                sent: Vec::new(),
                acknowledged: Vec::new(),
                rejected: Vec::new(),
                queue: Vec::new(),
                next_id: 1,
                available_at: Vec::new(),
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> DateTimeImmutable {
        self.clock.as_ref().map_or_else(
            || {
                // only a timestamp outside of the integers is refused
                DateTimeImmutable::create_from_timestamp(
                    php2rs_compatibility_tools::value::clock::microtime(),
                )
                .unwrap_or_else(|_| DateTimeImmutable::now())
            },
            |clock| clock.now(),
        )
    }

    /// `reset()` (`ResetInterface`): forgets the messages; the next id and
    /// the due dates stay, as upstream.
    pub fn reset(&self) {
        let mut state = self.state();
        state.sent.clear();
        state.queue.clear();
        state.rejected.clear();
        state.acknowledged.clear();
    }

    /// `getAcknowledged()`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    pub fn get_acknowledged(&self) -> Result<Vec<Envelope>> {
        let encoded = self.state().acknowledged.clone();
        Self::decode_all(&encoded)
    }

    /// `getRejected()`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    pub fn get_rejected(&self) -> Result<Vec<Envelope>> {
        let encoded = self.state().rejected.clone();
        Self::decode_all(&encoded)
    }

    /// `getSent()`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    pub fn get_sent(&self) -> Result<Vec<Envelope>> {
        let encoded = self.state().sent.clone();
        Self::decode_all(&encoded)
    }

    fn encode(&self, envelope: &Envelope) -> Result<Encoded> {
        match &self.serializer {
            None => Ok(Encoded::Envelope(envelope.clone())),
            Some(serializer) => serializer
                .encode(envelope)
                .map(|array| Encoded::Array(array, Arc::clone(serializer))),
        }
    }

    fn decode_all(encoded: &[Encoded]) -> Result<Vec<Envelope>> {
        encoded.iter().map(Encoded::decode).collect()
    }

    /// `decodeQueue([$id => $encodedEnvelope])[$id]`.
    fn decode_queued(id: &Key, encoded: &Encoded) -> Result<Envelope> {
        let envelope = encoded.decode()?;
        // the serializer can return an envelope without stamps, as when the message fails to decode
        if envelope.last(TransportMessageIdStamp::CLASS).is_some() {
            return Ok(envelope);
        }
        let id = match id {
            Key::Int(i) => Value::Int(*i),
            Key::Str(s) => Value::String(s.clone()),
        };
        Ok(envelope.with_stamp(TransportMessageIdStamp::new(id)))
    }

    /// The `TransportMessageIdStamp` id as a queue key.
    fn id_of(envelope: &Envelope) -> Result<Key> {
        envelope
            .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
            .and_then(|stamp| Key::from_value(stamp.get_id()))
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No TransportMessageIdStamp found on the Envelope.",
                )
                .into()
            })
    }
}

impl ReceiverInterface for InMemoryTransport {
    fn as_listable_receiver(&self) -> Option<&dyn ListableReceiverInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }

    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let fetch_size = usize::try_from(fetch_size.unwrap_or(1).max(1)).unwrap_or(usize::MAX);
        let now = self.now();
        let due: Vec<(Key, Encoded)> = {
            let state = self.state();
            state
                .queue
                .iter()
                .filter(|(id, _)| {
                    state
                        .available_at
                        .iter()
                        .find(|(key, _)| key == id)
                        .is_none_or(|(_, at)| now >= *at)
                })
                .take(fetch_size)
                .cloned()
                .collect()
        };
        due.iter()
            .map(|(id, encoded)| Self::decode_queued(id, encoded))
            .collect()
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        let encoded = self.encode(envelope)?;
        self.state().acknowledged.push(encoded);
        let id = Self::id_of(envelope)?;
        self.state().remove(&id);
        Ok(())
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        let encoded = self.encode(envelope)?;
        self.state().rejected.push(encoded);
        let id = Self::id_of(envelope)?;
        self.state().remove(&id);
        Ok(())
    }
}

impl MessageCountAwareInterface for InMemoryTransport {
    fn get_message_count(&self) -> Result<i64> {
        Ok(i64::try_from(self.state().queue.len()).unwrap_or(i64::MAX))
    }
}

impl ListableReceiverInterface for InMemoryTransport {
    /// `all($limit)`: the queued envelopes in order, delayed ones included.
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        let queue = self.state().queue.clone();
        let length = match limit {
            None => queue.len(),
            // array_slice(): a negative length stops that far from the end
            Some(limit) => usize::try_from(limit).unwrap_or_else(|_| {
                queue
                    .len()
                    .saturating_sub(usize::try_from(limit.unsigned_abs()).unwrap_or(usize::MAX))
            }),
        };
        queue
            .iter()
            .take(length)
            .map(|(id, encoded)| Self::decode_queued(id, encoded))
            .collect()
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        if !matches!(id, Value::Int(_) | Value::String(_)) {
            return Ok(None);
        }
        let queued = Key::from_value(id).and_then(|id| {
            self.state()
                .queue
                .iter()
                .find(|(key, _)| *key == id)
                .cloned()
        });
        queued
            .map(|(id, encoded)| Self::decode_queued(&id, &encoded))
            .transpose()
    }
}

impl SenderInterface for InMemoryTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let id = {
            let mut state = self.state();
            let id = state.next_id;
            state.next_id += 1;
            id
        };
        let envelope = envelope.with_stamp(TransportMessageIdStamp::new(Value::Int(id)));
        let mut envelope = envelope;
        let mut encoded = self.encode(&envelope)?;
        {
            let mut state = self.state();
            state.sent.push(encoded.clone());
            if self.serializer.is_none()
                && envelope.last(TrustStamp::CLASS).is_none()
                && envelope.last(ReceivedStamp::CLASS).is_none()
            {
                // the envelope is handed back as is: a ReceivedStamp must not hide that it was dispatched in this process
                envelope = envelope.with_stamp(TrustStamp::trusted());
                encoded = Encoded::Envelope(envelope.clone());
            }
            state.queue.push((Key::Int(id), encoded));
        }

        if let Some(delay) = envelope.last_of::<DelayStamp>(DelayStamp::CLASS) {
            let available_at = self
                .now()
                .set_timezone(&DateTimeZone::utc())
                .modify(&format!("+{} milliseconds", delay.get_delay()))
                .map_err(|error| {
                    MessengerException::new(ExceptionClass::Runtime, error.to_string())
                })?;
            self.state().available_at.push((Key::Int(id), available_at));
        }

        Ok(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl TransportInterface for InMemoryTransport {}

/// `InMemoryTransportFactory`: `in-memory://` DSNs; `?serialize=true`
/// gives the transport the serializer.
pub struct InMemoryTransportFactory {
    clock: Option<Arc<dyn PsrClockInterface>>,
    created_transports: Mutex<Vec<Arc<InMemoryTransport>>>,
}

impl InMemoryTransportFactory {
    /// `new InMemoryTransportFactory($clock)`.
    pub const fn new(clock: Option<Arc<dyn PsrClockInterface>>) -> Self {
        Self {
            clock,
            created_transports: Mutex::new(Vec::new()),
        }
    }

    /// `reset()`: resets every transport the factory created.
    pub fn reset(&self) {
        for transport in self
            .created_transports
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            transport.reset();
        }
    }

    /// `createTransport()` as the concrete class.
    pub fn create_in_memory_transport(
        &self,
        dsn: &str,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Arc<InMemoryTransport> {
        let transport = Arc::new(InMemoryTransport::new(
            parse_serialize(dsn).then_some(serializer),
            self.clock.clone(),
        ));
        self.created_transports
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&transport));
        transport
    }
}

impl Default for InMemoryTransportFactory {
    fn default() -> Self {
        Self::new(None)
    }
}

/// `parseDsn($dsn)['serialize']`: `filter_var($query['serialize'] ?? false,
/// FILTER_VALIDATE_BOOL)` over the query string.
fn parse_serialize(dsn: &str) -> bool {
    let Some(query) = dsn.find('?').map(|at| &dsn[at..]) else {
        return false;
    };
    let query = parse_str(query.trim_start_matches('?').as_bytes());
    let serialize = query
        .get(&Key::from("serialize"))
        .cloned()
        .unwrap_or(Value::Bool(false));
    matches!(
        filter_var(&serialize, FILTER_VALIDATE_BOOL, &Value::Null),
        Ok(Value::Bool(true))
    )
}

impl TransportFactoryInterface for InMemoryTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        _options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        Ok(self.create_in_memory_transport(dsn, serializer))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("in-memory://")
    }
}
