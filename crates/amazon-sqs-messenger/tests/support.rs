//! The test doubles of upstream's tests: PHPUnit mocks of async-aws's
//! `SqsClient`, of the transport's `Connection` and of
//! `SerializerInterface`, and the fixture message.
//!
//! A mock records each method's expectation (`expects()`, `with()`,
//! `willReturn()`...) and checks the call count when it is dropped, as
//! PHPUnit does at the end of a test. A method without a configured
//! return value returns what PHPUnit generates from its declared return
//! type. The `SqsClient` mock sees each input as the array upstream's
//! `Connection` passes.
//!
//! Upstream: none

use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use async_aws_core::exception::{Error as AwsError, Result as AwsResult};
use async_aws_core::result::{MockableResult, ResultBase};
use async_aws_core::sts::{GetCallerIdentityData, GetCallerIdentityResponse};
use async_aws_core::test::result_mock_factory::ResultMockFactory;
use async_aws_core::waiter::WaiterState;
use async_aws_sqs::input::{
    ChangeMessageVisibilityRequest, CreateQueueRequest, DeleteMessageRequest,
    GetQueueAttributesRequest, GetQueueUrlRequest, ReceiveMessageRequest, SendMessageBatchRequest,
    SendMessageRequest,
};
use async_aws_sqs::result::{
    CreateQueueResult, GetQueueAttributesResult, GetQueueUrlResult, QueueExistsWaiter,
    ReceiveMessageResult, SendMessageBatchResult, SendMessageResult,
};
use async_aws_sqs::value_object::MessageAttributeValue;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_amazon_sqs_messenger::transport::{
    AsyncAwsThrowable, ConnectionInterface, SqsApi, SqsEnvelope, SqsMessage, StsApi,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable, WrappedList};
use symfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use symfony_messenger::transport::serialization::{Serializer, SerializerInterface, classes};
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, DateTimeNormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};

pub const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Tests\\Fixtures\\DummyMessage";

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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

/// `$value` as a PHP value, `null` for `None`.
pub fn opt_str(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

fn opt_int(value: Option<i64>) -> Value {
    value.map_or(Value::Null, Value::Int)
}

fn pairs(value: Option<&Vec<(String, String)>>) -> Value {
    value.map_or(Value::Null, |pairs| {
        let mut array = PhpArray::new();
        for (name, value) in pairs {
            array.insert(name.as_str(), Value::from(value.as_str()));
        }
        Value::Array(array)
    })
}

fn list(values: Option<&Vec<String>>) -> Value {
    values.map_or(Value::Null, |values| {
        Value::Array(PhpArray::list(
            values.iter().map(|value| Value::from(value.as_str())),
        ))
    })
}

/// The array upstream's `Connection` passes to `getQueueUrl()` and
/// `queueExists()`.
pub fn get_queue_url_args(input: &GetQueueUrlRequest) -> PhpArray {
    map(vec![
        ("QueueName", opt_str(input.queue_name.as_deref())),
        (
            "QueueOwnerAWSAccountId",
            opt_str(input.queue_owner_aws_account_id.as_deref()),
        ),
    ])
}

/// The array upstream's `Connection` passes to `receiveMessage()`.
pub fn receive_message_args(input: &ReceiveMessageRequest) -> PhpArray {
    map(vec![
        ("QueueUrl", opt_str(input.queue_url.as_deref())),
        ("VisibilityTimeout", opt_int(input.visibility_timeout)),
        ("MaxNumberOfMessages", opt_int(input.max_number_of_messages)),
        (
            "MessageAttributeNames",
            list(input.message_attribute_names.as_ref()),
        ),
        (
            "MessageSystemAttributeNames",
            list(input.message_system_attribute_names.as_ref()),
        ),
        ("WaitTimeSeconds", opt_int(input.wait_time_seconds)),
    ])
}

/// What a configured `SqsClient` method gives: its result or the
/// exception.
type AnswerFn<T> = Box<dyn FnMut(&PhpArray) -> AwsResult<T> + Send>;

/// A mock of async-aws's `SqsClient`.
pub struct MockSqsClient {
    pub mock: Mock,
    answers: Mutex<HashMap<&'static str, Box<dyn Any + Send>>>,
    never_anything: AtomicBool,
    /// `$request['MessageAttributes']` of the last `sendMessage()`.
    pub sent_attributes: Mutex<Vec<(String, MessageAttributeValue)>>,
}

impl MockSqsClient {
    /// `$this->createMock(SqsClient::class)`.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("SqsClient", |_| Value::Null),
            answers: Mutex::new(HashMap::new()),
            never_anything: AtomicBool::new(false),
            sent_attributes: Mutex::new(Vec::new()),
        })
    }

    /// `$client->expects(...)->method($method)->with(...)`.
    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// `$client->expects($this->never())->method($this->anything())`.
    pub fn never_anything(self: &Arc<Self>) -> Arc<Self> {
        self.never_anything.store(true, Ordering::SeqCst);
        Arc::clone(self)
    }

    /// `->willReturnCallback()` (and `willReturn()`, `willReturnMap()`,
    /// `willReturnOnConsecutiveCalls()`) of `method`, typed.
    pub fn answer<T: 'static>(
        self: &Arc<Self>,
        method: &'static str,
        answer: impl FnMut(&PhpArray) -> AwsResult<T> + Send + 'static,
    ) -> Arc<Self> {
        let answer: AnswerFn<T> = Box::new(answer);
        lock(&self.answers).insert(method, Box::new(answer));
        Arc::clone(self)
    }

    /// `->willReturnOnConsecutiveCalls(...$results)` of `method`.
    pub fn consecutive<T: Send + 'static>(
        self: &Arc<Self>,
        method: &'static str,
        results: Vec<AwsResult<T>>,
    ) -> Arc<Self> {
        let mut results: VecDeque<AwsResult<T>> = results.into();
        self.answer(method, move |_| {
            results
                .pop_front()
                .unwrap_or_else(|| panic!("no more results for {method}()"))
        })
    }

    /// The client as the connection takes it.
    pub fn client(self: &Arc<Self>) -> Arc<dyn SqsApi> {
        Arc::clone(self) as Arc<dyn SqsApi>
    }

    fn call<T: 'static>(
        &self,
        method: &'static str,
        args: &PhpArray,
        default: impl FnOnce() -> T,
    ) -> AwsResult<T> {
        assert!(
            !self.never_anything.load(Ordering::SeqCst),
            "SqsClient::{method}() was not expected to be called."
        );
        self.mock
            .call(method, &[Value::Array(args.clone())])
            .unwrap_or_else(|e| panic!("{method}(): {e:?}"));
        let mut answers = lock(&self.answers);
        if let Some(answer) = answers.get_mut(method) {
            let answer = answer
                .downcast_mut::<AnswerFn<T>>()
                .unwrap_or_else(|| panic!("{method}() answers another type"));
            return answer(args);
        }
        Ok(default())
    }
}

/// `ResultMockFactory::create($class, [])`: what PHPUnit returns for an
/// unconfigured method.
fn mocked<T: MockableResult>() -> T {
    ResultMockFactory::create::<T>(T::Data::default())
}

impl SqsApi for MockSqsClient {
    fn change_message_visibility(
        &self,
        input: &ChangeMessageVisibilityRequest,
    ) -> AwsResult<ResultBase> {
        let args = map(vec![
            ("QueueUrl", opt_str(input.queue_url.as_deref())),
            ("ReceiptHandle", opt_str(input.receipt_handle.as_deref())),
            ("VisibilityTimeout", opt_int(input.visibility_timeout)),
        ]);
        self.call("changeMessageVisibility", &args, mocked)
    }

    fn create_queue(&self, input: &CreateQueueRequest) -> AwsResult<CreateQueueResult> {
        let args = map(vec![
            ("QueueName", opt_str(input.queue_name.as_deref())),
            ("Attributes", pairs(input.attributes.as_ref())),
            ("tags", pairs(input.tags.as_ref())),
        ]);
        self.call("createQueue", &args, mocked)
    }

    fn delete_message(&self, input: &DeleteMessageRequest) -> AwsResult<ResultBase> {
        let args = map(vec![
            ("QueueUrl", opt_str(input.queue_url.as_deref())),
            ("ReceiptHandle", opt_str(input.receipt_handle.as_deref())),
        ]);
        self.call("deleteMessage", &args, mocked)
    }

    fn get_queue_attributes(
        &self,
        input: &GetQueueAttributesRequest,
    ) -> AwsResult<GetQueueAttributesResult> {
        let args = map(vec![
            ("QueueUrl", opt_str(input.queue_url.as_deref())),
            ("AttributeNames", list(input.attribute_names.as_ref())),
        ]);
        self.call("getQueueAttributes", &args, mocked)
    }

    fn get_queue_url(&self, input: &GetQueueUrlRequest) -> AwsResult<GetQueueUrlResult> {
        self.call("getQueueUrl", &get_queue_url_args(input), mocked)
    }

    fn queue_exists(&self, input: &GetQueueUrlRequest) -> AwsResult<QueueExistsWaiter> {
        self.call("queueExists", &get_queue_url_args(input), || {
            ResultMockFactory::waiter::<QueueExistsWaiter>(WaiterState::Failure).unwrap()
        })
    }

    fn receive_message(&self, input: &ReceiveMessageRequest) -> AwsResult<ReceiveMessageResult> {
        self.call("receiveMessage", &receive_message_args(input), mocked)
    }

    fn send_message(&self, input: &SendMessageRequest) -> AwsResult<SendMessageResult> {
        let args = map(vec![
            ("QueueUrl", opt_str(input.queue_url.as_deref())),
            ("MessageBody", opt_str(input.message_body.as_deref())),
            ("MessageGroupId", opt_str(input.message_group_id.as_deref())),
            (
                "MessageDeduplicationId",
                opt_str(input.message_deduplication_id.as_deref()),
            ),
        ]);
        *lock(&self.sent_attributes) = input.message_attributes.clone().unwrap_or_default();
        self.call("sendMessage", &args, mocked)
    }

    fn send_message_batch(
        &self,
        input: &SendMessageBatchRequest,
    ) -> AwsResult<SendMessageBatchResult> {
        let entries = input.entries.iter().flatten().map(|entry| {
            let mut fields = map(vec![
                ("Id", Value::from(entry.id.as_str())),
                ("MessageBody", Value::from(entry.message_body.as_str())),
            ]);
            if let Some(delay) = entry.delay_seconds {
                fields.insert("DelaySeconds", Value::Int(delay));
            }
            let mut attributes = PhpArray::new();
            for (name, attribute) in entry.message_attributes.iter().flatten() {
                attributes.insert(
                    name.as_str(),
                    map_value(vec![
                        ("DataType", Value::from(attribute.data_type.as_str())),
                        ("StringValue", opt_str(attribute.get_string_value())),
                    ]),
                );
            }
            fields.insert("MessageAttributes", Value::Array(attributes));
            for (name, value) in [
                ("MessageGroupId", &entry.message_group_id),
                ("MessageDeduplicationId", &entry.message_deduplication_id),
            ] {
                if let Some(value) = value {
                    fields.insert(name, Value::from(value.as_str()));
                }
            }
            Value::Array(fields)
        });
        let args = map(vec![
            ("QueueUrl", opt_str(input.queue_url.as_deref())),
            ("Entries", Value::Array(PhpArray::list(entries))),
        ]);
        self.call("sendMessageBatch", &args, mocked)
    }
}

/// A mock of async-aws's `StsClient`: the account of its caller, or `None`
/// for a client that must not be called.
pub struct MockStsClient {
    mock: Mock,
    account: Option<&'static str>,
}

impl MockStsClient {
    pub fn with_account(account: Option<&'static str>) -> Arc<dyn StsApi> {
        let mock = Mock::new("StsClient", |_| Value::Null);
        mock.on(
            "getCallerIdentity",
            if account.is_some() {
                Expect::once()
            } else {
                Expect::never()
            },
        );
        Arc::new(Self { mock, account })
    }
}

impl StsApi for MockStsClient {
    fn get_caller_identity(&self) -> AwsResult<GetCallerIdentityResponse> {
        self.mock
            .call("getCallerIdentity", &[])
            .unwrap_or_else(|e| panic!("getCallerIdentity(): {e:?}"));
        Ok(ResultMockFactory::create::<GetCallerIdentityResponse>(
            GetCallerIdentityData {
                account: self.account.map(str::to_owned),
                ..GetCallerIdentityData::default()
            },
        ))
    }
}

/// `new NetworkException('Could not contact remote server.')`.
pub fn network_exception() -> AwsError {
    AwsError::Network {
        message: "Could not contact remote server.".to_owned(),
        previous: None,
    }
}

/// An async-aws exception as messenger throws it.
pub fn aws_thrown(e: AwsError) -> Throwable {
    AsyncAwsThrowable::throwable(e)
}

/// A `ServerException` (an `HttpException`) for a 500 response.
pub fn http_exception() -> AwsError {
    let result = ResultMockFactory::create_failing::<ResultBase>(500, None, &[]).unwrap();
    result.resolve(None).unwrap_err()
}

/// A mock of the transport's `Connection`.
pub struct MockConnection {
    pub mock: Mock,
    pub envelopes: Mutex<Option<Vec<SqsEnvelope>>>,
    /// What `sendBatch()` gives.
    pub exceptions: Mutex<WrappedList>,
}

impl MockConnection {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            mock: Mock::new("Connection", |method| match method {
                "getmessagecount" => Value::Int(0),
                _ => Value::Null,
            }),
            envelopes: Mutex::new(None),
            exceptions: Mutex::new(Vec::new()),
        })
    }

    pub fn on(self: &Arc<Self>, method: &str, expect: Expect) -> Arc<Self> {
        self.mock.on(method, expect);
        Arc::clone(self)
    }

    /// `->method('get')->willReturn($envelopes)`.
    pub fn with_envelopes(self: &Arc<Self>, envelopes: Vec<SqsEnvelope>) -> Arc<Self> {
        *lock(&self.envelopes) = Some(envelopes);
        Arc::clone(self)
    }

    /// The connection as the transport takes it.
    pub fn connection(self: &Arc<Self>) -> Arc<dyn ConnectionInterface> {
        Arc::clone(self) as Arc<dyn ConnectionInterface>
    }
}

/// The arguments of `Connection::send()`.
fn send_args(message: &SqsMessage) -> [Value; 6] {
    [
        Value::String(message.body.clone()),
        Value::Array(message.headers.clone()),
        opt_int(message.delay),
        opt_str(message.message_group_id.as_deref()),
        opt_str(message.message_deduplication_id.as_deref()),
        opt_str(message.xray_trace_id.as_deref()),
    ]
}

impl ConnectionInterface for MockConnection {
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<SqsEnvelope>>> {
        self.mock.call("get", &[Value::Int(fetch_size)])?;
        Ok(lock(&self.envelopes).clone())
    }

    fn setup(&self) -> Result<()> {
        self.mock.call("setup", &[]).map(|_| ())
    }

    fn delete(&self, id: &str) -> Result<()> {
        self.mock.call("delete", &[Value::from(id)]).map(|_| ())
    }

    fn reject(&self, id: &str) -> Result<()> {
        self.mock.call("reject", &[Value::from(id)]).map(|_| ())
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.mock
            .call("keepalive", &[Value::from(id), opt_int(seconds)])
            .map(|_| ())
    }

    fn get_message_count(&self) -> Result<i64> {
        self.mock
            .call("getMessageCount", &[])
            .map(|value| php2rs_compatibility_tools::value::ops::to_int(&value))
    }

    fn send(&self, message: &SqsMessage) -> Result<()> {
        self.mock.call("send", &send_args(message)).map(|_| ())
    }

    fn send_batch(&self, messages: &[(Key, SqsMessage)]) -> Result<WrappedList> {
        let mut args = PhpArray::new();
        for (key, message) in messages {
            args.insert(
                key.clone(),
                Value::Array(PhpArray::list(send_args(message))),
            );
        }
        self.mock.call("sendBatch", &[Value::Array(args)])?;
        Ok(std::mem::take(&mut *lock(&self.exceptions)))
    }

    fn reset(&self) -> Result<()> {
        self.mock.call("reset", &[]).map(|_| ())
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
