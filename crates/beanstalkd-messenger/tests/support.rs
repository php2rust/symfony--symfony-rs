//! The test doubles of upstream's tests: PHPUnit mocks of Pheanstalk's
//! client (the tests' `PheanstalkInterface`), of the transport's
//! `Connection` and of `SerializerInterface`, and the fixture message.
//!
//! A mock records each method's expectation (`expects()`, `with()`,
//! `willReturn()`...) and checks the call count when it is dropped, as
//! PHPUnit does at the end of a test. A method without a configured
//! return value returns what PHPUnit generates from its declared return
//! type.
//!
//! Upstream: none

use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use pheanstalk::{
    Error as PheanstalkError, Job, JobId, JobIdInterface, JobStats, PheanstalkClientInterface,
    PheanstalkManagerInterface, PheanstalkPublisherInterface, PheanstalkSubscriberInterface,
    ServerStats, TubeList, TubeName, TubeStats,
};
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_beanstalkd_messenger::transport::{BeanstalkdEnvelope, ConnectionInterface};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable};
use symfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use symfony_messenger::transport::serialization::{Serializer, SerializerInterface, classes};
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, DateTimeNormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};

pub const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Tests\\Fixtures\\DummyMessage";

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many times a method must be called.
#[derive(Debug, Clone, Copy)]
#[expect(
    dead_code,
    reason = "the mock API mirrors PHPUnit; not every test uses every part"
)]
pub enum Times {
    Any,
    Never,
    Once,
    Exactly(usize),
}

type Callback = Arc<Mutex<Box<dyn FnMut(&[Value]) -> Result<Value> + Send>>>;

#[expect(
    dead_code,
    reason = "the mock API mirrors PHPUnit; not every test uses every part"
)]
enum Will {
    Default,
    Return(Value),
    Consecutive(VecDeque<Value>),
    Throw(Throwable),
    Callback(Callback),
}

/// One configured method: `$mock->expects($times)->method($name)->with(...)->will...()`.
pub struct Expect {
    times: Times,
    with: Option<Vec<Value>>,
    will: Will,
}

#[expect(
    dead_code,
    reason = "the mock API mirrors PHPUnit; not every test uses every part"
)]
impl Expect {
    /// `$mock->method($name)`.
    pub const fn any() -> Self {
        Self::times(Times::Any)
    }

    /// `$this->once()`.
    pub const fn once() -> Self {
        Self::times(Times::Once)
    }

    /// `$this->never()`.
    pub const fn never() -> Self {
        Self::times(Times::Never)
    }

    /// `$this->exactly($n)`.
    pub const fn exactly(n: usize) -> Self {
        Self::times(Times::Exactly(n))
    }

    const fn times(times: Times) -> Self {
        Self {
            times,
            with: None,
            will: Will::Default,
        }
    }

    /// `->with(...$args)`: the first arguments, compared with `==`.
    #[must_use]
    pub fn with(mut self, args: Vec<Value>) -> Self {
        self.with = Some(args);
        self
    }

    /// `->willReturn($value)`.
    #[must_use]
    pub fn returns(mut self, value: impl Into<Value>) -> Self {
        self.will = Will::Return(value.into());
        self
    }

    /// `->willReturnOnConsecutiveCalls(...$values)`.
    #[must_use]
    pub fn consecutive(mut self, values: Vec<Value>) -> Self {
        self.will = Will::Consecutive(values.into());
        self
    }

    /// `->willThrowException($e)`.
    #[must_use]
    pub fn throws(mut self, e: Throwable) -> Self {
        self.will = Will::Throw(e);
        self
    }

    /// `->willReturnCallback($callback)`.
    #[must_use]
    pub fn callback(
        mut self,
        callback: impl FnMut(&[Value]) -> Result<Value> + Send + 'static,
    ) -> Self {
        self.will = Will::Callback(Arc::new(Mutex::new(Box::new(callback))));
        self
    }
}

/// A PHPUnit mock: its configured methods and their call counts.
pub struct Mock {
    class: &'static str,
    methods: Mutex<HashMap<String, (Expect, usize)>>,
    default: fn(&str) -> Value,
}

impl Mock {
    pub fn new(class: &'static str, default: fn(&str) -> Value) -> Self {
        Self {
            class,
            methods: Mutex::new(HashMap::new()),
            default,
        }
    }

    /// Configures `method` (case-insensitive, as PHP method names).
    pub fn on(&self, method: &str, expect: Expect) {
        lock(&self.methods).insert(method.to_ascii_lowercase(), (expect, 0));
    }

    /// A call of `method` with `args`.
    pub fn call(&self, method: &str, args: &[Value]) -> Result<Value> {
        let name = method.to_ascii_lowercase();
        let callback = {
            let mut methods = lock(&self.methods);
            let Some((expect, count)) = methods.get_mut(&name) else {
                return Ok((self.default)(&name));
            };
            *count += 1;
            if matches!(expect.times, Times::Never) {
                drop(methods);
                panic!("{}::{method}() was not expected to be called.", self.class);
            }
            if let Some(with) = &expect.with {
                for (i, expected) in with.iter().enumerate() {
                    let actual = args.get(i).cloned().unwrap_or(Value::Null);
                    assert!(
                        loose_equals(expected, &actual),
                        "Parameter {i} for invocation {}::{method}() does not match: expected {expected:?}, got {actual:?}",
                        self.class
                    );
                }
            }
            match &mut expect.will {
                Will::Default => return Ok((self.default)(&name)),
                Will::Return(v) => return Ok(v.clone()),
                Will::Consecutive(values) => {
                    return Ok(values.pop_front().unwrap_or_else(|| (self.default)(&name)));
                }
                Will::Throw(e) => return Err(Arc::clone(e)),
                Will::Callback(callback) => Arc::clone(callback),
            }
        };
        let mut callback = lock(&callback);
        callback(args)
    }

    fn verify(&self) {
        for (method, (expect, count)) in lock(&self.methods).iter() {
            let ok = match expect.times {
                Times::Any => true,
                Times::Never => *count == 0,
                Times::Once => *count == 1,
                Times::Exactly(n) => *count == n,
            };
            assert!(
                ok,
                "Expectation failed for method name is \"{method}\" of {} when invoked {:?}; it was invoked {count} time(s).",
                self.class, expect.times
            );
        }
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.verify();
        }
    }
}

/// `[$k1 => $v1, ...]`.
pub fn map(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(Key::from(k), v);
    }
    array
}

/// `[$k1 => $v1, ...]` as a value.
pub fn map_value(pairs: Vec<(&str, Value)>) -> Value {
    Value::Array(map(pairs))
}

/// What a configured client method gives: its value, or the exception.
pub type Answer = std::result::Result<Box<dyn Any + Send>, PheanstalkError>;

type ClientCallback = Arc<Mutex<Box<dyn FnMut(&[Value]) -> Answer + Send>>>;

enum ClientWill {
    Default,
    Always(ClientCallback),
    Consecutive(VecDeque<ClientCallback>),
}

/// One configured method of [`MockClient`].
pub struct ClientExpect {
    times: Times,
    with: Option<Vec<Value>>,
    will: ClientWill,
}

fn callback(f: impl FnMut(&[Value]) -> Answer + Send + 'static) -> ClientCallback {
    Arc::new(Mutex::new(Box::new(f)))
}

/// `$value`, as one of `willReturnOnConsecutiveCalls()`'s values.
#[expect(
    clippy::unnecessary_wraps,
    reason = "an Answer, like thrown(), so both fit in one consecutive list"
)]
pub fn value<T: Clone + Send + 'static>(value: T) -> Answer {
    Ok(Box::new(value))
}

/// `$this->throwException($e)`, as one of `willReturnOnConsecutiveCalls()`'s values.
pub fn thrown(e: PheanstalkError) -> Answer {
    Err(e)
}

impl ClientExpect {
    #[expect(
        dead_code,
        reason = "the mock API mirrors PHPUnit; not every test uses every part"
    )]
    pub const fn any() -> Self {
        Self::times(Times::Any)
    }

    pub const fn once() -> Self {
        Self::times(Times::Once)
    }

    pub const fn never() -> Self {
        Self::times(Times::Never)
    }

    pub const fn exactly(n: usize) -> Self {
        Self::times(Times::Exactly(n))
    }

    const fn times(times: Times) -> Self {
        Self {
            times,
            with: None,
            will: ClientWill::Default,
        }
    }

    /// `->with(...$args)`: the first arguments, compared with `==` (a
    /// `JobId` by its id, a `TubeName` by its name).
    #[must_use]
    pub fn with(mut self, args: Vec<Value>) -> Self {
        self.with = Some(args);
        self
    }

    /// `->willReturn($value)`.
    #[must_use]
    pub fn returns<T: Clone + Send + 'static>(mut self, value: T) -> Self {
        self.will = ClientWill::Always(callback(move |_| Ok(Box::new(value.clone()))));
        self
    }

    /// `->willThrowException($e)`.
    #[must_use]
    pub fn throws(mut self, e: PheanstalkError) -> Self {
        self.will = ClientWill::Always(callback(move |_| Err(e.clone())));
        self
    }

    /// `->willReturnOnConsecutiveCalls(...$values)`.
    #[must_use]
    pub fn consecutive(mut self, answers: Vec<Answer>) -> Self {
        self.will = ClientWill::Consecutive(
            answers
                .into_iter()
                .map(|answer| {
                    let mut answer = Some(answer);
                    callback(move |_| answer.take().unwrap_or_else(|| Ok(Box::new(()))))
                })
                .collect(),
        );
        self
    }

    /// `->willReturnCallback($callback)`.
    #[must_use]
    pub fn callback(mut self, f: impl FnMut(&[Value]) -> Answer + Send + 'static) -> Self {
        self.will = ClientWill::Always(callback(f));
        self
    }
}

/// `$this->createMock(PheanstalkInterface::class)`: Pheanstalk's
/// subscriber, publisher and manager interfaces and `disconnect()`.
pub struct MockClient {
    methods: Mutex<HashMap<String, (ClientExpect, usize)>>,
}

impl fmt::Debug for MockClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockClient").finish_non_exhaustive()
    }
}

/// A job id as the mock compares it.
pub fn id_arg(job: &dyn JobIdInterface) -> Value {
    Value::from(job.get_id())
}

/// A tube name as the mock compares it.
pub fn tube_arg(tube: &TubeName) -> Value {
    Value::from(tube.value())
}

impl MockClient {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            methods: Mutex::new(HashMap::new()),
        })
    }

    /// Configures `method` (case-insensitive, as PHP method names).
    pub fn on(self: &Arc<Self>, method: &str, expect: ClientExpect) -> Arc<Self> {
        lock(&self.methods).insert(method.to_ascii_lowercase(), (expect, 0));
        Arc::clone(self)
    }

    /// A call of `method` with `args`; `default` is PHPUnit's value for
    /// the return type.
    fn call<T: 'static>(
        &self,
        method: &str,
        args: &[Value],
        default: impl FnOnce() -> T,
    ) -> pheanstalk::Result<T> {
        let name = method.to_ascii_lowercase();
        let callback = {
            let mut methods = lock(&self.methods);
            let Some((expect, count)) = methods.get_mut(&name) else {
                return Ok(default());
            };
            *count += 1;
            if matches!(expect.times, Times::Never) {
                drop(methods);
                panic!("PheanstalkInterface::{method}() was not expected to be called.");
            }
            if let Some(with) = &expect.with {
                for (i, expected) in with.iter().enumerate() {
                    let actual = args.get(i).cloned().unwrap_or(Value::Null);
                    assert!(
                        loose_equals(expected, &actual),
                        "Parameter {i} for invocation PheanstalkInterface::{method}() does not match: expected {expected:?}, got {actual:?}"
                    );
                }
            }
            match &mut expect.will {
                ClientWill::Default => return Ok(default()),
                ClientWill::Always(callback) => Arc::clone(callback),
                ClientWill::Consecutive(callbacks) => match callbacks.pop_front() {
                    Some(callback) => callback,
                    None => return Ok(default()),
                },
            }
        };
        let answer = {
            let mut callback = lock(&callback);
            callback(args)?
        };
        match answer.downcast::<T>() {
            Ok(value) => Ok(*value),
            // `willReturnCallback()` of a `void` method
            Err(_) => Ok(default()),
        }
    }

    fn verify(&self) {
        for (method, (expect, count)) in lock(&self.methods).iter() {
            let ok = match expect.times {
                Times::Any => true,
                Times::Never => *count == 0,
                Times::Once => *count == 1,
                Times::Exactly(n) => *count == n,
            };
            assert!(
                ok,
                "Expectation failed for method name is \"{method}\" of PheanstalkInterface when invoked {:?}; it was invoked {count} time(s).",
                expect.times
            );
        }
    }
}

impl Drop for MockClient {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.verify();
        }
    }
}

fn not_mocked<T>(method: &str) -> pheanstalk::Result<T> {
    panic!("PheanstalkInterface::{method}() is not used by the transport.")
}

impl PheanstalkClientInterface for MockClient {
    fn disconnect(&self) {
        let _ = self.call("disconnect", &[], || ());
    }
}

impl PheanstalkManagerInterface for MockClient {
    fn kick(&self, _max: i64) -> pheanstalk::Result<i64> {
        not_mocked("kick")
    }

    fn kick_job(&self, _job: &dyn JobIdInterface) -> pheanstalk::Result<()> {
        not_mocked("kickJob")
    }

    fn list_tubes(&self) -> pheanstalk::Result<TubeList> {
        not_mocked("listTubes")
    }

    fn pause_tube(&self, _tube: &TubeName, _delay: i64) -> pheanstalk::Result<()> {
        not_mocked("pauseTube")
    }

    fn resume_tube(&self, _tube: &TubeName) -> pheanstalk::Result<()> {
        not_mocked("resumeTube")
    }

    fn peek(&self, _job: &dyn JobIdInterface) -> pheanstalk::Result<Job> {
        not_mocked("peek")
    }

    fn peek_ready(&self) -> pheanstalk::Result<Option<Job>> {
        not_mocked("peekReady")
    }

    fn peek_delayed(&self) -> pheanstalk::Result<Option<Job>> {
        not_mocked("peekDelayed")
    }

    fn peek_buried(&self) -> pheanstalk::Result<Option<Job>> {
        not_mocked("peekBuried")
    }

    fn stats_job(&self, job: &dyn JobIdInterface) -> pheanstalk::Result<JobStats> {
        self.call("statsJob", &[id_arg(job)], || {
            panic!("statsJob() has no default value")
        })
    }

    fn stats_tube(&self, tube: &TubeName) -> pheanstalk::Result<TubeStats> {
        self.call("statsTube", &[tube_arg(tube)], || {
            panic!("statsTube() has no default value")
        })
    }

    fn stats(&self) -> pheanstalk::Result<ServerStats> {
        not_mocked("stats")
    }
}

impl PheanstalkPublisherInterface for MockClient {
    fn list_tube_used(&self) -> pheanstalk::Result<TubeName> {
        not_mocked("listTubeUsed")
    }

    fn put(
        &self,
        data: &[u8],
        priority: i64,
        delay: i64,
        time_to_release: i64,
    ) -> pheanstalk::Result<JobId> {
        // PHPUnit's double of the returned `JobIdInterface` gives "" as its id
        self.call(
            "put",
            &[
                Value::String(PhpString::from(data)),
                Value::Int(priority),
                Value::Int(delay),
                Value::Int(time_to_release),
            ],
            || JobId::new(0).unwrap(),
        )
        .map(|job: JobId| job)
    }

    fn use_tube(&self, tube: &TubeName) -> pheanstalk::Result<()> {
        self.call("useTube", &[tube_arg(tube)], || ())
    }
}

impl PheanstalkSubscriberInterface for MockClient {
    fn delete(&self, job: &dyn JobIdInterface) -> pheanstalk::Result<()> {
        self.call("delete", &[id_arg(job)], || ())
    }

    fn ignore(&self, tube: &TubeName) -> pheanstalk::Result<i64> {
        self.call("ignore", &[tube_arg(tube)], || 0)
    }

    fn list_tubes_watched(&self) -> pheanstalk::Result<TubeList> {
        self.call("listTubesWatched", &[], TubeList::default)
    }

    fn release(
        &self,
        _job: &dyn JobIdInterface,
        _priority: i64,
        _delay: i64,
    ) -> pheanstalk::Result<()> {
        not_mocked("release")
    }

    fn reserve(&self) -> pheanstalk::Result<Job> {
        not_mocked("reserve")
    }

    fn bury(&self, job: &dyn JobIdInterface, priority: i64) -> pheanstalk::Result<()> {
        self.call("bury", &[id_arg(job), Value::Int(priority)], || ())
    }

    fn reserve_job(&self, job: &dyn JobIdInterface) -> pheanstalk::Result<Job> {
        self.call("reserveJob", &[id_arg(job)], || {
            Job::new(&JobId::new(0).unwrap(), "")
        })
    }

    fn reserve_with_timeout(&self, timeout: i64) -> pheanstalk::Result<Option<Job>> {
        self.call("reserveWithTimeout", &[Value::Int(timeout)], || None)
    }

    fn touch(&self, job: &dyn JobIdInterface) -> pheanstalk::Result<()> {
        self.call("touch", &[id_arg(job)], || ())
    }

    fn watch(&self, tube: &TubeName) -> pheanstalk::Result<i64> {
        self.call("watch", &[tube_arg(tube)], || 0)
    }
}

/// A mock of the transport's `Connection`.
pub struct MockConnection {
    pub mock: Mock,
    pub envelope: Mutex<Option<BeanstalkdEnvelope>>,
}

impl MockConnection {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("Connection", |method| match method {
                "getmessagecount" | "getmessagepriority" => Value::Int(0),
                "gettube" | "send" => Value::from(""),
                _ => Value::Null,
            }),
            envelope: Mutex::new(None),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// `->method('get')->willReturn($envelope)`.
    pub fn with_envelope(self: &Arc<Self>, envelope: BeanstalkdEnvelope) -> Arc<Self> {
        *lock(&self.envelope) = Some(envelope);
        Arc::clone(self)
    }

    /// The connection as the transport takes it.
    pub fn connection(self: &Arc<Self>) -> Arc<dyn ConnectionInterface> {
        Arc::clone(self) as Arc<dyn ConnectionInterface>
    }
}

fn string_of(value: &Value) -> String {
    match value {
        Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        Value::Int(i) => i.to_string(),
        _ => String::new(),
    }
}

impl ConnectionInterface for MockConnection {
    fn get_tube(&self) -> String {
        string_of(&self.mock.call("getTube", &[]).unwrap())
    }

    fn send(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay: i64,
        priority: Option<i64>,
        tube: Option<&str>,
        keep_headers: bool,
    ) -> Result<String> {
        self.mock
            .call(
                "send",
                &[
                    Value::String(body.clone()),
                    Value::Array(headers.clone()),
                    Value::Int(delay),
                    priority.map_or(Value::Null, Value::Int),
                    tube.map_or(Value::Null, Value::from),
                    Value::Bool(keep_headers),
                ],
            )
            .map(|value| string_of(&value))
    }

    fn get(&self) -> Result<Option<BeanstalkdEnvelope>> {
        self.mock.call("get", &[])?;
        Ok(lock(&self.envelope).clone())
    }

    fn ack(&self, id: &str) -> Result<()> {
        self.mock.call("ack", &[Value::from(id)]).map(|_| ())
    }

    fn reject(&self, id: &str, priority: Option<i64>, force_delete: bool) -> Result<()> {
        self.mock
            .call(
                "reject",
                &[
                    Value::from(id),
                    priority.map_or(Value::Null, Value::Int),
                    Value::Bool(force_delete),
                ],
            )
            .map(|_| ())
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.mock
            .call(
                "keepalive",
                &[Value::from(id), seconds.map_or(Value::Null, Value::Int)],
            )
            .map(|_| ())
    }

    fn get_message_count(&self) -> Result<i64> {
        self.mock
            .call("getMessageCount", &[])
            .map(|value| php2rs_compatibility_tools::value::ops::to_int(&value))
    }

    fn close(&self) {
        let _ = self.mock.call("close", &[]);
    }

    fn get_message_priority(&self, id: &str) -> Result<i64> {
        self.mock
            .call("getMessagePriority", &[Value::from(id)])
            .map(|value| php2rs_compatibility_tools::value::ops::to_int(&value))
    }
}

/// `DummyMessage`: `private string $message` and `getMessage()`.
pub static DUMMY: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    let dummy = ClassModel::new(DUMMY_MESSAGE)
        .promoted(
            php2rs_compatibility_tools::value::reflection::Visibility::Private,
            "string",
            "message",
        )
        .getter("getMessage", "string", "message")
        .declare();
    // `unserialize()` (the `PhpSerializer`) rebuilds it from its private property
    let model = Arc::clone(&dummy);
    classes::register_class(DUMMY_MESSAGE, move |properties| {
        let object = ModelObject::new(Arc::clone(&model));
        for (name, value) in properties.iter() {
            if let Key::Str(name) = name
                && name.as_bytes().ends_with(b"\0message")
            {
                object.set("message", value.clone());
            }
        }
        Ok(Arc::new(object) as Object)
    });
    dummy
});

/// `new DummyMessage($message)`.
pub fn dummy(message: &str) -> Object {
    LazyLock::force(&DUMMY);
    let object = ModelObject::new(Arc::clone(&DUMMY));
    object.set("message", Value::from(message));
    Arc::new(object)
}

/// `assertEquals($expected, $actual)` on two objects.
pub fn assert_object_equals(expected: &Object, actual: &Object) {
    assert_eq!(expected.class(), actual.class());
    assert_eq!(expected.properties(), actual.properties());
}

/// `new Serializer(new SerializerComponent\Serializer([new DateTimeNormalizer(),
/// new ArrayDenormalizer(), new ObjectNormalizer()], ['json' => new JsonEncoder()]))`.
pub fn create_serializer() -> Arc<dyn SerializerInterface> {
    LazyLock::force(&DUMMY);
    let symfony = symfony_serializer::Serializer::new(
        vec![
            Arc::new(DateTimeNormalizer::default()),
            Arc::new(ArrayDenormalizer::new()),
            Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
        ],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap();
    Arc::new(Serializer::new(Some(symfony), "json", PhpArray::new(), Vec::new()).unwrap())
}

/// A class without properties: `\stdClass`.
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

/// `decode()` of a [`MockSerializer`].
pub type DecodeFn = dyn Fn(&PhpArray) -> Result<Envelope> + Send + Sync;
/// `encode()` of a [`MockSerializer`].
pub type EncodeFn = dyn Fn(&Envelope) -> Result<PhpArray> + Send + Sync;

/// A mock of `SerializerInterface`.
pub struct MockSerializer {
    pub mock: Mock,
    pub decode: Box<DecodeFn>,
    pub encode: Box<EncodeFn>,
}

impl MockSerializer {
    /// `$this->createStub(SerializerInterface::class)`.
    pub fn new() -> Self {
        Self {
            mock: Mock::new("SerializerInterface", |_| Value::Null),
            decode: Box::new(|_| Ok(Envelope::new(std_class(), Vec::new()))),
            encode: Box::new(|_| Ok(PhpArray::new())),
        }
    }
}

impl SerializerInterface for MockSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        self.mock
            .call("decode", &[Value::Array(encoded_envelope.clone())])?;
        (self.decode)(encoded_envelope)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        self.mock.call("encode", &[])?;
        (self.encode)(envelope)
    }
}
