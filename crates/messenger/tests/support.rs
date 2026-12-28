//! The test fixtures: messages, stamps and handlers of upstream's
//! `Tests/Fixtures` and of the test files.
//!
//! Upstream: symfony/messenger Tests/Fixtures/DummyMessage.php Tests/Fixtures/DummyMessageInterface.php Tests/Fixtures/ChildDummyMessage.php Tests/Fixtures/SecondMessage.php Tests/Fixtures/AnEnvelopeStamp.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_messenger::container::ContainerInterface;
use php2rs_rustfony_messenger::exception::{
    Result as MessengerResult, Throwable, ThrowableError, ThrowableInterface,
};
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlerFn, HandlersLocator};
use php2rs_rustfony_messenger::inbox::InboxInterface;
use php2rs_rustfony_messenger::middleware::{
    HandleMessageMiddleware, Middleware, MiddlewareInterface, StackInterface, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{STAMP_INTERFACE, Stamp, StampInterface};
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface;
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use php2rs_rustfony_messenger::transport::serialization::{SerializerInterface, classes};
use php2rs_rustfony_messenger::worker::WorkerOptions;
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface, Worker};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_error_handler::Throwable as FlattenThrowable;

pub const DUMMY_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage";
pub const DUMMY_MESSAGE_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessageInterface";
pub const CHILD_DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\ChildDummyMessage";
pub const SECOND_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\SecondMessage";

static DUMMY_MESSAGE_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| ClassInfo::new(DUMMY_MESSAGE).implements(DUMMY_MESSAGE_INTERFACE));
static CHILD_DUMMY_MESSAGE_INFO: LazyLock<ClassInfo> =
    LazyLock::new(|| ClassInfo::new(CHILD_DUMMY_MESSAGE).extends(&DUMMY_MESSAGE_INFO));

/// `DummyMessage` (or `ChildDummyMessage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyMessage {
    pub message: String,
    pub child: bool,
}

impl PhpObject for DummyMessage {
    fn class(&self) -> &str {
        if self.child {
            CHILD_DUMMY_MESSAGE
        } else {
            DUMMY_MESSAGE
        }
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{DUMMY_MESSAGE}\0message"),
            Value::from(self.message.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class_info().is_some_and(|info| {
            info.parents
                .iter()
                .chain(&info.interfaces)
                .any(|c| c == class)
        })
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(if self.child {
            &CHILD_DUMMY_MESSAGE_INFO
        } else {
            &DUMMY_MESSAGE_INFO
        })
    }
}

/// `new DummyMessage($message)`.
pub fn dummy_message(message: &str) -> Object {
    Arc::new(DummyMessage {
        message: message.to_owned(),
        child: false,
    })
}

/// A class without properties: `SecondMessage`, `\stdClass`, ...
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plain(pub &'static str);

impl PhpObject for Plain {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new \stdClass()`.
pub fn std_class() -> Object {
    Arc::new(Plain("stdClass"))
}

/// `new SecondMessage()`.
pub fn second_message() -> Object {
    Arc::new(Plain(SECOND_MESSAGE))
}

/// A stamp class without properties, with its parents and interfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyStamp {
    pub class: &'static str,
    pub parents: &'static [&'static str],
}

impl PhpObject for DummyStamp {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == STAMP_INTERFACE || self.parents.contains(&class)
    }
}

impl StampInterface for DummyStamp {}

/// `new AnEnvelopeStamp()`.
pub fn an_envelope_stamp() -> Stamp {
    Arc::new(DummyStamp {
        class: "Symfony\\Component\\Messenger\\Tests\\Fixtures\\AnEnvelopeStamp",
        parents: &[],
    })
}

/// `assertEquals($expected, $actual)` for envelopes: the same message
/// (by value) and equal stamps, filed under the same classes.
pub fn envelopes_equal(expected: &Envelope, actual: &Envelope) -> bool {
    let message = |e: &Envelope| (e.message_class().to_owned(), e.get_message().properties());
    message(expected) == message(actual)
        && expected.all().len() == actual.all().len()
        && expected
            .all()
            .iter()
            .zip(actual.all())
            .all(|((a, sa), (b, sb))| {
                a == b
                    && sa.len() == sb.len()
                    && sa
                        .iter()
                        .zip(sb)
                        .all(|(x, y)| x.class() == y.class() && x.properties() == y.properties())
            })
}

/// `assertSame($a, $b)` for two stamps.
pub fn same_stamp(a: &Stamp, b: &Stamp) -> bool {
    Arc::ptr_eq(a, b)
}

/// A user exception class: `MyOwnException`, `MyOwnChildException`, or an
/// anonymous `\RuntimeException` with a string code.
#[derive(Debug, Clone)]
pub struct TestException {
    pub class: &'static str,
    pub parents: &'static [&'static str],
    pub message: &'static str,
    pub code: Value,
}

pub const MY_OWN_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\MyOwnException";
pub const MY_OWN_CHILD_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\MyOwnChildException";

impl TestException {
    /// `new MyOwnException($message)`.
    pub fn my_own(message: &'static str) -> Throwable {
        Arc::new(Self {
            class: MY_OWN_EXCEPTION,
            parents: &["Exception"],
            message,
            code: Value::Int(0),
        })
    }

    /// `new MyOwnChildException()`.
    pub fn my_own_child() -> Throwable {
        Arc::new(Self {
            class: MY_OWN_CHILD_EXCEPTION,
            parents: &[MY_OWN_EXCEPTION, "Exception"],
            message: "",
            code: Value::Int(0),
        })
    }
}

impl ThrowableInterface for TestException {
    fn class(&self) -> String {
        self.class.to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.message)
    }

    fn code(&self) -> Value {
        self.code.clone()
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class == self.class || class == "Throwable" || self.parents.contains(&class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for TestException {
    fn class(&self) -> String {
        self.class.to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.message)
    }

    fn code(&self) -> Value {
        self.code.clone()
    }
}

/// `assertSame()` for two lists of exceptions with their keys.
pub fn same_exceptions(expected: &[(Key, &Throwable)], actual: &[(Key, Throwable)]) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|((k1, e1), (k2, e2))| k1 == k2 && Arc::ptr_eq(e1, e2))
}

/// The next middleware of `getStackMock()`: returns the envelope, and
/// counts its calls.
#[derive(Debug, Default)]
pub struct CountingMiddleware {
    pub calls: AtomicUsize,
}

impl MiddlewareInterface for CountingMiddleware {
    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> MessengerResult<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(envelope)
    }
}

/// A middleware of closures (`createMock(MiddlewareInterface::class)`
/// with `willReturnCallback()`), counting its calls.
pub struct CallbackMiddleware {
    pub calls: AtomicUsize,
    #[expect(clippy::type_complexity, reason = "a test double")]
    pub callback:
        Box<dyn Fn(Envelope, &dyn StackInterface) -> MessengerResult<Envelope> + Send + Sync>,
}

impl CallbackMiddleware {
    pub fn new(
        callback: impl Fn(Envelope, &dyn StackInterface) -> MessengerResult<Envelope>
        + Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            callback: Box::new(callback),
        })
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl MiddlewareInterface for CallbackMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> MessengerResult<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        (self.callback)(envelope, stack)
    }
}

/// `MiddlewareTestCase::getStackMock($nextIsCalled)`: the stack, and the
/// counter of the next middleware's calls (`None` for a stack whose
/// `next()` must never be called).
pub fn get_stack_mock(
    next_is_called: bool,
) -> (Box<dyn StackInterface>, Option<Arc<CountingMiddleware>>) {
    if !next_is_called {
        return (Box::new(NeverStack), None);
    }
    let next = Arc::new(CountingMiddleware::default());
    (
        Box::new(StackMiddleware::of(Arc::clone(&next) as Middleware)),
        Some(next),
    )
}

/// A stack whose `next()` must not be called.
struct NeverStack;

impl StackInterface for NeverStack {
    fn next(&self) -> Middleware {
        panic!("StackInterface::next() must not be called");
    }

    fn fork(&self) -> Box<dyn StackInterface> {
        Box::new(Self)
    }
}

/// A handler that records its arguments.
#[derive(Debug, Default)]
pub struct RecordingHandler {
    pub calls: Mutex<Vec<Vec<Value>>>,
}

impl RecordingHandler {
    pub fn handler_fn(self: &Arc<Self>, result: Value) -> HandlerFn {
        let this = Arc::clone(self);
        Arc::new(move |arguments: &[Value]| {
            this.calls.lock().unwrap().push(arguments.to_vec());
            Ok(result.clone())
        })
    }

    pub fn calls(&self) -> Vec<Vec<Value>> {
        self.calls.lock().unwrap().clone()
    }
}

/// `$a === $b` for two objects passed as values.
pub fn same_object(a: &Value, b: &Object) -> bool {
    matches!(a, Value::Object(a) if Arc::ptr_eq(a, b))
}

/// `createMock(MessageBusInterface::class)`: records its calls and
/// answers with `answer`.
pub struct MockBus {
    pub calls: Mutex<Vec<(Object, Vec<Stamp>)>>,
    pub answer: Box<dyn Fn() -> MessengerResult<Envelope> + Send + Sync>,
}

impl MockBus {
    pub fn returning(envelope: Envelope) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::default(),
            answer: Box::new(move || Ok(envelope.clone())),
        })
    }

    pub fn calls(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl MessageBusInterface for MockBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> MessengerResult<Envelope> {
        self.calls.lock().unwrap().push((message, stamps));
        (self.answer)()
    }
}

/// A message of any fixture class, with its parents and interfaces.
#[derive(Debug, Clone, PartialEq)]
pub struct FixtureMessage {
    pub info: ClassInfo,
    pub message: String,
}

impl PhpObject for FixtureMessage {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0message", self.info.name),
            Value::from(self.message.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        self.info
            .parents
            .iter()
            .chain(&self.info.interfaces)
            .any(|c| c == class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }
}

/// `new $class($message)` for a fixture class with these parents
/// (nearest first) and interfaces.
pub fn fixture_message(
    class: &str,
    parents: &[&str],
    interfaces: &[&str],
    message: &str,
) -> Object {
    let mut info = ClassInfo::new(class);
    info.parents = parents.iter().map(|&c| c.to_owned()).collect();
    info.interfaces = interfaces.iter().map(|&c| c.to_owned()).collect();
    Arc::new(FixtureMessage {
        info,
        message: message.to_owned(),
    })
}

/// `new ChildDummyMessage($message)`.
pub fn child_dummy_message(message: &str) -> Object {
    fixture_message(
        CHILD_DUMMY_MESSAGE,
        &[DUMMY_MESSAGE],
        &[DUMMY_MESSAGE_INTERFACE],
        message,
    )
}

/// `createMock(SenderInterface::class)`: records what it sent and returns
/// it (`willReturnArgument(0)`).
#[derive(Debug, Default)]
pub struct MockSender {
    pub sent: Mutex<Vec<Envelope>>,
}

impl MockSender {
    pub const CLASS: &'static str = "MockObject_SenderInterface";

    pub fn sent(&self) -> Vec<Envelope> {
        self.sent.lock().unwrap().clone()
    }
}

impl SenderInterface for MockSender {
    fn send(&self, envelope: Envelope) -> MessengerResult<Envelope> {
        self.sent.lock().unwrap().push(envelope.clone());
        Ok(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

/// `assertSame($expected, $actual)` for envelopes: PHP keeps the same
/// object, so the same message and the same stamps.
pub fn same_envelope(expected: &Envelope, actual: &Envelope) -> bool {
    Arc::ptr_eq(expected.get_message(), actual.get_message())
        && expected.all().len() == actual.all().len()
        && expected
            .all()
            .iter()
            .zip(actual.all())
            .all(|((a, sa), (b, sb))| {
                a == b && sa.len() == sb.len() && sa.iter().zip(sb).all(|(x, y)| same_stamp(x, y))
            })
}

/// `assertSame($expected, $actual)` for lists of envelopes.
pub fn same_envelopes(expected: &[Envelope], actual: &[Envelope]) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|(e, a)| same_envelope(e, a))
}

/// `assertEquals($expected, $actual)` for lists of envelopes.
pub fn envelope_lists_equal(expected: &[Envelope], actual: &[Envelope]) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|(e, a)| envelopes_equal(e, a))
}

type EncodeFn = Box<dyn Fn(&Envelope) -> MessengerResult<PhpArray> + Send + Sync>;
type DecodeFn = Box<dyn Fn(&PhpArray) -> MessengerResult<Envelope> + Send + Sync>;

/// `createStub(SerializerInterface::class)` / `createMock(...)`: its
/// `encode()` and `decode()` callbacks, and how often each ran.
pub struct StubSerializer {
    pub encode: EncodeFn,
    pub decode: DecodeFn,
    pub encoded: AtomicUsize,
    pub decoded: AtomicUsize,
}

impl StubSerializer {
    pub fn new(
        encode: impl Fn(&Envelope) -> MessengerResult<PhpArray> + Send + Sync + 'static,
        decode: impl Fn(&PhpArray) -> MessengerResult<Envelope> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            encode: Box::new(encode),
            decode: Box::new(decode),
            encoded: AtomicUsize::new(0),
            decoded: AtomicUsize::new(0),
        })
    }

    /// A stub nobody configured: `encode()` gives `[]`; `decode()` is
    /// not called.
    pub fn unused() -> Arc<Self> {
        Self::new(
            |_| Ok(PhpArray::new()),
            |_| panic!("decode() was not expected to be called"),
        )
    }

    pub fn encoded(&self) -> usize {
        self.encoded.load(Ordering::SeqCst)
    }
}

impl SerializerInterface for StubSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> MessengerResult<Envelope> {
        self.decoded.fetch_add(1, Ordering::SeqCst);
        (self.decode)(encoded_envelope)
    }

    fn encode(&self, envelope: &Envelope) -> MessengerResult<PhpArray> {
        self.encoded.fetch_add(1, Ordering::SeqCst);
        (self.encode)(envelope)
    }
}

/// A PHP array of string pairs: `['foo' => 'ba']`.
pub fn string_array(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// `createMock(ReceiverInterface::class)`: records `ack()` and `reject()`.
#[derive(Default)]
pub struct MockReceiver {
    pub acked: Mutex<Vec<Envelope>>,
    pub rejected: Mutex<Vec<Envelope>>,
}

impl ReceiverInterface for MockReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> MessengerResult<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, envelope: &Envelope) -> MessengerResult<()> {
        self.acked.lock().unwrap().push(envelope.clone());
        Ok(())
    }

    fn reject(&self, envelope: &Envelope) -> MessengerResult<()> {
        self.rejected.lock().unwrap().push(envelope.clone());
        Ok(())
    }
}

/// `createMock(LoggerInterface::class)`: records every call.
#[derive(Default)]
pub struct RecordingLogger {
    pub records: Mutex<Vec<(LogLevel, String, Context)>>,
}

impl RecordingLogger {
    pub fn records(&self) -> Vec<(LogLevel, String, Context)> {
        self.records.lock().unwrap().clone()
    }

    /// The records of one level: message and context.
    pub fn at(&self, level: LogLevel) -> Vec<(String, Context)> {
        self.records()
            .into_iter()
            .filter(|(l, _, _)| *l == level)
            .map(|(_, message, context)| (message, context))
            .collect()
    }

    /// How often a worker logging here was stopped.
    pub fn stops(&self) -> usize {
        self.records()
            .iter()
            .filter(|(_, message, _)| message == "Stopping worker.")
            .count()
    }
}

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.records
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

/// `createMock(Worker::class)` for its `stop()` calls: a worker without
/// receivers whose logger counts them.
pub fn stop_counting_worker() -> (Worker, Arc<RecordingLogger>) {
    let logger = Arc::new(RecordingLogger::default());
    let worker = Worker::new(
        Vec::new(),
        Arc::new(MessageBus::new(Vec::new())),
        WorkerOptions {
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            ..WorkerOptions::default()
        },
    );
    (worker, logger)
}

/// `new Worker([], new MessageBus())`.
pub fn plain_worker() -> Worker {
    Worker::new(
        Vec::new(),
        Arc::new(MessageBus::new(Vec::new())),
        WorkerOptions::default(),
    )
}

/// `new Envelope($message, $stamps)`, as an object.
pub fn enveloped(message: Object, stamps: Vec<Stamp>) -> Object {
    Envelope::new(message, stamps).into_object()
}

/// `assertEquals($stamp, unserialize(serialize($stamp)))`: equal objects
/// have the same serialization.
pub fn assert_unserializable(stamp: impl StampInterface) -> Object {
    crate::php_serializer_test::load_fixtures();
    let class = stamp.class().to_owned();
    let serialized = serialize(&Value::Object(Arc::new(stamp)));

    let unserialized = classes::unserialize(serialized.as_bytes()).unwrap();
    let Some(Value::Object(object)) = unserialized else {
        panic!("not an object: {unserialized:?}");
    };

    assert_eq!(class, object.class());
    assert_eq!(serialized, serialize(&Value::Object(Arc::clone(&object))));
    object
}

/// `getThrowingStackMock($throwable)`: a stack whose middleware throws.
pub fn throwing_stack(throwable: &Throwable) -> StackMiddleware {
    let throwable = Arc::clone(throwable);
    let next = CallbackMiddleware::new(move |_, _| Err(Arc::clone(&throwable)));
    StackMiddleware::of(next)
}

/// The exception of the `exception` entry of a log context.
pub fn logged_exception(context: &Context) -> Throwable {
    context
        .iter()
        .find_map(|(key, value)| match value {
            ContextValue::Exception(e) if key == "exception" => {
                e.downcast_ref::<ThrowableError>().map(|e| Arc::clone(&e.0))
            }
            _ => None,
        })
        .expect("a logged exception")
}

/// `DummyInbox`.
#[derive(Default)]
pub struct DummyInbox {
    pub records: Mutex<Vec<(String, String)>>,
}

impl DummyInbox {
    pub fn records(&self) -> Vec<(String, String)> {
        self.records.lock().unwrap().clone()
    }
}

impl InboxInterface for DummyInbox {
    fn record(&self, consumer: &str, message_id: &str) -> MessengerResult<bool> {
        let record = (consumer.to_owned(), message_id.to_owned());
        let mut records = self.records.lock().unwrap();
        if records.contains(&record) {
            return Ok(false);
        }
        records.push(record);
        Ok(true)
    }

    fn forget(&self, consumer: &str, message_id: &str) -> MessengerResult<()> {
        self.records
            .lock()
            .unwrap()
            .retain(|(c, id)| c != consumer || id != message_id);
        Ok(())
    }
}

pub const THIRD_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\ThirdMessage";

/// `new ThirdMessage()`.
pub fn third_message() -> Object {
    Arc::new(Plain(THIRD_MESSAGE))
}

/// `createMock(MessageBusInterface::class)`: records the envelopes, and
/// gives the envelope back or throws.
#[derive(Default)]
pub struct RecordingBus {
    pub dispatched: Mutex<Vec<Envelope>>,
    pub throws: Option<Throwable>,
}

impl RecordingBus {
    pub fn dispatched(&self) -> Vec<Envelope> {
        self.dispatched.lock().unwrap().clone()
    }

    /// The only dispatched envelope.
    pub fn one(&self) -> Envelope {
        let dispatched = self.dispatched();
        assert_eq!(1, dispatched.len());
        dispatched[0].clone()
    }
}

impl MessageBusInterface for RecordingBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> MessengerResult<Envelope> {
        let envelope = Envelope::wrap(message, stamps);
        self.dispatched.lock().unwrap().push(envelope.clone());
        match &self.throws {
            Some(throwable) => Err(Arc::clone(throwable)),
            None => Ok(envelope),
        }
    }
}

/// `RecordingMiddleware`: records the envelopes, then calls the next
/// middleware.
#[derive(Default)]
pub struct RecordingMiddleware {
    pub envelopes: Mutex<Vec<Envelope>>,
}

impl RecordingMiddleware {
    pub fn envelopes(&self) -> Vec<Envelope> {
        self.envelopes.lock().unwrap().clone()
    }
}

impl MiddlewareInterface for RecordingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> MessengerResult<Envelope> {
        self.envelopes.lock().unwrap().push(envelope.clone());
        stack.next().handle(envelope, stack)
    }
}

/// `new Container()` whose services are set after it was given away.
pub struct Late<T: ?Sized>(Mutex<Vec<(String, Arc<T>)>>);

/// The same with senders.
pub type LateSenders = Late<dyn SenderInterface>;

impl<T: ?Sized> Default for Late<T> {
    fn default() -> Self {
        Self(Mutex::new(Vec::new()))
    }
}

impl<T: ?Sized> Late<T> {
    /// `set($id, $service)`, also in place of another one.
    pub fn set(&self, id: &str, service: Arc<T>) {
        let mut services = self.0.lock().unwrap();
        services.retain(|(name, _)| name != id);
        services.push((id.to_owned(), service));
    }
}

impl<T: ?Sized + Send + Sync> ContainerInterface<T> for Late<T> {
    fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    fn get(&self, id: &str) -> Option<Arc<T>> {
        let services = self.0.lock().unwrap();
        let service = services.iter().find(|(name, _)| name == id);
        service.map(|(_, service)| Arc::clone(service))
    }
}

/// A sender map: `[$class => $aliases, ...]`.
pub fn senders_map(map: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    map.iter()
        .map(|(class, aliases)| {
            let aliases = aliases.iter().map(|&alias| alias.to_owned()).collect();
            ((*class).to_owned(), aliases)
        })
        .collect()
}

/// `new HandleMessageMiddleware(new HandlersLocator($handlers))`.
pub fn handle_middleware(handlers: Vec<(&str, Vec<HandlerDescriptor>)>) -> Middleware {
    let handlers = handlers
        .into_iter()
        .map(|(class, handlers)| (class.to_owned(), handlers))
        .collect();
    Arc::new(HandleMessageMiddleware::new(
        Arc::new(HandlersLocator::new(handlers)),
        false,
        None,
    ))
}

/// `static function () {}`, as a handler.
pub fn no_op_handler() -> HandlerDescriptor {
    HandlerDescriptor::closure(|_| Ok(Value::Null), PhpArray::new())
}

/// A handler that throws `$exception`.
pub fn throwing_handler(exception: &Throwable) -> HandlerDescriptor {
    let exception = Arc::clone(exception);
    HandlerDescriptor::closure(move |_| Err(Arc::clone(&exception)), PhpArray::new())
}

/// A plain value of a log context.
pub fn logged(context: &Context, name: &str) -> Option<Value> {
    context.iter().find_map(|(key, value)| match value {
        ContextValue::Value(value) if key == name => Some(value.clone()),
        ContextValue::String(value) if key == name => Some(Value::from(value.as_str())),
        _ => None,
    })
}

/// `bin2hex($bytes)`.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}
