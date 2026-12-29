//! Port of Symfony\Component\Cache\Adapter\PdoAdapter.php (feature `pdo`):
//! an [`AbstractAdapter`] over a table of a PDO database, one row per item
//! (id, marshalled data, lifetime, time of the save).
//!
//! PHP's `\PDO` is the driver-level connection of the Doctrine DBAL port
//! (`php2rust-doctrine-dbal`), which gives what `pdo_sqlite` gives in
//! PHP; its calls finish when they are first polled, so the pool stays
//! synchronous. `sqlite:`, `mysql:` and `pgsql:` DSNs connect: PHP without
//! the other PDO drivers throws the same `PDOException` "could not find
//! driver". The connection of another driver can be given open, and the
//! SQL of every driver is ported. Errors of the database are [`PdoException`]s with
//! PDO's message. `PDO::inTransaction()` is taken as `false`: a
//! driver-level connection does not say it.
//!
//! [`Pdo`] is also the storage of the items of a
//! [`PdoTagAwareAdapter`](crate::pdo_tag_aware_adapter::PdoTagAwareAdapter)
//! (`PdoTrait`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/PdoAdapter.php Traits/PdoTrait.php

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::ParameterType;
use php2rust_doctrine_dbal::driver::{
    Connection as DriverConnection, Statement as DriverStatement, poll_now,
};
use psr_cache::Throwable;

use crate::PruneableInterface;
use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::exception::Exception;
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface, PhpException};
use crate::value_wrapper::Packed;

/// `PdoAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\PdoAdapter";

/// `DoctrineDbalAdapter::class`, for the message about DBAL URLs.
const DOCTRINE_DBAL_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\DoctrineDbalAdapter";

/// `self::MAX_KEY_LENGTH` of `AbstractAdapterTrait`.
const MAX_KEY_LENGTH: usize = 255;

/// `PdoAdapter`: an [`AbstractAdapter`] over a PDO table.
pub type PdoAdapter = AbstractAdapter<Pdo>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs a call of the DBAL driver, which finishes when it is first polled.
fn now<F: Future>(future: F) -> Result<F::Output, Throwable> {
    match poll_now(future) {
        Some(output) => Ok(output),
        None => Err(pdo_error(
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
        )),
    }
}

/// PHP's `\PDOException`: its message and what its `errorInfo` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdoException {
    /// `getMessage()`.
    pub message: String,
    /// `$errorInfo[0]`, when the driver gave one.
    pub sql_state: Option<String>,
    /// `$errorInfo[1]`: the error code of the driver.
    pub code: i64,
}

impl std::fmt::Display for PdoException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PdoException {}

/// A `PDOException` with a message.
fn pdo_error(message: impl Into<String>) -> Throwable {
    Arc::new(PdoException {
        message: message.into(),
        sql_state: None,
        code: 0,
    })
}

/// The `PDOException` of a DBAL driver error.
fn pdo_exception(e: &php2rust_doctrine_dbal::Exception) -> Throwable {
    Arc::new(PdoException {
        message: String::from_utf8_lossy(e.message().as_bytes()).into_owned(),
        sql_state: e.sql_state().map(str::to_owned),
        code: e.code(),
    })
}

/// Whether an error is a `PDOException` (`catch (\PDOException)`).
pub(crate) fn is_pdo_exception(e: &Throwable) -> bool {
    e.downcast_ref::<PdoException>().is_some()
}

/// PHP's `\PDO`: a connection to the database and its driver's name.
#[derive(Clone)]
pub struct PdoConnection {
    connection: Arc<dyn DriverConnection>,
    driver: &'static str,
}

impl std::fmt::Debug for PdoConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PDO")
            .field("driver", &self.driver)
            .finish_non_exhaustive()
    }
}

/// A row of a query: its columns by position.
pub type Row = Vec<Value>;

/// The values bound to a statement: by name (`:name`) or position (1, 2,
/// ...).
pub type Params = Vec<(Key, Value, ParameterType)>;

/// A `\PDOStatement`, which can run more than once.
pub(crate) struct PdoStatement(Box<dyn DriverStatement>);

/// What a statement gave: its rows and `rowCount()`.
struct Executed {
    rows: Vec<Row>,
    row_count: i64,
}

impl PdoStatement {
    /// `bindValue($param, $value, $type)` for each value.
    pub(crate) fn bind(&mut self, params: &[(Key, Value, ParameterType)]) -> Result<(), Throwable> {
        for (key, value, r#type) in params {
            self.0
                .bind_value(key, value.clone(), *r#type)
                .map_err(|e| pdo_exception(&e))?;
        }
        Ok(())
    }

    /// `execute()`, then `fetchAll(PDO::FETCH_NUM)`.
    fn execute(&mut self) -> Result<Executed, Throwable> {
        let mut result = now(self.0.execute())?.map_err(|e| pdo_exception(&e))?;
        let rows = result.fetch_all_numeric().map_err(|e| pdo_exception(&e))?;
        Ok(Executed {
            rows: rows
                .into_iter()
                .map(|row| row.values().cloned().collect())
                .collect(),
            row_count: result.row_count().map_err(|e| pdo_exception(&e))?,
        })
    }

    /// `execute()` of a statement without a result.
    pub(crate) fn run(&mut self) -> Result<(), Throwable> {
        self.execute().map(|_| ())
    }
}

impl PdoConnection {
    /// `new \PDO($dsn)` with `PDO::ERRMODE_EXCEPTION`.
    ///
    /// # Errors
    ///
    /// PHP's `PDOException`: "could not find driver" for a DSN that is not
    /// `sqlite:`, `mysql:` or `pgsql:`, "invalid data source name" without
    /// a `:`, or the error of opening the database.
    pub fn new(dsn: &str) -> Result<Self, Throwable> {
        Self::connect(symfony_php_pdo::Pdo::new(dsn, None, None))
    }

    /// `new \PDO($dsn, $username, $password, $options)` with the options of
    /// a pool.
    fn with_options(dsn: &str, options: &Options) -> Result<Self, Throwable> {
        Self::connect(symfony_php_pdo::Pdo::with_options(
            dsn,
            options.username.as_deref(),
            options.password.as_deref(),
            &options.attributes,
        ))
    }

    fn connect(pdo: symfony_php_pdo::PdoResult<symfony_php_pdo::Pdo>) -> Result<Self, Throwable> {
        let pdo = pdo.map_err(|e| -> Throwable {
            Arc::new(PdoException {
                message: e.message,
                sql_state: e.sql_state,
                code: e.code,
            })
        })?;
        Ok(Self {
            connection: Arc::clone(pdo.connection()),
            driver: pdo.driver(),
        })
    }

    /// A `\PDO` over an open connection, with the driver name that its
    /// `getAttribute(PDO::ATTR_DRIVER_NAME)` gives.
    pub fn from_connection(connection: Arc<dyn DriverConnection>, driver: &'static str) -> Self {
        Self { connection, driver }
    }

    /// `\WeakReference::create($pdo)`: gives the connection until its last
    /// holder drops it, which closes it.
    pub fn downgrade(&self) -> Weak<dyn DriverConnection> {
        Arc::downgrade(&self.connection)
    }

    /// `getAttribute(PDO::ATTR_DRIVER_NAME)`.
    pub const fn driver_name(&self) -> &'static str {
        self.driver
    }

    /// `exec($sql)`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    pub fn exec(&self, sql: &str) -> Result<i64, Throwable> {
        now(self.connection.exec(sql))?.map_err(|e| pdo_exception(&e))
    }

    /// `prepare($sql)`, the values bound by name (`:name`) or position
    /// (1, 2, ...), then `execute()` and `fetchAll(PDO::FETCH_NUM)`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database, also when preparing.
    pub fn execute(
        &self,
        sql: &str,
        params: &[(Key, Value, ParameterType)],
    ) -> Result<Vec<Row>, Throwable> {
        let mut statement = self.prepare(sql)?;
        statement.bind(params)?;
        Ok(statement.execute()?.rows)
    }

    /// `prepare($sql)`.
    pub(crate) fn prepare(&self, sql: &str) -> Result<PdoStatement, Throwable> {
        now(self.connection.prepare(sql))?
            .map(PdoStatement)
            .map_err(|e| pdo_exception(&e))
    }

    /// `getAttribute(PDO::ATTR_SERVER_VERSION)`.
    fn server_version(&self) -> Result<String, Throwable> {
        now(self.connection.get_server_version())?.map_err(|e| pdo_exception(&e))
    }
}

/// The names of the table and its columns (`db_table`, `db_*_col`), and
/// what a DSN connects with.
#[derive(Clone)]
pub struct Options {
    pub table: String,
    pub id_col: String,
    pub data_col: String,
    pub lifetime_col: String,
    pub time_col: String,
    /// `db_username`.
    pub username: Option<String>,
    /// `db_password`.
    pub password: Option<String>,
    /// `db_connection_options`: the attributes of the `\PDO`.
    pub attributes: PhpArray,
}

impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options")
            .field("table", &self.table)
            .field("id_col", &self.id_col)
            .field("data_col", &self.data_col)
            .field("lifetime_col", &self.lifetime_col)
            .field("time_col", &self.time_col)
            .finish_non_exhaustive()
    }
}

impl Options {
    /// The `db_*` options of the constructor.
    pub fn from_array(options: &PhpArray) -> Self {
        let given = |name: &str| {
            options
                .get(&Key::from(name))
                .filter(|value| !value.is_null())
        };
        let text = |name: &str| {
            let value = given(name).and_then(Value::to_php_string);
            value.map(|value| value.to_string_lossy().into_owned())
        };
        let mut out = Self {
            username: text("db_username"),
            password: text("db_password"),
            ..Self::default()
        };
        if let Some(Value::Array(attributes)) = given("db_connection_options") {
            out.attributes = attributes.clone();
        }
        for (name, field) in [
            ("db_table", &mut out.table),
            ("db_id_col", &mut out.id_col),
            ("db_data_col", &mut out.data_col),
            ("db_lifetime_col", &mut out.lifetime_col),
            ("db_time_col", &mut out.time_col),
        ] {
            if let Some(value) = text(name) {
                *field = value;
            }
        }
        out
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            table: "cache_items".to_owned(),
            id_col: "item_id".to_owned(),
            data_col: "item_data".to_owned(),
            lifetime_col: "item_lifetime".to_owned(),
            time_col: "item_time".to_owned(),
            username: None,
            password: None,
            attributes: PhpArray::new(),
        }
    }
}

/// The storage of a [`PdoAdapter`].
pub struct Pdo {
    /// `__CLASS__`.
    class: &'static str,
    /// `$this->dsn`, to connect on first use.
    dsn: Option<String>,
    /// `$this->conn`.
    conn: Mutex<Option<PdoConnection>>,
    options: Options,
    /// `$this->namespace`.
    namespace: Vec<u8>,
    marshaller: Arc<dyn MarshallerInterface>,
}

impl std::fmt::Debug for Pdo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pdo")
            .field("class", &self.class)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// `new PdoAdapter($connOrDsn, ...)`: a connection or a DSN.
#[derive(Debug, Clone)]
pub enum ConnOrDsn {
    Pdo(PdoConnection),
    Dsn(String),
}

/// `PdoAdapter::createConnection($dsn, $options)`: the DSN itself when
/// `lazy` (the default), else a connection.
///
/// # Errors
///
/// The `PDOException` of connecting.
pub fn create_connection(dsn: &str, lazy: bool) -> Result<ConnOrDsn, Throwable> {
    if lazy {
        return Ok(ConnOrDsn::Dsn(dsn.to_owned()));
    }
    Ok(ConnOrDsn::Pdo(PdoConnection::new(dsn)?))
}

impl AbstractAdapter<Pdo> {
    /// `new PdoAdapter($connOrDsn, $namespace, $defaultLifetime, $options,
    /// $marshaller)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a DBAL URL or a namespace
    /// with a character other than `[-+.A-Za-z0-9]`.
    pub fn create(
        conn_or_dsn: ConnOrDsn,
        namespace: &[u8],
        default_lifetime: i64,
        options: Options,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let backend = Pdo::init(CLASS, conn_or_dsn, namespace, options, marshaller)?;
        Self::new(backend, namespace, default_lifetime)
    }

    /// `getConnection()`: connects on first use.
    ///
    /// # Errors
    ///
    /// The `PDOException` of connecting.
    pub fn get_connection(&self) -> Result<PdoConnection, Throwable> {
        self.backend().get_connection()
    }

    /// `createTable()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` when the table exists, upstream's
    /// `DomainException` for a driver it has no SQL for.
    pub fn create_table(&self) -> Result<(), Throwable> {
        self.backend().create_items_table()
    }
}

impl Pdo {
    /// `init($connOrDsn, $namespace, ..., $options, $marshaller)` of the
    /// pool of class `class`, without its parent's constructor.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a DBAL URL or a namespace
    /// with a character other than `[-+.A-Za-z0-9]`.
    pub(crate) fn init(
        class: &'static str,
        conn_or_dsn: ConnOrDsn,
        namespace: &[u8],
        options: Options,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        if let ConnOrDsn::Dsn(dsn) = &conn_or_dsn
            && dsn.contains("://")
        {
            return Err(Exception::invalid_argument(format!(
                "Usage of Doctrine DBAL URL with \"{class}\" is not supported. Use a PDO DSN or \"{DOCTRINE_DBAL_ADAPTER}\" instead."
            )));
        }
        if let Some(&c) = namespace
            .iter()
            .find(|&&c| !(c.is_ascii_alphanumeric() || b"-+.".contains(&c)))
        {
            return Err(Exception::invalid_argument(format!(
                "Namespace contains \"{}\" but only characters in [-+.A-Za-z0-9] are allowed.",
                String::from_utf8_lossy(&[c])
            )));
        }
        let (dsn, conn) = match conn_or_dsn {
            ConnOrDsn::Pdo(conn) => (None, Some(conn)),
            ConnOrDsn::Dsn(dsn) => (Some(dsn), None),
        };
        Ok(Self {
            class,
            dsn,
            conn: Mutex::new(conn),
            options,
            namespace: namespace.to_vec(),
            marshaller: marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default())),
        })
    }

    /// `getConnection()`: connects on first use.
    ///
    /// # Errors
    ///
    /// The `PDOException` of connecting.
    pub fn get_connection(&self) -> Result<PdoConnection, Throwable> {
        let mut conn = lock(&self.conn);
        if let Some(conn) = conn.as_ref() {
            return Ok(conn.clone());
        }
        let new =
            PdoConnection::with_options(self.dsn.as_deref().unwrap_or_default(), &self.options)?;
        *conn = Some(new.clone());
        Ok(new)
    }

    /// `getDriver()`.
    pub(crate) fn get_driver(&self) -> Result<&'static str, Throwable> {
        Ok(self.get_connection()?.driver_name())
    }

    /// `version_compare($this->getServerVersion(), $version, '>=')`.
    pub(crate) fn server_is_at_least(&self, version: &str) -> Result<bool, Throwable> {
        let server = self.get_connection()?.server_version()?;
        Ok(php2rs_compatibility_tools::value::version::version_compare(
            server.as_bytes(),
            version.as_bytes(),
        ) >= 0)
    }

    /// The names of the table and its columns.
    pub(crate) const fn options(&self) -> &Options {
        &self.options
    }

    /// `compareLifetime($operator, $now)`: subtracting avoids overflowing 32-bit
    /// integer columns, but MySQL fails when an unsigned subtraction is
    /// negative.
    fn compare_lifetime(&self, operator: &str, now: &str) -> Result<String, Throwable> {
        let Options {
            lifetime_col,
            time_col,
            ..
        } = &self.options;
        Ok(if self.get_driver()? == "mysql" {
            format!("{lifetime_col} + {time_col} {operator} {now}")
        } else {
            format!("{lifetime_col} {operator} {now} - {time_col}")
        })
    }

    /// `createItemsTable()`.
    pub(crate) fn create_items_table(&self) -> Result<(), Throwable> {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = &self.options;
        let sql = match self.get_driver()? {
            // We use varbinary for the ID column because it prevents
            // unwanted conversions
            "mysql" => format!(
                "CREATE TABLE {table} ({id_col} VARBINARY(255) NOT NULL PRIMARY KEY, {data_col} MEDIUMBLOB NOT NULL, {lifetime_col} INTEGER UNSIGNED, {time_col} INTEGER UNSIGNED NOT NULL) ENGINE = InnoDB"
            ),
            "sqlite" => format!(
                "CREATE TABLE {table} ({id_col} TEXT NOT NULL PRIMARY KEY, {data_col} BLOB NOT NULL, {lifetime_col} INTEGER, {time_col} INTEGER NOT NULL)"
            ),
            "pgsql" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR(255) NOT NULL PRIMARY KEY, {data_col} BYTEA NOT NULL, {lifetime_col} INTEGER, {time_col} INTEGER NOT NULL)"
            ),
            "oci" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR2(255) NOT NULL PRIMARY KEY, {data_col} BLOB NOT NULL, {lifetime_col} INTEGER, {time_col} INTEGER NOT NULL)"
            ),
            "sqlsrv" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR(255) NOT NULL PRIMARY KEY, {data_col} VARBINARY(MAX) NOT NULL, {lifetime_col} INTEGER, {time_col} INTEGER NOT NULL)"
            ),
            driver => {
                return Err(PhpException::thrown(
                    "DomainException",
                    format!(
                        "Creating the cache table is currently not implemented for PDO driver \"{driver}\"."
                    ),
                ));
            }
        };
        self.get_connection()?.exec(&sql)?;
        Ok(())
    }

    /// `isTableMissing($exception)`.
    pub(crate) fn is_table_missing(&self, e: &Throwable) -> bool {
        let Some(e) = e.downcast_ref::<PdoException>() else {
            return false;
        };
        match self.get_driver() {
            Ok("pgsql") => e.sql_state.as_deref() == Some("42P01"),
            Ok("sqlite") => e.message.contains("no such table:"),
            Ok("oci") => e.code == 942,
            Ok("sqlsrv") => e.code == 208,
            Ok("mysql") => e.code == 1146,
            _ => false,
        }
    }

    /// `prepareStatementWithFallback($query, $createTable)`.
    pub(crate) fn prepare_with_fallback(
        &self,
        query: &str,
        create_table: &dyn Fn() -> Result<(), Throwable>,
    ) -> Result<PdoStatement, Throwable> {
        let conn = self.get_connection()?;
        conn.prepare(query).or_else(|e| {
            if self.is_table_missing(&e) {
                create_table()?;
            }
            conn.prepare(query)
        })
    }

    /// `executeStatementWithFallback($statement, $createTable)`, and the
    /// statement's `rowCount()`.
    pub(crate) fn execute_with_fallback(
        &self,
        statement: &mut PdoStatement,
        create_table: &dyn Fn() -> Result<(), Throwable>,
    ) -> Result<i64, Throwable> {
        let executed = statement.execute().or_else(|e| {
            if self.is_table_missing(&e) {
                create_table()?;
            }
            statement.execute()
        })?;
        Ok(executed.row_count)
    }

    /// `?,?,...` for `count` values.
    pub(crate) fn placeholders(count: usize) -> String {
        vec!["?"; count].join(",")
    }

    pub(crate) fn positional(values: impl IntoIterator<Item = Value>, from: i64) -> Params {
        values
            .into_iter()
            .zip(from..)
            .map(|(value, i)| (Key::Int(i), value, ParameterType::String))
            .collect()
    }

    pub(crate) fn id_value(id: &[u8]) -> Value {
        Value::String(PhpString::from(id.to_vec()))
    }

    /// The statement of `doSave()` that inserts an item or updates it, or
    /// `None` when the driver has none: an `UPDATE`, then an `INSERT`.
    fn upsert_sql(&self, driver: &str, insert_sql: &str) -> Result<Option<String>, Throwable> {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = &self.options;
        let merge = format!(
            "WHEN NOT MATCHED THEN INSERT ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (?, ?, ?, ?) \
             WHEN MATCHED THEN UPDATE SET {data_col} = ?, {lifetime_col} = ?, {time_col} = ?"
        );
        Ok(match driver {
            "mysql" => Some(format!(
                "{insert_sql} ON DUPLICATE KEY UPDATE {data_col} = VALUES({data_col}), {lifetime_col} = VALUES({lifetime_col}), {time_col} = VALUES({time_col})"
            )),
            // DUAL is Oracle specific dummy table
            "oci" => Some(format!(
                "MERGE INTO {table} USING DUAL ON ({id_col} = ?) {merge}"
            )),
            // MERGE is only available since SQL Server 2008 and must be
            // terminated by semicolon. It also requires HOLDLOCK
            "sqlsrv" if self.server_is_at_least("10")? => Some(format!(
                "MERGE INTO {table} WITH (HOLDLOCK) USING (SELECT 1 AS dummy) AS src ON ({id_col} = ?) {merge};"
            )),
            "sqlite" => Some(format!("INSERT OR REPLACE{}", &insert_sql[6..])),
            "pgsql" if self.server_is_at_least("9.5")? => Some(format!(
                "{insert_sql} ON CONFLICT ({id_col}) DO UPDATE SET ({data_col}, {lifetime_col}, {time_col}) = (EXCLUDED.{data_col}, EXCLUDED.{lifetime_col}, EXCLUDED.{time_col})"
            )),
            _ => None,
        })
    }

    /// `doSave($values, $lifetime)`: the ids that failed.
    pub(crate) fn save_items(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let (values, failed) = self.marshaller.marshall(values)?;
        if values.is_empty() {
            return Ok(failed);
        }

        let conn = self.get_connection()?;
        let driver = self.get_driver()?;
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = &self.options;
        let insert_sql = format!(
            "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, :data, :lifetime, :time)"
        );
        let upsert_sql = self.upsert_sql(driver, &insert_sql)?;
        let has_upsert = upsert_sql.is_some();
        let sql = upsert_sql.unwrap_or_else(|| {
            format!(
                "UPDATE {table} SET {data_col} = :data, {lifetime_col} = :lifetime, {time_col} = :time WHERE {id_col} = :id"
            )
        });

        let now = (
            Value::Int(php2rs_compatibility_tools::value::clock::time()),
            ParameterType::Integer,
        );
        let lifetime = if lifetime == 0 {
            Value::Null
        } else {
            Value::Int(lifetime)
        };
        let lifetime = (lifetime, ParameterType::Integer);
        let create_table = || self.create_items_table();
        let mut statement = self.prepare_with_fallback(&sql, &create_table)?;
        let mut insert_statement = if has_upsert {
            None
        } else {
            Some(conn.prepare(&insert_sql)?)
        };

        for (id, data) in values {
            let id = (Self::id_value(&id), ParameterType::String);
            let data = (
                Value::String(PhpString::from(marshaller::php_bytes(data.as_bytes()))),
                ParameterType::LargeObject,
            );
            let params: Params = if has_upsert && matches!(driver, "sqlsrv" | "oci") {
                [&id, &id, &data, &lifetime, &now, &data, &lifetime, &now]
                    .into_iter()
                    .zip(1..)
                    .map(|((value, r#type), i)| (Key::Int(i), value.clone(), *r#type))
                    .collect()
            } else {
                [
                    (":id", &id),
                    (":data", &data),
                    (":lifetime", &lifetime),
                    (":time", &now),
                ]
                .into_iter()
                .map(|(name, (value, r#type))| (Key::from(name), value.clone(), *r#type))
                .collect()
            };
            statement.bind(&params)?;
            let updated = self.execute_with_fallback(&mut statement, &create_table)?;

            if updated == 0
                && let Some(insert) = &mut insert_statement
            {
                insert.bind(&params)?;
                // A concurrent write won, let it be
                let _ = insert.run();
            }
        }

        Ok(failed)
    }
}

impl Backend for Pdo {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(MAX_KEY_LENGTH)
    }

    fn encode_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
        if self.get_driver()? == "pgsql"
            && (key.contains(&0) || key.contains(&b'%') || std::str::from_utf8(key).is_err())
        {
            return Ok(Some(php2rs_compatibility_tools::value::url::rawurlencode(
                key,
            )));
        }
        Ok(None)
    }

    fn close_on_shutdown(&self) {
        if self.dsn.is_some() {
            *lock(&self.conn) = None;
        }
    }

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let connection = self.get_connection()?;
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            ..
        } = &self.options;
        let now = php2rs_compatibility_tools::value::clock::time();
        let mut expired = Vec::new();

        let sql = format!(
            "SELECT {id_col}, CASE WHEN {lifetime_col} IS NULL OR {} THEN {data_col} ELSE NULL END FROM {table} WHERE {id_col} IN ({})",
            self.compare_lifetime(">", "?")?,
            Self::placeholders(ids.len())
        );
        let mut params = vec![(Key::Int(1), Value::Int(now), ParameterType::Integer)];
        params.extend(Self::positional(ids.iter().map(|id| Self::id_value(id)), 2));
        let rows = connection.execute(&sql, &params)?;

        let mut values = Vec::new();
        for row in rows {
            let id = row
                .first()
                .and_then(Value::to_php_string)
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
            match row.get(1) {
                None | Some(Value::Null) => expired.push(id),
                Some(data) => {
                    let data = data.to_php_string().unwrap_or_default();
                    let value = self
                        .marshaller
                        .unmarshall(&marshaller::from_php_bytes(data.as_bytes()))?;
                    let packed = marshaller::unpack(value).ok_or_else(|| {
                        PhpException::thrown("DomainException", "Failed to unserialize values.")
                    })?;
                    values.push((id, packed));
                }
            }
        }

        if !expired.is_empty() {
            let sql = format!(
                "DELETE FROM {table} WHERE {} AND {id_col} IN ({})",
                self.compare_lifetime("<=", "?")?,
                Self::placeholders(expired.len())
            );
            let mut params = vec![(Key::Int(1), Value::Int(now), ParameterType::Integer)];
            params.extend(Self::positional(
                expired.iter().map(|id| Self::id_value(id)),
                2,
            ));
            connection.execute(&sql, &params)?;
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        let Options {
            table,
            id_col,
            lifetime_col,
            ..
        } = &self.options;
        let sql = format!(
            "SELECT 1 FROM {table} WHERE {id_col} = :id AND ({lifetime_col} IS NULL OR {})",
            self.compare_lifetime(">", ":time")?
        );
        let rows = self.get_connection()?.execute(
            &sql,
            &[
                (Key::from(":id"), Self::id_value(id), ParameterType::String),
                (
                    Key::from(":time"),
                    Value::Int(php2rs_compatibility_tools::value::clock::time()),
                    ParameterType::Integer,
                ),
            ],
        )?;
        Ok(rows
            .first()
            .and_then(|row| row.first())
            .is_some_and(Value::is_truthy))
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        let conn = self.get_connection()?;
        let Options { table, id_col, .. } = &self.options;
        if namespace.is_empty() {
            let sql = if conn.driver_name() == "sqlite" {
                format!("DELETE FROM {table}")
            } else {
                format!("TRUNCATE TABLE {table}")
            };
            let _ = conn.exec(&sql);
        } else {
            // SQL Server also treats [ as a wildcard, while Oracle rejects
            // an escape character followed by it
            let special: &[u8] = if conn.driver_name() == "sqlsrv" {
                b"!%_["
            } else {
                b"!%_"
            };
            let mut escaped = Vec::with_capacity(namespace.len() + 1);
            for &c in namespace {
                if special.contains(&c) {
                    escaped.push(b'!');
                }
                escaped.push(c);
            }
            escaped.push(b'%');
            let sql = format!("DELETE FROM {table} WHERE {id_col} LIKE ? ESCAPE '!'");
            let _ = conn.execute(&sql, &Self::positional([Self::id_value(&escaped)], 1));
        }
        Ok(true)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let Options { table, id_col, .. } = &self.options;
        let sql = format!(
            "DELETE FROM {table} WHERE {id_col} IN ({})",
            Self::placeholders(ids.len())
        );
        if let Ok(conn) = self.get_connection() {
            let _ = conn.execute(
                &sql,
                &Self::positional(ids.iter().map(|id| Self::id_value(id)), 1),
            );
        }
        Ok(true)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        Ok(self.save_items(&values, lifetime)?.is_empty())
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn duplicate(&self) -> Self {
        Self {
            class: self.class,
            dsn: self.dsn.clone(),
            conn: Mutex::new(lock(&self.conn).clone()),
            options: self.options.clone(),
            namespace: self.namespace.clone(),
            marshaller: Arc::clone(&self.marshaller),
        }
    }
}

impl PruneableInterface for Pdo {
    /// `prune()`: deletes the expired rows of the namespace.
    fn prune(&self) -> bool {
        let Options { table, id_col, .. } = &self.options;
        let Ok(expired) = self.compare_lifetime("<=", ":time") else {
            return true;
        };
        let mut delete_sql = format!("DELETE FROM {table} WHERE {expired}");
        if !self.namespace.is_empty() {
            delete_sql.push_str(" AND ");
            delete_sql.push_str(id_col);
            delete_sql.push_str(" LIKE :namespace");
        }
        let Ok(connection) = self.get_connection() else {
            return true;
        };
        let mut params = vec![(
            Key::from(":time"),
            Value::Int(php2rs_compatibility_tools::value::clock::time()),
            ParameterType::Integer,
        )];
        if !self.namespace.is_empty() {
            let mut namespace = self.namespace.clone();
            namespace.push(b'%');
            params.push((
                Key::from(":namespace"),
                Self::id_value(&namespace),
                ParameterType::String,
            ));
        }
        // execute() is true when it runs; a PDOException is caught
        let _ = connection.execute(&delete_sql, &params);
        true
    }
}
