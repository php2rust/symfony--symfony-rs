//! What the transport uses of `Doctrine\DBAL\Connection`, its query
//! builder, its results and its schema manager, as traits: upstream's
//! tests replace each of them with a PHPUnit mock, and the transport runs
//! on the Doctrine DBAL port (`php2rust-doctrine-dbal`) through
//! [`DbalConnection`]'s implementation for its `Connection`.
//!
//! The DBAL port's calls finish when they are first polled, so the
//! transport stays synchronous. A DBAL exception goes through messenger as
//! a [`DbalThrowable`]: `instanceof` sees its DBAL classes and interfaces.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::driver::{pgsql, poll_now};
use php2rust_doctrine_dbal::platforms::{AbstractPlatform, SharedPlatform};
use php2rust_doctrine_dbal::query::ConflictResolutionMode;
use php2rust_doctrine_dbal::schema::{
    AbstractSchemaManager, ComparatorConfig, Schema, SchemaConfig, SchemaDiff, Table,
};
use php2rust_doctrine_dbal::{
    Configuration, Connection as DbalPortConnection, ConnectionStandIn, Exception as DbalException,
    ParameterTypes, WrapperParameterType,
};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Result, Throwable, ThrowableInterface};

/// `Doctrine\DBAL\Exception\TableNotFoundException`.
pub const TABLE_NOT_FOUND_EXCEPTION: &str = "Doctrine\\DBAL\\Exception\\TableNotFoundException";

/// `Doctrine\DBAL\Exception\RetryableException`.
pub const RETRYABLE_EXCEPTION: &str = "Doctrine\\DBAL\\Exception\\RetryableException";

/// `Doctrine\DBAL\Exception\TableExistsException`.
pub const TABLE_EXISTS_EXCEPTION: &str = "Doctrine\\DBAL\\Exception\\TableExistsException";

/// `Doctrine\DBAL\Exception\UniqueConstraintViolationException`.
pub const UNIQUE_CONSTRAINT_VIOLATION_EXCEPTION: &str =
    "Doctrine\\DBAL\\Exception\\UniqueConstraintViolationException";

/// `Doctrine\DBAL\Exception\ConnectionLost`.
pub const CONNECTION_LOST: &str = "Doctrine\\DBAL\\Exception\\ConnectionLost";

/// `Doctrine\DBAL\Exception`.
pub const DBAL_EXCEPTION: &str = "Doctrine\\DBAL\\Exception";

/// A DBAL exception thrown through messenger.
#[derive(Debug, Clone)]
pub struct DbalThrowable(pub DbalException);

impl DbalThrowable {
    /// The exception as a messenger [`Throwable`].
    #[must_use]
    pub fn throwable(e: DbalException) -> Throwable {
        Arc::new(Self(e))
    }
}

impl FlattenThrowable for DbalThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        self.0.message().clone()
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.0
            .previous()
            .map(|previous| Box::new(Self(previous.clone())) as Box<dyn FlattenThrowable>)
    }
}

impl ThrowableInterface for DbalThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        self.0.message().clone()
    }

    fn previous(&self) -> Option<Throwable> {
        self.0.previous().cloned().map(Self::throwable)
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.0.is_instance_of(class)
            || Thrown::new(self.0.class(), self.0.message().clone(), 0).is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

/// Runs a call of the DBAL port, which finishes when it is first polled,
/// and converts its exception.
///
/// # Errors
///
/// The DBAL exception, or one saying that the call did not finish.
pub fn run<T, F>(future: F) -> Result<T>
where
    F: Future<Output = std::result::Result<T, DbalException>>,
{
    match poll_now(future) {
        Some(output) => output.map_err(DbalThrowable::throwable),
        None => Err(DbalThrowable::throwable(DbalException::new(
            "Doctrine\\DBAL\\Exception",
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
        ))),
    }
}

/// `$e instanceof $class`.
pub fn is_a(e: &Throwable, class: &str) -> bool {
    e.is_a(class)
}

/// The class names that `$platform instanceof ...` checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    /// `OraclePlatform`.
    Oracle,
    /// `PostgreSQLPlatform`.
    PostgreSql,
    /// `Satag\DoctrineFirebirdDriver\Platforms\FirebirdPlatform`.
    Firebird,
    /// `AbstractMySQLPlatform`.
    MySql,
    /// `SQLitePlatform`.
    Sqlite,
    /// `SQLServerPlatform`.
    SqlServer,
    /// Any other platform.
    Other,
}

impl PlatformKind {
    /// The kind of `platform`, by its class.
    pub fn of(platform: &dyn AbstractPlatform) -> Self {
        let class = platform.class();
        let short = class.rsplit('\\').next().unwrap_or_default();
        if short.starts_with("Oracle") {
            Self::Oracle
        } else if short.starts_with("PostgreSQL") {
            Self::PostgreSql
        } else if short.starts_with("Firebird") {
            Self::Firebird
        } else if short.starts_with("MySQL") || short.starts_with("MariaDB") {
            Self::MySql
        } else if short.starts_with("SQLite") {
            Self::Sqlite
        } else if short.starts_with("SQLServer") {
            Self::SqlServer
        } else {
            Self::Other
        }
    }
}

/// A result of `executeQuery()`.
pub trait DbalResult: Send {
    /// `fetchAllAssociative()`.
    ///
    /// # Errors
    ///
    /// The driver's exception.
    fn fetch_all_associative(&mut self) -> Result<Vec<PhpArray>>;

    /// `fetchAssociative()`: `None` for `false`.
    ///
    /// # Errors
    ///
    /// The driver's exception.
    fn fetch_associative(&mut self) -> Result<Option<PhpArray>>;

    /// `fetchOne()`: `None` for `false`.
    ///
    /// # Errors
    ///
    /// The driver's exception.
    fn fetch_one(&mut self) -> Result<Option<Value>>;
}

/// The rows of a DBAL result, read when the query ran.
#[derive(Debug, Clone, Default)]
pub struct Rows(pub Vec<PhpArray>);

impl DbalResult for Rows {
    fn fetch_all_associative(&mut self) -> Result<Vec<PhpArray>> {
        Ok(std::mem::take(&mut self.0))
    }

    fn fetch_associative(&mut self) -> Result<Option<PhpArray>> {
        Ok(if self.0.is_empty() {
            None
        } else {
            Some(self.0.remove(0))
        })
    }

    fn fetch_one(&mut self) -> Result<Option<Value>> {
        Ok(self
            .fetch_associative()?
            .and_then(|row| row.values().next().cloned()))
    }
}

/// What the transport uses of `Doctrine\DBAL\Query\QueryBuilder`.
pub trait QueryBuilderInterface: Send {
    /// `select(...$expressions)`.
    fn select(&mut self, expressions: &[&str]);
    /// `from($table, $alias)`.
    fn from(&mut self, table: &str, alias: Option<&str>);
    /// `insert($table)`.
    fn insert(&mut self, table: &str);
    /// `update($table)`.
    fn update(&mut self, table: &str);
    /// `set($key, $value)`.
    fn set(&mut self, key: &str, value: &str);
    /// `values($values)`.
    fn values(&mut self, values: &[(&str, &str)]);
    /// `where($predicate)`.
    fn r#where(&mut self, predicate: &str);
    /// `andWhere($predicate)`.
    fn and_where(&mut self, predicate: &str);
    /// `orderBy($sort, $order)`.
    fn order_by(&mut self, sort: &str, order: Option<&str>);
    /// `setMaxResults($maxResults)`.
    fn set_max_results(&mut self, max_results: Option<i64>);
    /// `setParameters($params, $types)`.
    fn set_parameters(&mut self, params: PhpArray, types: ParameterTypes);
    /// `getParameters()`.
    fn get_parameters(&self) -> PhpArray;
    /// `getParameterTypes()`.
    fn get_parameter_types(&self) -> ParameterTypes;
    /// `forUpdate($conflictResolutionMode)`.
    fn for_update(&mut self, mode: ConflictResolutionMode);
    /// `getSQL()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception when the platform cannot build the query.
    fn get_sql(&self) -> Result<String>;
}

/// One call of a [`DbalQueryBuilder`], replayed on DBAL's query builder.
#[derive(Debug, Clone)]
enum Step {
    Select(Vec<String>),
    From(String, Option<String>),
    Insert(String),
    Update(String),
    Set(String, String),
    Values(Vec<(String, String)>),
    Where(String),
    AndWhere(String),
    OrderBy(String, Option<String>),
    MaxResults(Option<i64>),
    ForUpdate(ConflictResolutionMode),
}

/// The platform of a connection as DBAL's query builder asks for it.
struct PlatformStandIn(SharedPlatform);

impl ConnectionStandIn for PlatformStandIn {
    type Platform = dyn AbstractPlatform + Send + Sync;

    fn get_database_platform(&self) -> std::result::Result<&Self::Platform, DbalException> {
        Ok(self.0.as_ref())
    }

    fn quote(&self, _value: &str) -> std::result::Result<String, DbalException> {
        Err(DbalException::new(
            DbalException::UNSUPPORTED,
            "the transport's queries quote nothing",
        ))
    }
}

/// `new QueryBuilder($connection)`: DBAL's query builder on the
/// connection's platform. The calls are kept and run on DBAL's builder
/// when the SQL is asked for.
pub struct DbalQueryBuilder {
    platform: std::result::Result<SharedPlatform, Throwable>,
    steps: Vec<Step>,
    params: PhpArray,
    types: ParameterTypes,
}

impl fmt::Debug for DbalQueryBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DbalQueryBuilder")
            .field("steps", &self.steps)
            .field("params", &self.params)
            .finish_non_exhaustive()
    }
}

impl DbalQueryBuilder {
    /// A query builder on `platform` (or the exception getting it threw,
    /// thrown by [`QueryBuilderInterface::get_sql`]).
    pub fn new(platform: Result<SharedPlatform>) -> Self {
        Self {
            platform,
            steps: Vec::new(),
            params: PhpArray::new(),
            types: ParameterTypes::new(),
        }
    }
}

impl QueryBuilderInterface for DbalQueryBuilder {
    fn select(&mut self, expressions: &[&str]) {
        self.steps.push(Step::Select(
            expressions.iter().map(|e| (*e).to_owned()).collect(),
        ));
    }

    fn from(&mut self, table: &str, alias: Option<&str>) {
        self.steps
            .push(Step::From(table.to_owned(), alias.map(str::to_owned)));
    }

    fn insert(&mut self, table: &str) {
        self.steps.push(Step::Insert(table.to_owned()));
    }

    fn update(&mut self, table: &str) {
        self.steps.push(Step::Update(table.to_owned()));
    }

    fn set(&mut self, key: &str, value: &str) {
        self.steps.push(Step::Set(key.to_owned(), value.to_owned()));
    }

    fn values(&mut self, values: &[(&str, &str)]) {
        self.steps.push(Step::Values(
            values
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        ));
    }

    fn r#where(&mut self, predicate: &str) {
        self.steps.push(Step::Where(predicate.to_owned()));
    }

    fn and_where(&mut self, predicate: &str) {
        self.steps.push(Step::AndWhere(predicate.to_owned()));
    }

    fn order_by(&mut self, sort: &str, order: Option<&str>) {
        self.steps
            .push(Step::OrderBy(sort.to_owned(), order.map(str::to_owned)));
    }

    fn set_max_results(&mut self, max_results: Option<i64>) {
        self.steps.push(Step::MaxResults(max_results));
    }

    fn set_parameters(&mut self, params: PhpArray, types: ParameterTypes) {
        self.params = params;
        self.types = types;
    }

    fn get_parameters(&self) -> PhpArray {
        self.params.clone()
    }

    fn get_parameter_types(&self) -> ParameterTypes {
        self.types.clone()
    }

    fn for_update(&mut self, mode: ConflictResolutionMode) {
        self.steps.push(Step::ForUpdate(mode));
    }

    fn get_sql(&self) -> Result<String> {
        let platform = self.platform.clone()?;
        let stand_in = PlatformStandIn(platform);
        let mut builder = stand_in.create_query_builder();
        for step in &self.steps {
            match step {
                Step::Select(expressions) => {
                    let expressions: Vec<&str> = expressions.iter().map(String::as_str).collect();
                    builder.select(&expressions);
                }
                Step::From(table, alias) => {
                    builder.from(table, alias.as_deref());
                }
                Step::Insert(table) => {
                    builder.insert(table);
                }
                Step::Update(table) => {
                    builder.update(table);
                }
                Step::Set(key, value) => {
                    builder.set(key, value);
                }
                Step::Values(values) => {
                    let values: Vec<(&str, &str)> = values
                        .iter()
                        .map(|(k, v)| (k.as_str(), v.as_str()))
                        .collect();
                    builder.values(&values);
                }
                Step::Where(predicate) => {
                    builder.r#where(predicate.as_str(), []);
                }
                Step::AndWhere(predicate) => {
                    builder.and_where(predicate.as_str(), []);
                }
                Step::OrderBy(sort, order) => {
                    builder.order_by(sort, order.as_deref());
                }
                Step::MaxResults(max) => {
                    builder.set_max_results(*max);
                }
                Step::ForUpdate(mode) => {
                    builder.for_update(*mode);
                }
            }
        }
        builder.get_sql().map_err(DbalThrowable::throwable)
    }
}

/// What the transport uses of a schema manager.
pub trait SchemaManagerInterface {
    /// `createSchemaConfig()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn create_schema_config(&self) -> Result<SchemaConfig>;

    /// `introspectSchema()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn introspect_schema(&self) -> Result<Schema>;

    /// `createComparator((new
    /// ComparatorConfig())->withReportModifiedIndexes(false))->compareSchemas($from,
    /// $to)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn compare_schemas(&self, from: &Schema, to: &Schema) -> Result<SchemaDiff>;

    /// `createTable($table)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn create_table(&self, table: &Table) -> Result<()>;
}

/// What the transport uses of `Doctrine\DBAL\Connection`.
pub trait DbalConnection: Any + Send + Sync {
    /// `getDatabasePlatform()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception when the platform needs the database and it fails.
    fn get_database_platform(&self) -> Result<SharedPlatform>;

    /// `createQueryBuilder()`.
    fn create_query_builder(&self) -> Box<dyn QueryBuilderInterface> {
        Box::new(DbalQueryBuilder::new(self.get_database_platform()))
    }

    /// `getConfiguration()`.
    fn get_configuration(&self) -> &Configuration;

    /// `beginTransaction()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn begin_transaction(&self) -> Result<()>;

    /// `commit()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn commit(&self) -> Result<()>;

    /// `rollBack()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn roll_back(&self) -> Result<()>;

    /// `isTransactionActive()`.
    fn is_transaction_active(&self) -> bool;

    /// `isConnected()`.
    fn is_connected(&self) -> bool;

    /// `close()`.
    fn close(&self);

    /// `executeQuery($sql, $params, $types)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn execute_query(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Box<dyn DbalResult>>;

    /// `executeStatement($sql, $params, $types)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<i64>;

    /// `fetchFirstColumn($sql, $params, $types)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn fetch_first_column(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Vec<Value>>;

    /// `fetchOne($sql)`: `None` for `false`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn fetch_one(&self, sql: &str) -> Result<Option<Value>>;

    /// `lastInsertId()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn last_insert_id(&self) -> Result<Value>;

    /// `insert($table, $data, $types)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn insert(&self, table: &str, data: &PhpArray, types: &ParameterTypes) -> Result<i64>;

    /// `delete($table, $criteria)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn delete(&self, table: &str, criteria: &PhpArray) -> Result<i64>;

    /// `createSchemaManager()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn create_schema_manager(&self) -> Result<Box<dyn SchemaManagerInterface + '_>>;

    /// `getNativeConnection()`'s `getNotify(PDO::FETCH_ASSOC, $timeoutMs)`
    /// (PostgreSQL): the next notification, or `None`.
    ///
    /// # Errors
    ///
    /// DBAL's exception, or the driver's when it has no notifications.
    fn get_notify(&self, _timeout_ms: i64) -> Result<Option<PhpArray>> {
        Err(DbalThrowable::throwable(DbalException::new(
            DbalException::UNSUPPORTED,
            "the driver connection has no notifications",
        )))
    }

    /// Whether [`Self::get_notify`] works: the PHP drivers of PostgreSQL
    /// always have it; of the DBAL port's drivers, the pgsql driver has it
    /// (`pg_get_notify()`), the `pdo_pgsql` driver has not.
    fn supports_notify(&self) -> bool {
        false
    }
}

/// The schema manager of the DBAL port's connection.
struct PortSchemaManager<'c> {
    manager: php2rust_doctrine_dbal::schema::SchemaManager<'c>,
}

impl SchemaManagerInterface for PortSchemaManager<'_> {
    fn create_schema_config(&self) -> Result<SchemaConfig> {
        run(self.manager.create_schema_config())
    }

    fn introspect_schema(&self) -> Result<Schema> {
        run(self.manager.introspect_schema())
    }

    fn compare_schemas(&self, from: &Schema, to: &Schema) -> Result<SchemaDiff> {
        let comparator = run(self.manager.create_comparator_with(
            ComparatorConfig::default().with_report_modified_indexes(false),
        ))?;
        comparator
            .compare_schemas(from, to)
            .map_err(DbalThrowable::throwable)
    }

    fn create_table(&self, table: &Table) -> Result<()> {
        run(self.manager.create_table(table))
    }
}

impl DbalConnection for DbalPortConnection {
    fn get_database_platform(&self) -> Result<SharedPlatform> {
        run(self.get_shared_database_platform())
    }

    fn get_configuration(&self) -> &Configuration {
        Self::get_configuration(self)
    }

    fn begin_transaction(&self) -> Result<()> {
        run(Self::begin_transaction(self))
    }

    fn commit(&self) -> Result<()> {
        run(Self::commit(self))
    }

    fn roll_back(&self) -> Result<()> {
        run(Self::roll_back(self))
    }

    fn is_transaction_active(&self) -> bool {
        Self::is_transaction_active(self)
    }

    fn is_connected(&self) -> bool {
        Self::is_connected(self)
    }

    fn close(&self) {
        Self::close(self);
    }

    fn execute_query(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Box<dyn DbalResult>> {
        let mut result = run(Self::execute_query(self, sql, params, types))?;
        let rows = result
            .fetch_all_associative()
            .map_err(DbalThrowable::throwable)?;
        Ok(Box::new(Rows(rows)))
    }

    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<i64> {
        run(Self::execute_statement(self, sql, params, types))
    }

    fn fetch_first_column(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Vec<Value>> {
        run(Self::fetch_first_column(self, sql, params, types))
    }

    fn fetch_one(&self, sql: &str) -> Result<Option<Value>> {
        run(Self::fetch_one(
            self,
            sql,
            &PhpArray::new(),
            &ParameterTypes::new(),
        ))
    }

    fn last_insert_id(&self) -> Result<Value> {
        run(Self::last_insert_id(self))
    }

    fn insert(&self, table: &str, data: &PhpArray, types: &ParameterTypes) -> Result<i64> {
        run(Self::insert(self, table, data, types))
    }

    fn delete(&self, table: &str, criteria: &PhpArray) -> Result<i64> {
        run(Self::delete(self, table, criteria, &ParameterTypes::new()))
    }

    fn create_schema_manager(&self) -> Result<Box<dyn SchemaManagerInterface + '_>> {
        let manager = run(Self::create_schema_manager(self))?;
        Ok(Box::new(PortSchemaManager { manager }))
    }

    /// `getPgSqlNotification()` on the native connection of the pgsql
    /// driver.
    fn get_notify(&self, timeout_ms: i64) -> Result<Option<PhpArray>> {
        let native = run(self.get_native_connection())?;
        let Ok(native) = native.downcast::<std::sync::Mutex<pgsql::PgSql>>() else {
            return Err(DbalThrowable::throwable(DbalException::new(
                DbalException::UNSUPPORTED,
                "the driver connection has no notifications",
            )));
        };
        super::postgre_sql_connection::get_pg_sql_notification(&native, timeout_ms)
    }

    /// `$nativeConnection instanceof \PgSql\Connection`.
    fn supports_notify(&self) -> bool {
        run(self.get_native_connection()).is_ok_and(|native| pgsql::is_pgsql(&native))
    }
}

/// `$types` of one parameter by its position.
pub fn types(types: &[&str]) -> ParameterTypes {
    types
        .iter()
        .enumerate()
        .map(|(i, t)| {
            (
                Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                WrapperParameterType::from(*t),
            )
        })
        .collect()
}

/// The [`Any`] of a connection, for `$forConnection !==
/// $this->driverConnection`.
pub fn same_connection(a: &dyn DbalConnection, b: &dyn DbalConnection) -> bool {
    std::ptr::addr_eq(
        std::ptr::from_ref::<dyn DbalConnection>(a),
        std::ptr::from_ref::<dyn DbalConnection>(b),
    )
}
