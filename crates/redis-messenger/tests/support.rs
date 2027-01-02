//! The test doubles of upstream's tests: PHPUnit mocks of `\Redis`,
//! `\RedisCluster`, `Connection` and `SerializerInterface`, and the
//! fixture classes.
//!
//! A mock records each method's expectation (`expects()`, `with()`,
//! `willReturn()`...) and checks the call count when it is dropped, as
//! PHPUnit does at the end of a test. A method without a configured
//! return value returns what PHPUnit generates from the declared return
//! type of ext-redis' stubs: `null` for `mixed`, `false` for a type with
//! `bool` or `false`.
//!
//! Upstream: none

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_redis_messenger::transport::{
    AddCommand, AddedBatch, ConnectArgs, ConnectionInterface, Message, NewMessage, RedisClient,
    RedisResult,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable, WrappedList};
use symfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use symfony_messenger::transport::serialization::{Serializer, SerializerInterface};
use symfony_serializer::Component;
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::normalizer::{ObjectNormalizer, ObjectNormalizerArgs};

pub const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Redis\\Tests\\Fixtures\\DummyMessage";
pub const EXTERNAL_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Redis\\Tests\\Fixtures\\ExternalMessage";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many times a method must be called.
#[derive(Debug, Clone, Copy)]
pub enum Times {
    Any,
    Never,
    Once,
    Exactly(usize),
    AtLeastOnce,
}

type Callback = Arc<Mutex<Box<dyn FnMut(&[Value]) -> RedisResult<Value> + Send>>>;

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

    /// `$this->atLeastOnce()`.
    pub const fn at_least_once() -> Self {
        Self::times(Times::AtLeastOnce)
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

    /// `->willReturn(...$values)` / `->willReturnOnConsecutiveCalls(...)`.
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
        callback: impl FnMut(&[Value]) -> RedisResult<Value> + Send + 'static,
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
    pub fn call(&self, method: &str, args: &[Value]) -> RedisResult<Value> {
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
                Times::AtLeastOnce => *count >= 1,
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

/// `(string) $value`.
pub fn string_of(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

/// `new \RedisException($message)`.
pub fn redis_exception(message: &str) -> Throwable {
    Arc::new(Thrown::new("RedisException", message, 0))
}

/// `new \RedisClusterException($message)`.
pub fn redis_cluster_exception(message: &str) -> Throwable {
    Arc::new(Thrown::new("RedisClusterException", message, 0))
}

/// A list of strings as a PHP list.
pub fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// `[$k1 => $v1, ...]`.
pub fn map(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(Key::from(k), v);
    }
    Value::Array(array)
}

/// `json_encode($value)`.
pub fn json_encode(value: &Value) -> String {
    php2rs_compatibility_tools::value::json::encode(value, 0, 512)
        .ok()
        .and_then(|e| e.json)
        .unwrap_or_default()
}

/// `json_encode(['body' => $body, 'headers' => $headers])`.
pub fn envelope_json(body: &str, headers: Value) -> String {
    json_encode(&map(vec![
        ("body", Value::from(body)),
        ("headers", headers),
    ]))
}

/// `['message' => $message]`.
pub fn message_data(message: &str) -> Value {
    map(vec![("message", Value::from(message))])
}

/// `['type' => DummyMessage::class]`.
pub fn dummy_headers() -> Value {
    map(vec![("type", Value::from(DUMMY_MESSAGE))])
}

/// The return value PHPUnit generates for a method of `\Redis`.
fn redis_default(method: &str) -> Value {
    match method {
        "xgroup" | "xinfo" | "rawcommand" | "getlasterror" => Value::Null,
        _ => Value::Bool(false),
    }
}

/// A mock of `\Redis` or `\RedisCluster`.
pub struct MockRedis {
    pub mock: Mock,
    cluster: bool,
    /// The index of a result of `exec()` that is an exception object.
    pub exec_exception: Mutex<Option<(usize, Throwable)>>,
}

impl MockRedis {
    /// `$this->createMock(\Redis::class)`.
    pub fn redis() -> Self {
        Self {
            mock: Mock::new("Redis", redis_default),
            cluster: false,
            exec_exception: Mutex::new(None),
        }
    }

    /// `$this->createMock(\RedisCluster::class)`.
    pub fn cluster() -> Self {
        Self {
            mock: Mock::new("RedisCluster", redis_default),
            cluster: true,
            exec_exception: Mutex::new(None),
        }
    }

    pub fn on(&self, method: &str, expect: Expect) -> &Self {
        self.mock.on(method, expect);
        self
    }

    fn call(&self, method: &str, args: &[Value]) -> RedisResult<Value> {
        self.mock.call(method, args)
    }
}

fn strings(values: &[String]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|v| Value::from(v.as_str())),
    ))
}

impl RedisClient for MockRedis {
    fn is_cluster(&self) -> bool {
        self.cluster
    }

    fn is_connected(&self) -> bool {
        self.call("isConnected", &[]).is_ok_and(|v| v.is_truthy())
    }

    fn connect(&self, persistent: bool, args: &ConnectArgs) -> RedisResult<bool> {
        let persistent_id = args
            .persistent_id
            .as_deref()
            .map_or(Value::Null, Value::from);
        let args = vec![
            Value::from(args.host.as_str()),
            Value::Int(args.port),
            Value::Float(args.timeout),
            persistent_id,
            Value::Int(args.retry_interval),
            Value::Float(args.read_timeout),
            Value::Array(args.context.clone()),
        ];
        let method = if persistent { "pconnect" } else { "connect" };
        Ok(self.call(method, &args)?.is_truthy())
    }

    fn set_option(&self, option: i64, value: &Value) -> RedisResult<bool> {
        Ok(self
            .call("setOption", &[Value::Int(option), value.clone()])?
            .is_truthy())
    }

    fn auth(&self, credentials: &Value) -> RedisResult<bool> {
        Ok(self
            .call("auth", std::slice::from_ref(credentials))?
            .is_truthy())
    }

    fn select(&self, db: i64) -> RedisResult<bool> {
        Ok(self.call("select", &[Value::Int(db)])?.is_truthy())
    }

    fn get_last_error(&self) -> Option<String> {
        match self.call("getLastError", &[]) {
            Ok(Value::Null) | Err(_) => None,
            Ok(v) => Some(string_of(&v)),
        }
    }

    fn clear_last_error(&self) {
        let _ = self.call("clearLastError", &[]);
    }

    fn xadd(
        &self,
        key: &str,
        id: &str,
        values: &PhpArray,
        max_len: Option<(i64, bool)>,
    ) -> RedisResult<Value> {
        let mut args = vec![
            Value::from(key),
            Value::from(id),
            Value::Array(values.clone()),
        ];
        if let Some((max_len, approx)) = max_len {
            args.push(Value::Int(max_len));
            args.push(Value::Bool(approx));
        }
        self.call("xadd", &args)
    }

    fn xreadgroup(
        &self,
        group: &str,
        consumer: &str,
        streams: &PhpArray,
        count: i64,
        block: i64,
    ) -> RedisResult<Value> {
        self.call(
            "xreadgroup",
            &[
                Value::from(group),
                Value::from(consumer),
                Value::Array(streams.clone()),
                Value::Int(count),
                Value::Int(block),
            ],
        )
    }

    fn xpending(
        &self,
        key: &str,
        group: &str,
        start: &str,
        end: &str,
        count: i64,
    ) -> RedisResult<Value> {
        self.call(
            "xpending",
            &[
                Value::from(key),
                Value::from(group),
                Value::from(start),
                Value::from(end),
                Value::Int(count),
            ],
        )
    }

    fn xclaim(
        &self,
        key: &str,
        group: &str,
        consumer: &str,
        min_idle: i64,
        ids: &[String],
        options: &[&str],
    ) -> RedisResult<Value> {
        self.call(
            "xclaim",
            &[
                Value::from(key),
                Value::from(group),
                Value::from(consumer),
                Value::Int(min_idle),
                strings(ids),
                list(options),
            ],
        )
    }

    fn xack(&self, key: &str, group: &str, ids: &[String]) -> RedisResult<Value> {
        self.call(
            "xack",
            &[Value::from(key), Value::from(group), strings(ids)],
        )
    }

    fn xdel(&self, key: &str, ids: &[String]) -> RedisResult<Value> {
        self.call("xdel", &[Value::from(key), strings(ids)])
    }

    fn xgroup(
        &self,
        operation: &str,
        key: &str,
        group: &str,
        id: &Value,
        mkstream: bool,
    ) -> RedisResult<Value> {
        self.call(
            "xgroup",
            &[
                Value::from(operation),
                Value::from(key),
                Value::from(group),
                id.clone(),
                Value::Bool(mkstream),
            ],
        )
    }

    fn xinfo(&self, operation: &str, key: &str) -> RedisResult<Value> {
        self.call("xinfo", &[Value::from(operation), Value::from(key)])
    }

    fn xrange(&self, key: &str, start: &str, end: &str, count: Option<i64>) -> RedisResult<Value> {
        let mut args = vec![Value::from(key), Value::from(start), Value::from(end)];
        if let Some(count) = count {
            args.push(Value::Int(count));
        }
        self.call("xRange", &args)
    }

    fn xrevrange(&self, key: &str, end: &str, start: &str, count: i64) -> RedisResult<Value> {
        self.call(
            "xRevRange",
            &[
                Value::from(key),
                Value::from(end),
                Value::from(start),
                Value::Int(count),
            ],
        )
    }

    /// `pipeline()`, the commands and `exec()`, as calls of the mock.
    fn pipeline(&self, commands: &[AddCommand]) -> RedisResult<Option<Vec<RedisResult<Value>>>> {
        self.call("pipeline", &[])?;
        for command in commands {
            command.send(self)?;
        }
        let Value::Array(results) = self.call("exec", &[])? else {
            return Ok(None);
        };
        let mut results: Vec<_> = results.values().cloned().map(Ok).collect();
        let exception = lock(&self.exec_exception).take();
        if let Some((index, exception)) = exception {
            results[index] = Err(exception);
        }
        Ok(Some(results))
    }

    fn raw_command(&self, key: &str, command: &str, args: &[Value]) -> RedisResult<Value> {
        let mut all = Vec::new();
        if self.cluster {
            all.push(Value::from(key));
        }
        all.push(Value::from(command));
        all.extend(args.iter().cloned());
        self.call("rawCommand", &all)
    }

    fn eval(&self, script: &str, args: &[Value], num_keys: usize) -> RedisResult<Value> {
        self.call(
            "eval",
            &[
                Value::from(script),
                Value::Array(PhpArray::list(args.iter().cloned())),
                Value::Int(i64::try_from(num_keys).unwrap()),
            ],
        )
    }

    fn unlink(&self, keys: &[&str]) -> RedisResult<Value> {
        self.call(
            "unlink",
            &keys.iter().map(|k| Value::from(*k)).collect::<Vec<_>>(),
        )
    }

    fn del(&self, keys: &[&str]) -> RedisResult<Value> {
        self.call(
            "del",
            &keys.iter().map(|k| Value::from(*k)).collect::<Vec<_>>(),
        )
    }
}

/// `createRedisMock()`: `connect()` at least once, returning `true`, and
/// `isConnected()` returning `false`, `true`, `true`.
pub fn create_redis_mock() -> MockRedis {
    let redis = MockRedis::redis();
    redis.on("connect", Expect::at_least_once().returns(true));
    redis.on(
        "isConnected",
        Expect::any().consecutive(vec![
            Value::Bool(false),
            Value::Bool(true),
            Value::Bool(true),
        ]),
    );
    redis
}

/// The return value PHPUnit generates for a method of `Connection`.
fn connection_default(method: &str) -> Value {
    match method {
        "add" => Value::from(""),
        "addbatch" | "findall" | "findallinbatches" => Value::Array(PhpArray::new()),
        "getmessagecount" => Value::Int(0),
        _ => Value::Null,
    }
}

/// A mock of `Connection`.
pub struct MockConnection {
    pub mock: Mock,
    /// The exceptions that `addBatch()` returns with the ids.
    pub batch_exceptions: Mutex<WrappedList>,
}

impl MockConnection {
    pub fn new() -> Self {
        Self {
            mock: Mock::new("Connection", connection_default),
            batch_exceptions: Mutex::new(Vec::new()),
        }
    }

    pub fn on(&self, method: &str, expect: Expect) -> &Self {
        self.mock.on(method, expect);
        self
    }
}

/// `['id' => $id, 'data' => $data]` as a [`Message`].
fn message_of(value: &Value) -> Message {
    let Value::Array(entry) = value else {
        return Message {
            id: Value::Null,
            data: Value::Null,
        };
    };
    Message {
        id: entry.get(&Key::from("id")).cloned().unwrap_or(Value::Null),
        data: entry
            .get(&Key::from("data"))
            .cloned()
            .unwrap_or(Value::Null),
    }
}

/// `['id' => $id, 'data' => $data]`.
pub fn entry(id: impl Into<Value>, data: Value) -> Value {
    map(vec![("id", id.into()), ("data", data)])
}

fn messages_of(value: &Value) -> Vec<Message> {
    match value {
        Value::Array(list) => list.values().map(message_of).collect(),
        _ => Vec::new(),
    }
}

impl ConnectionInterface for MockConnection {
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<Message>>> {
        Ok(match self.mock.call("get", &[Value::Int(fetch_size)])? {
            Value::Null => None,
            other => Some(messages_of(&other)),
        })
    }

    fn ack(&self, id: &str) -> Result<()> {
        self.mock.call("ack", &[Value::from(id)]).map(drop)
    }

    fn reject(&self, id: &str) -> Result<()> {
        self.mock.call("reject", &[Value::from(id)]).map(drop)
    }

    fn add(&self, body: &Value, headers: &Value, delay_in_ms: i64) -> Result<String> {
        self.mock
            .call(
                "add",
                &[body.clone(), headers.clone(), Value::Int(delay_in_ms)],
            )
            .map(|v| string_of(&v))
    }

    fn add_batch(&self, messages: &[(Key, NewMessage)]) -> Result<AddedBatch> {
        let mut arguments = PhpArray::new();
        for (key, message) in messages {
            arguments.insert(
                key.clone(),
                list_of(vec![
                    message.body.clone(),
                    message.headers.clone(),
                    Value::Int(message.delay_in_ms),
                ]),
            );
        }
        let ids = match self.mock.call("addBatch", &[Value::Array(arguments)])? {
            Value::Array(ids) => ids
                .iter()
                .map(|(key, id)| (key.clone(), string_of(id)))
                .collect(),
            _ => Vec::new(),
        };
        Ok(AddedBatch {
            ids,
            exceptions: std::mem::take(&mut *lock(&self.batch_exceptions)),
        })
    }

    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<Message>> + '_> {
        match self.mock.call("findAllInBatches", &[]) {
            Ok(messages) => Box::new(messages_of(&messages).into_iter().map(Ok)),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }

    fn setup(&self) -> Result<()> {
        self.mock.call("setup", &[]).map(drop)
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.mock
            .call(
                "keepalive",
                &[Value::from(id), seconds.map_or(Value::Null, Value::Int)],
            )
            .map(drop)
    }

    fn get_message_count(&self) -> Result<i64> {
        self.mock
            .call("getMessageCount", &[])
            .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn find_all(&self, limit: Option<i64>) -> Result<Vec<Message>> {
        self.mock
            .call("findAll", &[limit.map_or(Value::Null, Value::Int)])
            .map(|v| messages_of(&v))
    }

    fn find(&self, id: &Value) -> Result<Option<Message>> {
        Ok(match self.mock.call("find", std::slice::from_ref(id))? {
            Value::Null => None,
            other => Some(message_of(&other)),
        })
    }

    fn close(&self) {
        let _ = self.mock.call("close", &[]);
    }
}

/// `DummyMessage`: `private string $message` and `getMessage()`.
pub static DUMMY: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    ClassModel::new(DUMMY_MESSAGE)
        .promoted(
            php2rs_compatibility_tools::value::reflection::Visibility::Private,
            "string",
            "message",
        )
        .getter("getMessage", "string", "message")
        .declare()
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

/// `new Serializer(new SerializerComponent\Serializer([new
/// ObjectNormalizer()], ['json' => new JsonEncoder()]))`.
pub fn object_serializer() -> Arc<dyn SerializerInterface> {
    LazyLock::force(&DUMMY);
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    let encoders: Vec<Component> = vec![Arc::new(JsonEncoder::default())];
    let symfony =
        symfony_serializer::Serializer::new(vec![Arc::new(normalizer)], encoders, PhpArray::new())
            .unwrap();
    Arc::new(Serializer::new(Some(symfony), "json", PhpArray::new(), Vec::new()).unwrap())
}

/// `new Serializer()`.
pub fn default_serializer() -> Arc<dyn SerializerInterface> {
    LazyLock::force(&DUMMY);
    Arc::new(Serializer::create().unwrap())
}

/// `ExternalMessage`: `private string $foo`, `private array $bar = []`,
/// `getFoo()`, `setBar()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalMessage {
    pub foo: String,
    pub bar: PhpArray,
}

impl PhpObject for ExternalMessage {
    fn class(&self) -> &str {
        EXTERNAL_MESSAGE
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{EXTERNAL_MESSAGE}\0bar"),
            Value::Array(self.bar.clone()),
        );
        properties.insert(
            format!("\0{EXTERNAL_MESSAGE}\0foo"),
            Value::from(self.foo.as_str()),
        );
        properties
    }
}

/// `ExternalMessageSerializer`.
pub struct ExternalMessageSerializer;

impl SerializerInterface for ExternalMessageSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        let foo_value = encoded_envelope
            .get(&Key::from("foo"))
            .map_or_else(String::new, string_of);
        let bar = match encoded_envelope.get(&Key::from("bar")) {
            Some(Value::Array(bar)) => bar.clone(),
            _ => PhpArray::new(),
        };
        Ok(Envelope::new(
            Arc::new(ExternalMessage {
                foo: foo_value,
                bar,
            }),
            Vec::new(),
        ))
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut encoded = PhpArray::new();
        encoded.insert("body", Value::Object(Arc::clone(envelope.get_message())));
        encoded.insert("headers", Value::Array(PhpArray::new()));
        Ok(encoded)
    }
}

/// A mock of `SerializerInterface` (or a stub of `PhpSerializer`).
pub struct MockSerializer {
    pub decode: Box<DecodeFn>,
    pub encode: Box<EncodeFn>,
}

/// `decode()` of a [`MockSerializer`].
pub type DecodeFn = dyn Fn(&PhpArray) -> Result<Envelope> + Send + Sync;
/// `encode()` of a [`MockSerializer`].
pub type EncodeFn = dyn Fn(&Envelope) -> Result<PhpArray> + Send + Sync;

impl SerializerInterface for MockSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        (self.decode)(encoded_envelope)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        (self.encode)(envelope)
    }
}

/// A PHP list of `values`.
pub fn list_of(values: Vec<Value>) -> Value {
    let mut list = PhpArray::new();
    for value in values {
        let _ = list.push(value);
    }
    Value::Array(list)
}

/// Runs the tests that use the Redis server one at a time (PHPUnit runs
/// a test class's methods one after the other).
pub fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    lock(&SERIAL)
}
