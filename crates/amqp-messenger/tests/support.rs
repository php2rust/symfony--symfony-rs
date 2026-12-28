//! The test doubles of upstream's tests: PHPUnit mocks of ext-amqp's
//! `\AMQPConnection`, `\AMQPChannel`, `\AMQPQueue` and `\AMQPExchange`,
//! of `AmqpFactory`, of the transport's `Connection` and of
//! `SerializerInterface`, and the fixture message.
//!
//! A mock records each method's expectation (`expects()`, `with()`,
//! `willReturn()`...) and checks the call count when it is dropped, as
//! PHPUnit does at the end of a test. A method without a configured
//! return value returns what PHPUnit generates from its declared return
//! type.
//!
//! Upstream: none

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::{
    AckCallback, AmqpChannel, AmqpConnection, AmqpEnvelope, AmqpException, AmqpExceptionClass,
    AmqpExchange, AmqpQueue, ConsumeCallback, NackCallback,
};
use php2rs_rustfony_amqp_messenger::transport::{
    AmqpFactory, AmqpStamp, BatchMessage, ConnectionInterface,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable};
use symfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use symfony_messenger::transport::serialization::{Serializer, SerializerInterface, classes};
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, DateTimeNormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};

pub const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Tests\\Fixtures\\DummyMessage";

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One test at a time on the broker: the tests share its queues.
pub fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    lock(&SERIAL)
}

/// How many times a method must be called.
#[derive(Debug, Clone, Copy)]
pub enum Times {
    Any,
    Never,
    Once,
    Exactly(usize),
}

type Callback = Arc<Mutex<Box<dyn FnMut(&[Value]) -> Result<Value> + Send>>>;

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

/// A PHP list of `values`.
pub fn list_of(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// `[]`.
pub fn empty() -> Value {
    Value::Array(PhpArray::new())
}

/// `(float) $value`.
fn float(value: &Value) -> f64 {
    php2rs_compatibility_tools::value::ops::to_float(value)
}

/// `new $class($message)` of ext-amqp.
pub fn amqp_exception(class: AmqpExceptionClass, message: &str) -> Throwable {
    AmqpException::new(class, message).into_throwable()
}

/// `$value` or `null`.
pub fn opt(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

fn void(_: &str) -> Value {
    Value::Null
}

/// A mock of `\AMQPConnection` (`isConnected()` is `false` unless
/// configured).
pub struct MockConnection {
    pub mock: Mock,
}

impl MockConnection {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("AMQPConnection", |method| match method {
                "isconnected" => Value::Bool(false),
                _ => Value::Null,
            }),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }
}

impl AmqpConnection for MockConnection {
    fn connect(&self) -> Result<()> {
        self.mock.call("connect", &[]).map(|_| ())
    }

    fn pconnect(&self) -> Result<()> {
        self.mock.call("pconnect", &[]).map(|_| ())
    }

    fn disconnect(&self) -> Result<()> {
        self.mock.call("disconnect", &[]).map(|_| ())
    }

    fn pdisconnect(&self) -> Result<()> {
        self.mock.call("pdisconnect", &[]).map(|_| ())
    }

    fn reconnect(&self) -> Result<()> {
        self.mock.call("reconnect", &[]).map(|_| ())
    }

    fn is_connected(&self) -> bool {
        self.mock
            .call("isConnected", &[])
            .is_ok_and(|v| v.is_truthy())
    }

    fn is_persistent(&self) -> bool {
        self.mock
            .call("isPersistent", &[])
            .is_ok_and(|v| v.is_truthy())
    }

    fn get_read_timeout(&self) -> f64 {
        self.mock
            .call("getReadTimeout", &[])
            .map_or(0.0, |v| float(&v))
    }

    fn set_read_timeout(&self, timeout: f64) -> Result<()> {
        self.mock
            .call("setReadTimeout", &[Value::Float(timeout)])
            .map(|_| ())
    }
}

/// A mock of `\AMQPChannel`. The confirm callbacks it is given are kept,
/// so that a `waitForConfirm()` callback can call them.
pub struct MockChannel {
    pub mock: Mock,
    connection: Mutex<Option<Arc<dyn AmqpConnection>>>,
    pub ack: Mutex<Option<AckCallback>>,
    pub nack: Mutex<Option<NackCallback>>,
}

impl MockChannel {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("AMQPChannel", |method| match method {
                "isconnected" => Value::Bool(false),
                _ => Value::Null,
            }),
            connection: Mutex::new(None),
            ack: Mutex::new(None),
            nack: Mutex::new(None),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// `->method('getConnection')->willReturn($connection)`.
    pub fn with_connection(self: &Arc<Self>, connection: Arc<dyn AmqpConnection>) -> Arc<Self> {
        *lock(&self.connection) = Some(connection);
        Arc::clone(self)
    }

    /// Calls the ack callback (`$callbacks['ack']($seqNo, $multiple)`).
    pub fn ack(&self, seq_no: i64, multiple: bool) -> Result<bool> {
        let callback = lock(&self.ack).take();
        let Some(mut callback) = callback else {
            return Ok(true);
        };
        let result = callback(seq_no, multiple);
        lock(&self.ack).get_or_insert(callback);
        result
    }

    /// Calls the nack callback (`$callbacks['nack']($seqNo, $multiple, false)`).
    pub fn nack(&self, seq_no: i64, multiple: bool) -> Result<bool> {
        let callback = lock(&self.nack).take();
        let Some(mut callback) = callback else {
            return Ok(true);
        };
        let result = callback(seq_no, multiple, false);
        lock(&self.nack).get_or_insert(callback);
        result
    }
}

impl AmqpChannel for MockChannel {
    fn is_connected(&self) -> bool {
        self.mock
            .call("isConnected", &[])
            .is_ok_and(|v| v.is_truthy())
    }

    fn get_connection(&self) -> Arc<dyn AmqpConnection> {
        let _ = self.mock.call("getConnection", &[]);
        lock(&self.connection)
            .clone()
            .unwrap_or_else(|| MockConnection::new() as Arc<dyn AmqpConnection>)
    }

    fn set_prefetch_count(&self, count: i64) -> Result<()> {
        self.mock
            .call("setPrefetchCount", &[Value::Int(count)])
            .map(|_| ())
    }

    fn qos(&self, size: i64, count: i64) -> Result<()> {
        self.mock
            .call("qos", &[Value::Int(size), Value::Int(count)])
            .map(|_| ())
    }

    fn confirm_select(&self) -> Result<()> {
        self.mock.call("confirmSelect", &[]).map(|_| ())
    }

    fn set_confirm_callback(
        &self,
        ack_callback: Option<AckCallback>,
        nack_callback: Option<NackCallback>,
    ) -> Result<()> {
        *lock(&self.ack) = ack_callback;
        *lock(&self.nack) = nack_callback;
        self.mock.call("setConfirmCallback", &[]).map(|_| ())
    }

    fn wait_for_confirm(&self, timeout: f64) -> Result<()> {
        self.mock
            .call("waitForConfirm", &[Value::Float(timeout)])
            .map(|_| ())
    }
}

/// A weak handle of a channel, for a callback that the channel holds.
pub fn weak(channel: &Arc<MockChannel>) -> Weak<MockChannel> {
    Arc::downgrade(channel)
}

/// A mock of `\AMQPQueue`.
pub struct MockQueue {
    pub mock: Mock,
    connection: Mutex<Option<Arc<dyn AmqpConnection>>>,
    envelopes: Mutex<VecDeque<Option<AmqpEnvelope>>>,
}

impl MockQueue {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("AMQPQueue", |method| match method {
                "declarequeue" | "purge" => Value::Int(0),
                _ => Value::Null,
            }),
            connection: Mutex::new(None),
            envelopes: Mutex::new(VecDeque::new()),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// The envelopes `get()` gives, one per call (`null` after them).
    pub fn with_envelopes(self: &Arc<Self>, envelopes: Vec<Option<AmqpEnvelope>>) -> Arc<Self> {
        *lock(&self.envelopes) = envelopes.into();
        Arc::clone(self)
    }
}

impl AmqpQueue for MockQueue {
    fn set_name(&self, name: &str) {
        let _ = self.mock.call("setName", &[Value::from(name)]);
    }

    fn get_name(&self) -> Option<String> {
        match self.mock.call("getName", &[]) {
            Ok(Value::Null) | Err(_) => None,
            Ok(v) => Some(
                php2rs_compatibility_tools::value::ops::to_string(&v)
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
        }
    }

    fn set_flags(&self, flags: Option<i64>) {
        let _ = self
            .mock
            .call("setFlags", &[flags.map_or(Value::Null, Value::Int)]);
    }

    fn set_arguments(&self, arguments: &PhpArray) -> Result<()> {
        self.mock
            .call("setArguments", &[Value::Array(arguments.clone())])
            .map(|_| ())
    }

    fn declare_queue(&self) -> Result<i64> {
        self.mock
            .call("declareQueue", &[])
            .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn bind(
        &self,
        exchange_name: &str,
        routing_key: Option<&str>,
        arguments: &PhpArray,
    ) -> Result<()> {
        self.mock
            .call(
                "bind",
                &[
                    Value::from(exchange_name),
                    opt(routing_key),
                    Value::Array(arguments.clone()),
                ],
            )
            .map(|_| ())
    }

    fn get(&self, flags: i64) -> Result<Option<AmqpEnvelope>> {
        self.mock.call("get", &[Value::Int(flags)])?;
        Ok(lock(&self.envelopes).pop_front().flatten())
    }

    /// Gives a callback the next of the queue's envelopes, once.
    fn consume(&self, callback: Option<ConsumeCallback<'_>>, flags: i64) -> Result<()> {
        self.mock.call("consume", &[Value::Int(flags)])?;
        if let Some(callback) = callback {
            let envelope = lock(&self.envelopes).pop_front().flatten();
            if let Some(envelope) = envelope {
                callback(envelope, self)?;
            }
        }
        Ok(())
    }

    fn ack(&self, delivery_tag: Option<i64>, flags: i64) -> Result<()> {
        self.mock
            .call(
                "ack",
                &[
                    delivery_tag.map_or(Value::Null, Value::Int),
                    Value::Int(flags),
                ],
            )
            .map(|_| ())
    }

    fn nack(&self, delivery_tag: Option<i64>, flags: i64) -> Result<()> {
        self.mock
            .call(
                "nack",
                &[
                    delivery_tag.map_or(Value::Null, Value::Int),
                    Value::Int(flags),
                ],
            )
            .map(|_| ())
    }

    fn purge(&self) -> Result<i64> {
        self.mock
            .call("purge", &[])
            .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn get_connection(&self) -> Arc<dyn AmqpConnection> {
        let _ = self.mock.call("getConnection", &[]);
        lock(&self.connection)
            .clone()
            .unwrap_or_else(|| MockConnection::new() as Arc<dyn AmqpConnection>)
    }
}

/// A mock of `\AMQPExchange`.
pub struct MockExchange {
    pub mock: Mock,
}

impl MockExchange {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("AMQPExchange", void),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }
}

impl AmqpExchange for MockExchange {
    fn set_name(&self, name: Option<&str>) {
        let _ = self.mock.call("setName", &[opt(name)]);
    }

    fn set_type(&self, exchange_type: Option<&str>) {
        let _ = self.mock.call("setType", &[opt(exchange_type)]);
    }

    fn set_flags(&self, flags: Option<i64>) {
        let _ = self
            .mock
            .call("setFlags", &[flags.map_or(Value::Null, Value::Int)]);
    }

    fn set_arguments(&self, arguments: &PhpArray) -> Result<()> {
        self.mock
            .call("setArguments", &[Value::Array(arguments.clone())])
            .map(|_| ())
    }

    fn declare_exchange(&self) -> Result<()> {
        self.mock.call("declareExchange", &[]).map(|_| ())
    }

    fn bind(
        &self,
        exchange_name: &str,
        routing_key: Option<&str>,
        arguments: &PhpArray,
    ) -> Result<()> {
        self.mock
            .call(
                "bind",
                &[
                    Value::from(exchange_name),
                    opt(routing_key),
                    Value::Array(arguments.clone()),
                ],
            )
            .map(|_| ())
    }

    fn publish(
        &self,
        message: &PhpString,
        routing_key: Option<&str>,
        flags: i64,
        attributes: &PhpArray,
    ) -> Result<()> {
        self.mock
            .call(
                "publish",
                &[
                    Value::String(message.clone()),
                    opt(routing_key),
                    Value::Int(flags),
                    Value::Array(attributes.clone()),
                ],
            )
            .map(|_| ())
    }
}

/// `TestAmqpFactory` (upstream's test class), or `$this->createStub(AmqpFactory::class)`
/// with `willReturn(...)` lists: each `create*()` gives the next object of
/// its list, and the last one again once the list is used up.
pub struct TestAmqpFactory {
    pub mock: Mock,
    connections: Mutex<VecDeque<Arc<dyn AmqpConnection>>>,
    channels: Mutex<VecDeque<Arc<dyn AmqpChannel>>>,
    queues: Mutex<VecDeque<Arc<dyn AmqpQueue>>>,
    exchanges: Mutex<VecDeque<Arc<dyn AmqpExchange>>>,
}

fn next<T: ?Sized>(list: &Mutex<VecDeque<Arc<T>>>, what: &str) -> Arc<T> {
    let mut list = lock(list);
    if list.len() > 1 {
        list.pop_front().unwrap()
    } else {
        Arc::clone(
            list.front()
                .unwrap_or_else(|| panic!("no {what} configured")),
        )
    }
}

impl TestAmqpFactory {
    /// `new TestAmqpFactory($connection, $channel, $queue, $exchange)`.
    pub fn new(
        connection: Arc<dyn AmqpConnection>,
        channel: Arc<dyn AmqpChannel>,
        queue: Arc<dyn AmqpQueue>,
        exchange: Arc<dyn AmqpExchange>,
    ) -> Arc<Self> {
        Self::lists(vec![connection], vec![channel], vec![queue], vec![exchange])
    }

    /// A factory whose `create*()` methods give these objects in turn.
    pub fn lists(
        connections: Vec<Arc<dyn AmqpConnection>>,
        channels: Vec<Arc<dyn AmqpChannel>>,
        queues: Vec<Arc<dyn AmqpQueue>>,
        exchanges: Vec<Arc<dyn AmqpExchange>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("AmqpFactory", void),
            connections: Mutex::new(connections.into()),
            channels: Mutex::new(channels.into()),
            queues: Mutex::new(queues.into()),
            exchanges: Mutex::new(exchanges.into()),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// The factory as the transport takes it.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the connection takes an optional factory, as upstream's nullable argument"
    )]
    pub fn factory(self: &Arc<Self>) -> Option<Arc<dyn AmqpFactory>> {
        Some(Arc::clone(self) as Arc<dyn AmqpFactory>)
    }
}

impl AmqpFactory for TestAmqpFactory {
    fn create_connection(&self, credentials: &PhpArray) -> Result<Arc<dyn AmqpConnection>> {
        self.mock
            .call("createConnection", &[Value::Array(credentials.clone())])?;
        Ok(next(&self.connections, "connection"))
    }

    fn create_channel(
        &self,
        _connection: &Arc<dyn AmqpConnection>,
    ) -> Result<Arc<dyn AmqpChannel>> {
        self.mock.call("createChannel", &[])?;
        Ok(next(&self.channels, "channel"))
    }

    fn create_queue(&self, _channel: &Arc<dyn AmqpChannel>) -> Result<Arc<dyn AmqpQueue>> {
        self.mock.call("createQueue", &[])?;
        Ok(next(&self.queues, "queue"))
    }

    fn create_exchange(&self, _channel: &Arc<dyn AmqpChannel>) -> Result<Arc<dyn AmqpExchange>> {
        self.mock.call("createExchange", &[])?;
        Ok(next(&self.exchanges, "exchange"))
    }
}

/// Stubs of the four objects, for a factory a test only needs to make
/// the connection work.
pub fn stub_factory() -> Arc<TestAmqpFactory> {
    TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        MockQueue::new(),
        MockExchange::new(),
    )
}

/// What `get()` gives once: an envelope, nothing, or an exception.
type Received = Result<Option<AmqpEnvelope>>;

/// The arguments of a `publish()` call: body, headers, delay and stamp.
pub type Published = (PhpString, PhpArray, i64, Option<AmqpStamp>);

/// A mock of the transport's `Connection`.
pub struct MockTransportConnection {
    pub mock: Mock,
    pub queue_names: Mutex<Vec<String>>,
    envelopes: Mutex<HashMap<String, VecDeque<Received>>>,
    /// The arguments of each `publish()` call: body, headers, delay, stamp.
    pub published: Mutex<Vec<Published>>,
    /// The messages of each `publishBatch()` call.
    pub published_batches: Mutex<Vec<Vec<(Key, BatchMessage)>>>,
    /// What `publishBatch()` gives.
    pub batch_exceptions: Mutex<Vec<(Key, Throwable)>>,
    /// What `consume()` gives.
    pub consumed: Mutex<Vec<(String, AmqpEnvelope)>>,
}

impl MockTransportConnection {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("Connection", |method| match method {
                "getprefetchcount" | "countmessagesinqueues" => Value::Int(0),
                "ack" | "nack" => Value::Bool(false),
                _ => Value::Null,
            }),
            queue_names: Mutex::new(Vec::new()),
            envelopes: Mutex::new(HashMap::new()),
            published: Mutex::new(Vec::new()),
            published_batches: Mutex::new(Vec::new()),
            batch_exceptions: Mutex::new(Vec::new()),
            consumed: Mutex::new(Vec::new()),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// `->method('getQueueNames')->willReturn($names)`.
    pub fn with_queue_names(self: &Arc<Self>, names: &[&str]) -> Arc<Self> {
        *lock(&self.queue_names) = names.iter().map(|n| (*n).to_owned()).collect();
        Arc::clone(self)
    }

    /// What `get($queueName)` gives, one per call (`null` after them).
    pub fn with_envelopes(
        self: &Arc<Self>,
        queue_name: &str,
        envelopes: Vec<Result<Option<AmqpEnvelope>>>,
    ) -> Arc<Self> {
        lock(&self.envelopes).insert(queue_name.to_owned(), envelopes.into());
        Arc::clone(self)
    }

    /// The connection as the transport takes it.
    pub fn connection(self: &Arc<Self>) -> Arc<dyn ConnectionInterface> {
        Arc::clone(self) as Arc<dyn ConnectionInterface>
    }
}

impl ConnectionInterface for MockTransportConnection {
    fn publish(
        &self,
        body: &PhpString,
        headers: &PhpArray,
        delay_in_ms: i64,
        amqp_stamp: Option<&AmqpStamp>,
    ) -> Result<()> {
        lock(&self.published).push((
            body.clone(),
            headers.clone(),
            delay_in_ms,
            amqp_stamp.cloned(),
        ));
        self.mock
            .call(
                "publish",
                &[
                    Value::String(body.clone()),
                    Value::Array(headers.clone()),
                    Value::Int(delay_in_ms),
                ],
            )
            .map(|_| ())
    }

    fn publish_batch(&self, messages: Vec<(Key, BatchMessage)>) -> Result<Vec<(Key, Throwable)>> {
        lock(&self.published_batches).push(messages);
        self.mock.call("publishBatch", &[])?;
        Ok(lock(&self.batch_exceptions).clone())
    }

    fn consume(
        &self,
        queue_names: &[String],
        fetch_size: i64,
    ) -> Result<Vec<(String, AmqpEnvelope)>> {
        self.mock.call(
            "consume",
            &[
                list_of(
                    queue_names
                        .iter()
                        .map(|n| Value::from(n.as_str()))
                        .collect(),
                ),
                Value::Int(fetch_size),
            ],
        )?;
        Ok(std::mem::take(&mut *lock(&self.consumed)))
    }

    fn get_prefetch_count(&self) -> i64 {
        self.mock
            .call("getPrefetchCount", &[])
            .map_or(0, |v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn keepalive(&self) -> Result<()> {
        self.mock.call("keepalive", &[]).map(|_| ())
    }

    fn close(&self) -> Result<()> {
        self.mock.call("close", &[]).map(|_| ())
    }

    fn count_messages_in_queues(&self) -> Result<i64> {
        self.mock
            .call("countMessagesInQueues", &[])
            .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn get(&self, queue_name: &str) -> Result<Option<AmqpEnvelope>> {
        self.mock.call("get", &[Value::from(queue_name)])?;
        lock(&self.envelopes)
            .get_mut(queue_name)
            .and_then(VecDeque::pop_front)
            .unwrap_or(Ok(None))
    }

    fn ack(&self, message: &AmqpEnvelope, queue_name: &str) -> Result<bool> {
        self.mock
            .call(
                "ack",
                &[
                    message.get_delivery_tag().map_or(Value::Null, Value::Int),
                    Value::from(queue_name),
                ],
            )
            .map(|v| v.is_truthy())
    }

    fn nack(&self, message: &AmqpEnvelope, queue_name: &str, flags: i64) -> Result<bool> {
        self.mock
            .call(
                "nack",
                &[
                    message.get_delivery_tag().map_or(Value::Null, Value::Int),
                    Value::from(queue_name),
                    Value::Int(flags),
                ],
            )
            .map(|v| v.is_truthy())
    }

    fn setup(&self) -> Result<()> {
        self.mock.call("setup", &[]).map(|_| ())
    }

    fn get_queue_names(&self) -> Vec<String> {
        let _ = self.mock.call("getQueueNames", &[]);
        lock(&self.queue_names).clone()
    }

    fn queue(&self, queue_name: &str) -> Result<Arc<dyn AmqpQueue>> {
        self.mock.call("queue", &[Value::from(queue_name)])?;
        Ok(MockQueue::new() as Arc<dyn AmqpQueue>)
    }

    fn clear(&self) {
        let _ = self.mock.call("clear", &[]);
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
