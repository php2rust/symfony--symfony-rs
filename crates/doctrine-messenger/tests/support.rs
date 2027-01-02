//! The test doubles of upstream's tests: PHPUnit mocks of DBAL's
//! `Connection`, `QueryBuilder` and `Result`, of the transport's
//! `Connection` and of `SerializerInterface`, and the fixture classes.
//!
//! A mock records each method's expectation (`expects()`, `with()`,
//! `willReturn()`...) and checks the call count when it is dropped, as
//! PHPUnit does at the end of a test. A method without a configured
//! return value returns what PHPUnit generates from its declared return
//! type.
//!
//! Upstream: none

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};
use php2rs_rustfony_doctrine_messenger::transport::ConnectionInterface;
use php2rs_rustfony_doctrine_messenger::transport::connection::{ExecuteStatement, NewMessage};
use php2rs_rustfony_doctrine_messenger::transport::dbal::{
    DBAL_EXCEPTION, DbalConnection, DbalQueryBuilder, DbalResult, DbalThrowable,
    QueryBuilderInterface, SchemaManagerInterface,
};
use php2rust_doctrine_dbal::platforms::{MySQLPlatform, SharedPlatform};
use php2rust_doctrine_dbal::query::ConflictResolutionMode;
use php2rust_doctrine_dbal::schema::{Schema, SchemaConfig, SchemaDiff, SchemaDiffParts, Table};
use php2rust_doctrine_dbal::{Configuration, Exception as DbalException, ParameterTypes};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable};
use symfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use symfony_messenger::transport::serialization::{Serializer, SerializerInterface, classes};
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, DateTimeNormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};

pub const DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Tests\\Fixtures\\DummyMessage";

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

enum Will {
    Default,
    Return(Value),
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

/// `(string) $value`.
pub fn string_of(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

/// `[$k1 => $v1, ...]`.
pub fn map(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(Key::from(k), v);
    }
    array
}

/// A PHP list of `values`.
pub fn list_of(values: Vec<Value>) -> Value {
    let mut list = PhpArray::new();
    for value in values {
        let _ = list.push(value);
    }
    Value::Array(list)
}

/// `json_encode($value)`.
pub fn json_encode(value: &Value) -> String {
    php2rs_compatibility_tools::value::json::encode(value, 0, 512)
        .ok()
        .and_then(|e| e.json)
        .unwrap_or_default()
}

/// `['type' => DummyMessage::class]`.
pub fn dummy_headers() -> Value {
    Value::Array(map(vec![("type", Value::from(DUMMY_MESSAGE))]))
}

/// A DBAL exception of `class` (a stub of `Doctrine\DBAL\Exception` for
/// [`DBAL_EXCEPTION`]).
pub fn dbal_exception(class: &'static str, message: &str) -> Throwable {
    DbalThrowable::throwable(DbalException::new(class, message.to_owned()))
}

/// `$this->createStub(DBALException::class)`.
pub fn dbal_stub_exception() -> Throwable {
    dbal_exception(DBAL_EXCEPTION, "")
}

/// `new \RuntimeException($message)`.
pub fn runtime_exception(message: &str) -> Throwable {
    Arc::new(Thrown::new("RuntimeException", message, 0))
}

/// The return value PHPUnit generates for a method of `Result`.
fn result_default(method: &str) -> Value {
    match method {
        "fetchallassociative" => Value::Array(PhpArray::new()),
        _ => Value::Bool(false),
    }
}

/// A mock of DBAL's `Result`.
#[derive(Clone)]
pub struct MockResult(pub Arc<Mock>);

impl MockResult {
    pub fn new() -> Self {
        Self(Arc::new(Mock::new("Result", result_default)))
    }

    pub fn on(&self, method: &str, expect: Expect) -> &Self {
        self.0.on(method, expect);
        self
    }

    /// `getGetResultMock($expectedResult)`.
    pub fn get_result(expected: Option<PhpArray>) -> Self {
        let result = Self::new();
        result.on(
            "fetchAllAssociative",
            Expect::once().returns(list_of(expected.into_iter().map(Value::Array).collect())),
        );
        result
    }

    /// `getFindResultMock($expectedResult)`.
    pub fn find_result(expected: PhpArray) -> Self {
        let result = Self::new();
        result.on("fetchAssociative", Expect::once().returns(expected));
        result
    }
}

fn rows_of(value: Value) -> Vec<PhpArray> {
    match value {
        Value::Array(rows) => rows
            .values()
            .filter_map(|row| match row {
                Value::Array(row) => Some(row.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

impl DbalResult for MockResult {
    fn fetch_all_associative(&mut self) -> Result<Vec<PhpArray>> {
        self.0.call("fetchAllAssociative", &[]).map(rows_of)
    }

    fn fetch_associative(&mut self) -> Result<Option<PhpArray>> {
        Ok(match self.0.call("fetchAssociative", &[])? {
            Value::Array(row) => Some(row),
            _ => None,
        })
    }

    fn fetch_one(&mut self) -> Result<Option<Value>> {
        Ok(match self.0.call("fetchOne", &[])? {
            Value::Bool(false) => None,
            other => Some(other),
        })
    }
}

/// The return value PHPUnit generates for a method of `QueryBuilder`.
fn query_builder_default(method: &str) -> Value {
    match method {
        "getsql" => Value::from(""),
        "getparameters" => Value::Array(PhpArray::new()),
        _ => Value::Null,
    }
}

/// A mock of DBAL's `QueryBuilder`: each builder method returns the
/// builder.
#[derive(Clone)]
pub struct MockQueryBuilder(pub Arc<Mock>);

impl MockQueryBuilder {
    /// `getQueryBuilderMock()` / `getQueryBuilderStub()`.
    pub fn new() -> Self {
        Self(Arc::new(Mock::new("QueryBuilder", query_builder_default)))
    }

    pub fn on(&self, method: &str, expect: Expect) -> &Self {
        self.0.on(method, expect);
        self
    }

    fn call(&self, method: &str, args: &[Value]) {
        // the builder methods return the builder: an exception is all they can give
        if let Err(e) = self.0.call(method, args) {
            panic!("{method}() threw {}", e.message());
        }
    }
}

fn strs(values: &[&str]) -> Value {
    list_of(values.iter().map(|v| Value::from(*v)).collect())
}

fn opt(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

impl QueryBuilderInterface for MockQueryBuilder {
    fn select(&mut self, expressions: &[&str]) {
        self.call("select", &[strs(expressions)]);
    }

    fn from(&mut self, table: &str, alias: Option<&str>) {
        self.call("from", &[Value::from(table), opt(alias)]);
    }

    fn insert(&mut self, table: &str) {
        self.call("insert", &[Value::from(table)]);
    }

    fn update(&mut self, table: &str) {
        self.call("update", &[Value::from(table)]);
    }

    fn set(&mut self, key: &str, value: &str) {
        self.call("set", &[Value::from(key), Value::from(value)]);
    }

    fn values(&mut self, values: &[(&str, &str)]) {
        let values = values.iter().map(|(k, v)| (*k, Value::from(*v))).collect();
        self.call("values", &[Value::Array(map(values))]);
    }

    fn r#where(&mut self, predicate: &str) {
        self.call("where", &[Value::from(predicate)]);
    }

    fn and_where(&mut self, predicate: &str) {
        self.call("andWhere", &[Value::from(predicate)]);
    }

    fn order_by(&mut self, sort: &str, order: Option<&str>) {
        self.call("orderBy", &[Value::from(sort), opt(order)]);
    }

    fn set_max_results(&mut self, max_results: Option<i64>) {
        self.call(
            "setMaxResults",
            &[max_results.map_or(Value::Null, Value::Int)],
        );
    }

    fn set_parameters(&mut self, params: PhpArray, _types: ParameterTypes) {
        self.call("setParameters", &[Value::Array(params)]);
    }

    fn get_parameters(&self) -> PhpArray {
        match self.0.call("getParameters", &[]) {
            Ok(Value::Array(params)) => params,
            _ => PhpArray::new(),
        }
    }

    fn get_parameter_types(&self) -> ParameterTypes {
        let _ = self.0.call("getParameterTypes", &[]);
        ParameterTypes::new()
    }

    fn for_update(&mut self, mode: ConflictResolutionMode) {
        let mode = match mode {
            ConflictResolutionMode::SkipLocked => "SKIP_LOCKED",
            ConflictResolutionMode::Ordinary => "ORDINARY",
        };
        self.call("forUpdate", &[Value::from(mode)]);
    }

    fn get_sql(&self) -> Result<String> {
        self.0.call("getSQL", &[]).map(|v| string_of(&v))
    }
}

/// The return value PHPUnit generates for a method of DBAL's
/// `Connection`.
fn dbal_default(method: &str) -> Value {
    match method {
        "executestatement" | "insert" | "delete" | "lastinsertid" => Value::Int(0),
        "fetchfirstcolumn" => Value::Array(PhpArray::new()),
        "istransactionactive" | "isconnected" | "fetchone" => Value::Bool(false),
        _ => Value::Null,
    }
}

/// `new Schema()`.
pub fn empty_schema() -> Schema {
    Schema::new(Vec::new(), Vec::new(), None, &[]).unwrap()
}

/// A stub of `AbstractSchemaManager`: its schema config has a maximum
/// identifier length of 63 and no default table options.
struct StubSchemaManager;

impl SchemaManagerInterface for StubSchemaManager {
    fn create_schema_config(&self) -> Result<SchemaConfig> {
        let mut config = SchemaConfig::new();
        config.set_max_identifier_length(63);
        Ok(config)
    }

    fn introspect_schema(&self) -> Result<Schema> {
        Ok(empty_schema())
    }

    fn compare_schemas(&self, _from: &Schema, _to: &Schema) -> Result<SchemaDiff> {
        Ok(SchemaDiff::new(SchemaDiffParts::default()))
    }

    fn create_table(&self, _table: &Table) -> Result<()> {
        Ok(())
    }
}

/// A mock of DBAL's `Connection` (`getDBALConnection()`).
pub struct MockDbal {
    pub mock: Mock,
    pub platform: SharedPlatform,
    pub configuration: Configuration,
    /// What `createQueryBuilder()` returns: a mock, or a real
    /// `QueryBuilder` on the platform.
    pub query_builder: Option<MockQueryBuilder>,
    /// What `executeQuery()` returns.
    pub result: Mutex<Option<MockResult>>,
    pub notifications: Mutex<VecDeque<PhpArray>>,
    pub supports_notify: bool,
}

impl MockDbal {
    /// `getDBALConnection()`: a stub platform, configuration and schema
    /// manager.
    pub fn new() -> Self {
        Self::with_platform(Arc::new(MySQLPlatform::new()))
    }

    /// A mock whose `getDatabasePlatform()` returns `platform`.
    pub fn with_platform(platform: SharedPlatform) -> Self {
        Self {
            mock: Mock::new("Doctrine\\DBAL\\Connection", dbal_default),
            platform,
            configuration: Configuration::new(),
            query_builder: None,
            result: Mutex::new(None),
            notifications: Mutex::new(VecDeque::new()),
            supports_notify: false,
        }
    }

    #[must_use]
    pub fn query_builder(mut self, query_builder: &MockQueryBuilder) -> Self {
        self.query_builder = Some(query_builder.clone());
        self
    }

    #[must_use]
    pub fn result(self, result: &MockResult) -> Self {
        *lock(&self.result) = Some(result.clone());
        self
    }

    pub fn on(&self, method: &str, expect: Expect) -> &Self {
        self.mock.on(method, expect);
        self
    }

    fn call(&self, method: &str, args: &[Value]) -> Result<Value> {
        self.mock.call(method, args)
    }
}

impl DbalConnection for MockDbal {
    fn get_database_platform(&self) -> Result<SharedPlatform> {
        Ok(Arc::clone(&self.platform))
    }

    fn create_query_builder(&self) -> Box<dyn QueryBuilderInterface> {
        let _ = self.call("createQueryBuilder", &[]);
        match &self.query_builder {
            Some(query_builder) => Box::new(query_builder.clone()),
            None => Box::new(DbalQueryBuilder::new(Ok(Arc::clone(&self.platform)))),
        }
    }

    fn get_configuration(&self) -> &Configuration {
        &self.configuration
    }

    fn begin_transaction(&self) -> Result<()> {
        self.call("beginTransaction", &[]).map(drop)
    }

    fn commit(&self) -> Result<()> {
        self.call("commit", &[]).map(drop)
    }

    fn roll_back(&self) -> Result<()> {
        self.call("rollBack", &[]).map(drop)
    }

    fn is_transaction_active(&self) -> bool {
        self.call("isTransactionActive", &[])
            .is_ok_and(|v| v.is_truthy())
    }

    fn close(&self) {
        let _ = self.call("close", &[]);
    }

    fn is_connected(&self) -> bool {
        self.call("isConnected", &[]).is_ok_and(|v| v.is_truthy())
    }

    fn execute_query(
        &self,
        sql: &str,
        params: &PhpArray,
        _types: &ParameterTypes,
    ) -> Result<Box<dyn DbalResult>> {
        self.call(
            "executeQuery",
            &[Value::from(sql), Value::Array(params.clone())],
        )?;
        Ok(Box::new(
            lock(&self.result).clone().unwrap_or_else(MockResult::new),
        ))
    }

    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        _types: &ParameterTypes,
    ) -> Result<i64> {
        self.call(
            "executeStatement",
            &[Value::from(sql), Value::Array(params.clone())],
        )
        .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn fetch_first_column(
        &self,
        sql: &str,
        params: &PhpArray,
        _types: &ParameterTypes,
    ) -> Result<Vec<Value>> {
        Ok(
            match self.call(
                "fetchFirstColumn",
                &[Value::from(sql), Value::Array(params.clone())],
            )? {
                Value::Array(values) => values.values().cloned().collect(),
                _ => Vec::new(),
            },
        )
    }

    fn fetch_one(&self, sql: &str) -> Result<Option<Value>> {
        Ok(match self.call("fetchOne", &[Value::from(sql)])? {
            Value::Bool(false) => None,
            other => Some(other),
        })
    }

    fn last_insert_id(&self) -> Result<Value> {
        self.call("lastInsertId", &[])
    }

    fn insert(&self, table: &str, data: &PhpArray, _types: &ParameterTypes) -> Result<i64> {
        self.call("insert", &[Value::from(table), Value::Array(data.clone())])
            .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn delete(&self, table: &str, criteria: &PhpArray) -> Result<i64> {
        self.call(
            "delete",
            &[Value::from(table), Value::Array(criteria.clone())],
        )
        .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn create_schema_manager(&self) -> Result<Box<dyn SchemaManagerInterface + '_>> {
        self.call("createSchemaManager", &[])?;
        Ok(Box::new(StubSchemaManager))
    }

    fn get_notify(&self, timeout_ms: i64) -> Result<Option<PhpArray>> {
        self.call("getNotify", &[Value::Int(timeout_ms)])?;
        Ok(lock(&self.notifications).pop_front())
    }

    fn supports_notify(&self) -> bool {
        self.supports_notify
    }
}

/// The return value PHPUnit generates for a method of the transport's
/// `Connection`.
fn connection_default(method: &str) -> Value {
    match method {
        "send" => Value::from(""),
        "findall" | "findallinbatches" | "sendbatch" | "getconfiguration" => {
            Value::Array(PhpArray::new())
        }
        "getmessagecount" => Value::Int(0),
        "ack" | "reject" | "closeifdisconnected" => Value::Bool(false),
        _ => Value::Null,
    }
}

/// A mock of the transport's `Connection`.
pub struct MockConnection {
    pub mock: Mock,
    /// What `findAllInBatches()` throws after its rows.
    pub batch_error: Mutex<Option<Throwable>>,
    /// How many rows of `findAllInBatches()` were read.
    pub batch_reads: AtomicUsize,
}

impl MockConnection {
    pub fn new() -> Self {
        Self {
            mock: Mock::new("Connection", connection_default),
            batch_error: Mutex::new(None),
            batch_reads: AtomicUsize::new(0),
        }
    }

    pub fn on(&self, method: &str, expect: Expect) -> &Self {
        self.mock.on(method, expect);
        self
    }
}

fn arrays_of(value: Value) -> Vec<PhpArray> {
    rows_of(value)
}

impl ConnectionInterface for MockConnection {
    fn reset(&self) {
        let _ = self.mock.call("reset", &[]);
    }

    fn get_configuration(&self) -> PhpArray {
        match self.mock.call("getConfiguration", &[]) {
            Ok(Value::Array(configuration)) => configuration,
            _ => PhpArray::new(),
        }
    }

    fn send(&self, body: &PhpString, headers: &Value, delay: i64) -> Result<String> {
        self.mock
            .call(
                "send",
                &[
                    Value::String(body.clone()),
                    headers.clone(),
                    Value::Int(delay),
                ],
            )
            .map(|v| string_of(&v))
    }

    fn send_batch(&self, messages: &[(Key, NewMessage)]) -> Result<Vec<(Key, String)>> {
        let mut batch = PhpArray::new();
        for (key, message) in messages {
            batch.insert(
                key.clone(),
                list_of(vec![
                    Value::String(message.body.clone()),
                    message.headers.clone(),
                    Value::Int(message.delay),
                ]),
            );
        }
        Ok(match self.mock.call("sendBatch", &[Value::Array(batch)])? {
            Value::Array(ids) => ids
                .iter()
                .map(|(key, id)| (key.clone(), string_of(id)))
                .collect(),
            _ => Vec::new(),
        })
    }

    fn close_if_disconnected(&self) -> Result<bool> {
        self.mock
            .call("closeIfDisconnected", &[])
            .map(|v| v.is_truthy())
    }

    fn get(&self, fetch_size: i64) -> Result<Option<Vec<PhpArray>>> {
        Ok(match self.mock.call("get", &[Value::Int(fetch_size)])? {
            Value::Null => None,
            other => Some(arrays_of(other)),
        })
    }

    fn ack(&self, id: &str) -> Result<bool> {
        self.mock
            .call("ack", &[Value::from(id)])
            .map(|v| v.is_truthy())
    }

    fn reject(&self, id: &str) -> Result<bool> {
        self.mock
            .call("reject", &[Value::from(id)])
            .map(|v| v.is_truthy())
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.mock
            .call(
                "keepalive",
                &[Value::from(id), seconds.map_or(Value::Null, Value::Int)],
            )
            .map(drop)
    }

    fn setup(&self) -> Result<()> {
        self.mock.call("setup", &[]).map(drop)
    }

    fn get_message_count(&self) -> Result<i64> {
        self.mock
            .call("getMessageCount", &[])
            .map(|v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    fn find_all(&self, limit: Option<i64>) -> Result<Vec<PhpArray>> {
        self.mock
            .call("findAll", &[limit.map_or(Value::Null, Value::Int)])
            .map(arrays_of)
    }

    /// The rows of the mocked method, then the exception in
    /// [`Self::batch_error`].
    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<PhpArray>> + '_> {
        match self.mock.call("findAllInBatches", &[]) {
            Ok(rows) => Box::new(
                rows_of(rows)
                    .into_iter()
                    .inspect(|_| {
                        self.batch_reads.fetch_add(1, Ordering::Relaxed);
                    })
                    .map(Ok)
                    .chain(lock(&self.batch_error).clone().map(Err)),
            ),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }

    fn find(&self, id: &Value) -> Result<Option<PhpArray>> {
        Ok(match self.mock.call("find", std::slice::from_ref(id))? {
            Value::Array(row) => Some(row),
            _ => None,
        })
    }

    fn configure_schema(
        &self,
        schema: Schema,
        _for_connection: &dyn DbalConnection,
        _is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> bool,
    ) -> Result<Schema> {
        self.mock.call("configureSchema", &[])?;
        Ok(schema)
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

/// Makes `DummyMessage` known to `unserialize()`, as its autoloaded class
/// is.
pub fn register_dummy() {
    classes::register_class(DUMMY_MESSAGE, move |properties| {
        let object = ModelObject::new(Arc::clone(&DUMMY));
        for (name, value) in properties.iter() {
            if let Key::Str(name) = name
                && name.as_bytes().ends_with(b"\0message")
            {
                object.set("message", value.clone());
            }
        }
        Ok(Arc::new(object) as Object)
    });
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

/// `new Serializer(new SerializerComponent\Serializer([new ObjectNormalizer()],
/// ['json' => new JsonEncoder()]))`.
pub fn object_serializer() -> Arc<dyn SerializerInterface> {
    LazyLock::force(&DUMMY);
    let symfony = symfony_serializer::Serializer::new(
        vec![Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap(),
        )],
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

/// A mock of `SerializerInterface` (or a stub of `PhpSerializer`): the
/// mock checks the calls, the functions give the results.
pub struct MockSerializer {
    pub mock: Mock,
    pub decode: Box<DecodeFn>,
    pub encode: Box<EncodeFn>,
}

/// `decode()` of a [`MockSerializer`].
pub type DecodeFn = dyn Fn(&PhpArray) -> Result<Envelope> + Send + Sync;
/// `encode()` of a [`MockSerializer`].
pub type EncodeFn = dyn Fn(&Envelope) -> Result<PhpArray> + Send + Sync;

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

/// A receiver that has no messages and counts its `get()` calls.
#[derive(Default)]
pub struct EmptyReceiver {
    pub calls: Mutex<usize>,
}

impl symfony_messenger::transport::receiver::ReceiverInterface for EmptyReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        *lock(&self.calls) += 1;
        Ok(Vec::new())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

/// `$this->createStub(MessageBusInterface::class)`.
pub struct StubBus;

impl symfony_messenger::MessageBusInterface for StubBus {
    fn dispatch(
        &self,
        message: Object,
        stamps: Vec<symfony_messenger::stamp::Stamp>,
    ) -> Result<Envelope> {
        Ok(Envelope::new(message, stamps))
    }
}

/// `createWorkerWithTransports($transportNames)`: a worker whose metadata
/// has these transport names.
pub fn create_worker_with_transports(transport_names: &[&str]) -> symfony_messenger::Worker {
    symfony_messenger::Worker::new(
        transport_names
            .iter()
            .map(|name| {
                (
                    (*name).to_owned(),
                    Arc::new(EmptyReceiver::default())
                        as symfony_messenger::transport::receiver::Receiver,
                )
            })
            .collect(),
        Arc::new(StubBus),
        symfony_messenger::worker::WorkerOptions::default(),
    )
}

/// Runs the tests that use the PostgreSQL server one at a time (they
/// share its `queue_table`).
pub fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    lock(&SERIAL)
}

/// `DriverManager::getConnection((new DsnParser())->parse("pdo-pgsql://postgres:password@$host"), $config)`
/// for the host in the `env` variable; `None` (the test skips) without it.
pub fn postgre_sql_driver_connection(env: &str) -> Option<Arc<php2rust_doctrine_dbal::Connection>> {
    let Ok(host) = std::env::var(env) else {
        eprintln!("skipped: Missing {env} env variable");
        return None;
    };
    let params = php2rust_doctrine_dbal::tools::DsnParser::new([("sqlite", "pdo_sqlite")])
        .parse(format!("pdo-pgsql://postgres:password@{host}").as_bytes())
        .unwrap();
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(
        php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory,
    ));
    Some(Arc::new(
        php2rust_doctrine_dbal::DriverManager::get_connection(params, Some(config)).unwrap(),
    ))
}

/// `new \DateTimeImmutable('now + <seconds> seconds', new \DateTimeZone('UTC'))`
/// (the relative formats of the tests: `+1 minute`, `now -2 hours`...).
pub fn from_now(seconds: i64) -> DateTimeImmutable {
    let utc = || TimeZone::identifier("UTC").unwrap();
    let now = DateTimeImmutable::now(utc());
    DateTimeImmutable::from_timestamp(now.timestamp() + seconds, now.microsecond(), utc())
}

/// The parameters of `MESSENGER_DOCTRINE_DSN`, or an in-memory SQLite
/// database.
pub fn dsn_params() -> PhpArray {
    let dsn = std::env::var("MESSENGER_DOCTRINE_DSN")
        .unwrap_or_else(|_| "pdo-sqlite://:memory:".to_owned());
    php2rust_doctrine_dbal::tools::DsnParser::new([("sqlite", "pdo_sqlite")])
        .parse(dsn.as_bytes())
        .unwrap()
}

/// `DriverManager::getConnection($params, $config)` with a schema manager
/// factory, and a logger that keeps the SQL of the statements in
/// `statements`.
pub fn driver_connection(
    statements: Option<&Arc<Mutex<Vec<String>>>>,
) -> Arc<php2rust_doctrine_dbal::Connection> {
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(
        php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory,
    ));
    if let Some(statements) = statements {
        config.set_middlewares(vec![Arc::new(
            php2rust_doctrine_dbal::logging::Middleware::new(Arc::new(SqlLogger(Arc::clone(
                statements,
            )))),
        )]);
    }
    Arc::new(
        php2rust_doctrine_dbal::DriverManager::get_connection(dsn_params(), Some(config)).unwrap(),
    )
}

/// The logger of `createLoggedConnection()`: it keeps the `sql` of each
/// record.
struct SqlLogger(Arc<Mutex<Vec<String>>>);

impl psr_log::LoggerInterface for SqlLogger {
    fn log(&self, _level: psr_log::LogLevel, _message: &str, context: psr_log::Context) {
        for (key, value) in &context {
            if key == "sql"
                && let psr_log::ContextValue::Value(value) = value
            {
                lock(&self.0).push(string_of(value));
            }
        }
    }
}

/// How many statements start with `INSERT`.
pub fn count_inserts(statements: &Mutex<Vec<String>>) -> usize {
    lock(statements)
        .iter()
        .filter(|sql| sql.starts_with("INSERT"))
        .count()
}

/// `$connection->executeStatement($sql)`.
pub fn execute(driver: &php2rust_doctrine_dbal::Connection, sql: &str) {
    php2rs_rustfony_doctrine_messenger::transport::dbal::run(driver.execute_statement(
        sql,
        &PhpArray::new(),
        &ParameterTypes::new(),
    ))
    .unwrap();
}

/// `$connection->fetchFirstColumn($sql)`, as strings.
pub fn fetch_first_column(driver: &php2rust_doctrine_dbal::Connection, sql: &str) -> Vec<String> {
    php2rs_rustfony_doctrine_messenger::transport::dbal::run(driver.fetch_first_column(
        sql,
        &PhpArray::new(),
        &ParameterTypes::new(),
    ))
    .unwrap()
    .iter()
    .map(string_of)
    .collect()
}

/// `(int) $connection->fetchOne("SELECT COUNT(*) FROM $table")`.
pub fn count_rows(driver: &php2rust_doctrine_dbal::Connection, table: &str) -> usize {
    fetch_first_column(driver, &format!("SELECT COUNT(*) FROM {table}"))[0]
        .parse()
        .unwrap()
}

/// `tearDown()`: drops `queue_table` and closes the connection.
pub fn drop_queue_table(driver: &php2rust_doctrine_dbal::Connection) {
    use php2rs_rustfony_doctrine_messenger::transport::dbal::run;
    use php2rust_doctrine_dbal::schema::AbstractSchemaManager as _;

    let schema_manager = run(driver.create_schema_manager()).unwrap();
    run(schema_manager.drop_table("queue_table")).unwrap();
    driver.close();
}

/// `send('{"message": "Hi"}', ['type' => DummyMessage::class])`, then
/// `get()` gives it back, and a second `get()` gives nothing.
pub fn send_and_get(connection: &dyn ConnectionInterface, next: &dyn ConnectionInterface) {
    connection
        .send(&"{\"message\": \"Hi\"}".into(), &dummy_headers(), 0)
        .unwrap();

    let encoded = connection.get(1).unwrap().unwrap();
    assert_eq!(
        Some(&Value::from("{\"message\": \"Hi\"}")),
        encoded[0].get(&Key::from("body"))
    );
    assert_eq!(
        Some(&dummy_headers()),
        encoded[0].get(&Key::from("headers"))
    );

    assert!(next.get(1).unwrap().is_none());
}

/// A SQLite connection on which another process creates a table just
/// before each `CREATE TABLE` statement.
pub struct ConcurrentSetup(pub Arc<php2rust_doctrine_dbal::Connection>);

impl ConcurrentSetup {
    fn inner(&self) -> &dyn DbalConnection {
        self.0.as_ref()
    }
}

impl DbalConnection for ConcurrentSetup {
    fn get_database_platform(&self) -> Result<SharedPlatform> {
        self.inner().get_database_platform()
    }

    fn get_configuration(&self) -> &Configuration {
        self.inner().get_configuration()
    }

    fn begin_transaction(&self) -> Result<()> {
        self.inner().begin_transaction()
    }

    fn commit(&self) -> Result<()> {
        self.inner().commit()
    }

    fn roll_back(&self) -> Result<()> {
        self.inner().roll_back()
    }

    fn is_transaction_active(&self) -> bool {
        self.inner().is_transaction_active()
    }

    fn is_connected(&self) -> bool {
        self.inner().is_connected()
    }

    fn close(&self) {
        self.inner().close();
    }

    fn execute_query(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Box<dyn DbalResult>> {
        self.inner().execute_query(sql, params, types)
    }

    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<i64> {
        if sql.starts_with("CREATE TABLE") {
            self.inner().execute_statement(sql, params, types)?;
        }
        self.inner().execute_statement(sql, params, types)
    }

    fn fetch_first_column(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Vec<Value>> {
        self.inner().fetch_first_column(sql, params, types)
    }

    fn fetch_one(&self, sql: &str) -> Result<Option<Value>> {
        self.inner().fetch_one(sql)
    }

    fn last_insert_id(&self) -> Result<Value> {
        self.inner().last_insert_id()
    }

    fn insert(&self, table: &str, data: &PhpArray, types: &ParameterTypes) -> Result<i64> {
        self.inner().insert(table, data, types)
    }

    fn delete(&self, table: &str, criteria: &PhpArray) -> Result<i64> {
        self.inner().delete(table, criteria)
    }

    fn create_schema_manager(&self) -> Result<Box<dyn SchemaManagerInterface + '_>> {
        self.inner().create_schema_manager()
    }
}
