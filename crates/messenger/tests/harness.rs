//! The buses, workers and senders of upstream's integration tests.
//!
//! Upstream: symfony/messenger Tests/Fixtures/DummyCommand.php Tests/Fixtures/DummySenderStamp.php

use std::sync::{Arc, Mutex, Once, OnceLock, Weak};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_messenger::event::WorkerMessageFailedEvent;
use php2rs_rustfony_messenger::exception::{BatchSendFailedException, Result, Throwable, thrown};
use php2rs_rustfony_messenger::retry::MultiplierRetryStrategy;
use php2rs_rustfony_messenger::stamp::{
    CausationStamp, CorrelationStamp, MessageIdStamp, PROPAGATED_STAMP_INTERFACE, ReceivedStamp,
    SENDER_STAMP_INTERFACE, STAMP_INTERFACE, Stamp, StampInterface, TransportMessageIdStamp,
    TrustStamp, stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::Receiver;
use php2rs_rustfony_messenger::transport::sender::{
    BatchSenderInterface, KeyedEnvelopes, SenderInterface,
};
use php2rs_rustfony_messenger::transport::serialization::{SerializerInterface, classes};
use php2rs_rustfony_messenger::worker::{RunOptions, WorkerOptions};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface, Worker};
use symfony_clock::{ClockInterface, MockClock};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::support::Plain;

pub const DUMMY_COMMAND: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommand";
pub const DUMMY_SENDER_STAMP: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummySenderStamp";

/// `new DummyCommand()`.
pub fn dummy_command() -> Object {
    Arc::new(Plain(DUMMY_COMMAND))
}

/// A stamp class with one string property and one stamp interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueStamp {
    class: &'static str,
    interface: &'static str,
    property: String,
    pub value: String,
}

impl ValueStamp {
    /// A stamp that implements `PropagatedStampInterface`.
    pub fn propagated(class: &'static str, value: &str) -> Stamp {
        Arc::new(Self {
            class,
            interface: PROPAGATED_STAMP_INTERFACE,
            property: "value".to_owned(),
            value: value.to_owned(),
        })
    }

    /// `new DummySenderStamp($option)`.
    pub fn dummy_sender(option: &str) -> Stamp {
        static REGISTER: Once = Once::new();
        REGISTER.call_once(|| {
            classes::register_stamp(DUMMY_SENDER_STAMP, |properties| {
                match properties.values().next() {
                    Some(Value::String(option)) => Ok(Self::sender(&option.to_string_lossy())),
                    other => panic!("not an option: {other:?}"),
                }
            });
        });
        Arc::new(Self::sender(option))
    }

    fn sender(option: &str) -> Self {
        Self {
            class: DUMMY_SENDER_STAMP,
            interface: SENDER_STAMP_INTERFACE,
            property: format!("\0{DUMMY_SENDER_STAMP}\0option"),
            value: option.to_owned(),
        }
    }
}

impl PhpObject for ValueStamp {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(self.property.as_str(), Value::from(self.value.as_str()));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == STAMP_INTERFACE || class == self.interface
    }
}

impl StampInterface for ValueStamp {}

/// The values of the [`ValueStamp`]s of `class`.
pub fn stamp_values(envelope: &Envelope, class: &str) -> Vec<String> {
    let stamps = envelope.all_of(class).iter();
    stamps
        .map(|stamp| match stamp.properties().values().next() {
            Some(Value::String(value)) => value.to_string_lossy().into_owned(),
            other => panic!("not a value: {other:?}"),
        })
        .collect()
}

/// `$message->getMessage()`, or an empty string for a class without it.
pub fn message_text(message: &Object) -> String {
    match message.properties().values().next() {
        Some(Value::String(text)) => text.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// `$envelope->getMessage()->getMessage()` of each envelope.
pub fn texts<'a>(envelopes: impl IntoIterator<Item = &'a Envelope>) -> Vec<String> {
    envelopes
        .into_iter()
        .map(|envelope| message_text(envelope.get_message()))
        .collect()
}

/// `assertSame($expected, $actual)` for lists of messages.
#[track_caller]
pub fn assert_same_messages(expected: &[&Object], actual: &[Object]) {
    let names = |message: &Object| format!("{} {}", message.class(), message_text(message));
    assert!(
        expected.len() == actual.len()
            && expected.iter().zip(actual).all(|(a, b)| Arc::ptr_eq(a, b)),
        "expected {:?}, got {:?}",
        expected.iter().map(|&m| names(m)).collect::<Vec<_>>(),
        actual.iter().map(names).collect::<Vec<_>>()
    );
}

/// `assertEquals($expected, $actual)` for lists of messages.
#[track_caller]
pub fn assert_equal_messages(expected: &[(&str, &str)], actual: &[Object]) {
    let actual: Vec<_> = actual
        .iter()
        .map(|message| (message.class().to_owned(), message_text(message)))
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(class, text)| ((*class).to_owned(), (*text).to_owned()))
        .collect();
    assert_eq!(expected, actual);
}

/// `$envelope->last(MessageIdStamp::class)?->getId()`.
pub fn message_id(envelope: &Envelope) -> Option<String> {
    let stamp = envelope.last_of::<MessageIdStamp>(MessageIdStamp::CLASS);
    stamp.map(|stamp| stamp.get_id().to_owned())
}

/// `$envelope->last(CorrelationStamp::class)?->getId()`.
pub fn correlation_id(envelope: &Envelope) -> Option<String> {
    let stamp = envelope.last_of::<CorrelationStamp>(CorrelationStamp::CLASS);
    stamp.map(|stamp| stamp.get_id().to_owned())
}

/// `$envelope->last(CausationStamp::class)?->getId()`.
pub fn causation_id(envelope: &Envelope) -> Option<String> {
    let stamp = envelope.last_of::<CausationStamp>(CausationStamp::CLASS);
    stamp.map(|stamp| stamp.get_id().to_owned())
}

/// `$envelope->last(TransportMessageIdStamp::class)?->getId()`.
pub fn transport_id(envelope: &Envelope) -> Option<Value> {
    let stamp = envelope.last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS);
    stamp.map(|stamp| stamp.get_id().clone())
}

pub fn received(transport: &str) -> Stamp {
    stamp(ReceivedStamp::new(transport))
}

/// The answers of `isTrusted()`.
pub fn trust(envelope: &Envelope) -> Vec<bool> {
    envelope
        .all_of(TrustStamp::CLASS)
        .iter()
        .filter_map(php2rs_rustfony_messenger::stamp::stamp_as::<TrustStamp>)
        .map(TrustStamp::is_trusted)
        .collect()
}

/// `&$bus`: a bus that is given to its own handlers and transports before
/// it exists.
#[derive(Clone, Default)]
pub struct LateBus(Arc<OnceLock<Weak<MessageBus>>>);

impl LateBus {
    pub fn set(&self, bus: &Arc<MessageBus>) {
        self.0.set(Arc::downgrade(bus)).unwrap();
    }
}

impl MessageBusInterface for LateBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let bus = self.0.get().and_then(Weak::upgrade).unwrap();
        bus.dispatch(message, stamps)
    }
}

pub fn subscribe(dispatcher: &EventDispatcher, subscriber: impl EventSubscriber + 'static) {
    dispatcher
        .add_subscriber(Arc::new(subscriber) as Arc<dyn EventSubscriber>)
        .unwrap();
}

/// `(new Worker([$name => $receiver], $bus, $dispatcher, clock:
/// $clock))->run()`: the throwable of the last failure while it ran.
pub fn run_worker(
    name: &str,
    receiver: Receiver,
    bus: Arc<dyn MessageBusInterface>,
    dispatcher: &Arc<EventDispatcher>,
    clock: Option<&Arc<MockClock>>,
) -> Option<Throwable> {
    let throwable: Arc<Mutex<Option<Throwable>>> = Arc::default();
    let seen = Arc::clone(&throwable);
    let listener = Listener::closure(move |event, _, _| {
        if let Some(event) = event.downcast_ref::<WorkerMessageFailedEvent>() {
            *seen.lock().unwrap() = Some(Arc::clone(event.get_throwable()));
        }
        Ok(())
    });
    dispatcher
        .add_listener(WorkerMessageFailedEvent::CLASS, listener.clone(), 0)
        .unwrap();
    let worker = Worker::new(
        vec![(name.to_owned(), receiver)],
        bus,
        WorkerOptions {
            event_dispatcher: Some(Arc::clone(dispatcher) as Arc<dyn EventDispatcherInterface>),
            clock: clock.map(|clock| Arc::clone(clock) as Arc<dyn ClockInterface>),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();
    dispatcher
        .remove_listener(WorkerMessageFailedEvent::CLASS, &listener)
        .unwrap();
    throwable.lock().unwrap().take()
}

/// `new InMemoryTransport($serializer, $clock)`.
pub fn in_memory(
    serializer: Option<Arc<dyn SerializerInterface>>,
    clock: Option<&Arc<MockClock>>,
) -> Arc<InMemoryTransport> {
    Arc::new(InMemoryTransport::new(
        serializer,
        clock.map(|clock| Arc::clone(clock) as _),
    ))
}

/// `new MultiplierRetryStrategy($maxRetries, $delay, 1, 0, 0)`.
pub fn retry_strategy(max_retries: i64, delay: i64) -> Arc<MultiplierRetryStrategy> {
    Arc::new(MultiplierRetryStrategy::new(max_retries, delay, 1.0, 0, 0.0).unwrap())
}

/// A sender that fails a number of times before it sends.
pub struct FlakySender {
    sender: Arc<dyn SenderInterface>,
    pub failures: Mutex<usize>,
    message: &'static str,
}

impl FlakySender {
    pub fn new(
        sender: Arc<dyn SenderInterface>,
        failures: usize,
        message: &'static str,
    ) -> Arc<Self> {
        Arc::new(Self {
            sender,
            failures: Mutex::new(failures),
            message,
        })
    }
}

impl SenderInterface for FlakySender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let mut failures = self.failures.lock().unwrap();
        if *failures > 0 {
            *failures -= 1;
            return Err(transport_exception(self.message));
        }
        drop(failures);
        self.sender.send(envelope)
    }

    fn class(&self) -> String {
        "FlakySender".to_owned()
    }
}

/// `new TransportException($message)`.
pub fn transport_exception(message: &str) -> Throwable {
    php2rs_rustfony_messenger::exception::MessengerException::new(
        php2rs_rustfony_messenger::exception::ExceptionClass::Transport,
        message,
    )
    .into()
}

/// A batch sender that records its batches: `BatchDispatcherTestBatchSender`
/// and `OutboxSenderTestBatchSender`.
pub struct RecordingBatchSender {
    prefix: &'static str,
    batches: Mutex<Vec<KeyedEnvelopes>>,
    pub failures: Vec<(Key, Throwable)>,
    pub exception: Option<Throwable>,
}

impl RecordingBatchSender {
    pub const CLASS: &'static str = "BatchDispatcherTestBatchSender";

    /// The ids of the sent messages start with `prefix`.
    pub const fn new(prefix: &'static str) -> Self {
        Self {
            prefix,
            batches: Mutex::new(Vec::new()),
            failures: Vec::new(),
            exception: None,
        }
    }

    pub fn batches(&self) -> Vec<KeyedEnvelopes> {
        self.batches.lock().unwrap().clone()
    }
}

impl SenderInterface for RecordingBatchSender {
    fn send(&self, _envelope: Envelope) -> Result<Envelope> {
        Err(thrown(
            "LogicException",
            "Batches must be sent with sendBatch().",
        ))
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }
}

impl BatchSenderInterface for RecordingBatchSender {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        self.batches.lock().unwrap().push(envelopes.clone());
        if let Some(exception) = &self.exception {
            return Err(Arc::clone(exception));
        }

        let failures: Vec<_> = self
            .failures
            .iter()
            .filter(|(key, _)| envelopes.iter().any(|(k, _)| k == key))
            .cloned()
            .collect();
        let sent = envelopes
            .into_iter()
            .filter(|(key, _)| !failures.iter().any(|(k, _)| k == key))
            .map(|(key, envelope)| {
                let id = format!("{}-{}", self.prefix, message_text(envelope.get_message()));
                let id = stamp(TransportMessageIdStamp::new(Value::from(id)));
                (key, envelope.with([id]))
            })
            .collect();
        if failures.is_empty() {
            Ok(sent)
        } else {
            Err(BatchSendFailedException::new(sent, failures).into_throwable())
        }
    }
}

/// `array_keys($envelopes)`.
pub fn keys<T>(entries: &[(Key, T)]) -> Vec<Key> {
    entries.iter().map(|(key, _)| key.clone()).collect()
}
