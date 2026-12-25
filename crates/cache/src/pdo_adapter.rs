//! Port of Symfony\Component\Cache\Adapter\PdoAdapter.php (feature `pdo`):
//! an [`AbstractAdapter`] over a table of a PDO database, one row per item
//! (id, marshalled data, lifetime, time of the save).
//!
//! PHP's `\PDO` is the driver-level connection of the Doctrine DBAL port
//! (`php2rust-doctrine-dbal`), which gives what `pdo_sqlite` gives in
//! PHP; its calls finish when they are first polled, so the pool stays
//! synchronous. Only `sqlite:` DSNs connect: PHP without the other PDO
//! drivers throws the same `PDOException` "could not find driver".
//! `createTable()` keeps the SQL of every driver; `doSave()` has only
//! SQLite's `INSERT OR REPLACE`. Errors of the
//! database are `PDOException`s with PDO's message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/PdoAdapter.php

use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use php_value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::ParameterType;
use php2rust_doctrine_dbal::driver::{Connection as DriverConnection, Driver as _};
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
    match pin!(future)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => Ok(output),
        Poll::Pending => Err(pdo_error("the PDO driver did not answer at once")),
    }
}

/// A `PDOException` with a message.
fn pdo_error(message: impl Into<String>) -> Throwable {
    PhpException::thrown("PDOException", message)
}

/// The `PDOException` of a DBAL driver error.
fn pdo_exception(e: &php2rust_doctrine_dbal::Exception) -> Throwable {
    pdo_error(String::from_utf8_lossy(e.message().as_bytes()).into_owned())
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

impl PdoConnection {
    /// `new \PDO($dsn)` with `PDO::ERRMODE_EXCEPTION`.
    ///
    /// # Errors
    ///
    /// PHP's `PDOException`: "could not find driver" for a DSN that is not
    /// `sqlite:`, "invalid data source name" without a `:`, or the error of
    /// opening the database.
    pub fn new(dsn: &str) -> Result<Self, Throwable> {
        let Some((driver, rest)) = dsn.split_once(':') else {
            return Err(pdo_error("invalid data source name"));
        };
        if driver != "sqlite" {
            return Err(pdo_error("could not find driver"));
        }
        let mut params = PhpArray::new();
        params.insert("path", Value::from(rest));
        let driver_impl = php2rust_doctrine_dbal::driver::pdo_sqlite::Driver;
        let connection = now(driver_impl.connect(&params))?.map_err(|e| pdo_exception(&e))?;
        Ok(Self {
            connection,
            driver: "sqlite",
        })
    }

    /// A `\PDO` over an open connection, with the driver name that its
    /// `getAttribute(PDO::ATTR_DRIVER_NAME)` gives.
    pub fn from_connection(connection: Arc<dyn DriverConnection>, driver: &'static str) -> Self {
        Self { connection, driver }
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
        let mut statement = now(self.connection.prepare(sql))?.map_err(|e| pdo_exception(&e))?;
        for (key, value, r#type) in params {
            statement
                .bind_value(key, value.clone(), *r#type)
                .map_err(|e| pdo_exception(&e))?;
        }
        let mut result = now(statement.execute())?.map_err(|e| pdo_exception(&e))?;
        let rows = result.fetch_all_numeric().map_err(|e| pdo_exception(&e))?;
        Ok(rows
            .into_iter()
            .map(|row| row.iter().map(|(_, v)| v.clone()).collect())
            .collect())
    }

    /// `prepare($sql)` alone: whether the statement can be prepared.
    fn prepare(&self, sql: &str) -> Result<(), Throwable> {
        now(self.connection.prepare(sql))?
            .map(|_| ())
            .map_err(|e| pdo_exception(&e))
    }
}

/// The names of the table and its columns (`db_table`, `db_*_col`).
#[derive(Debug, Clone)]
pub struct Options {
    pub table: String,
    pub id_col: String,
    pub data_col: String,
    pub lifetime_col: String,
    pub time_col: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            table: "cache_items".to_owned(),
            id_col: "item_id".to_owned(),
            data_col: "item_data".to_owned(),
            lifetime_col: "item_lifetime".to_owned(),
            time_col: "item_time".to_owned(),
        }
    }
}

/// The storage of a [`PdoAdapter`].
pub struct Pdo {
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
        f.debug_struct("PdoAdapter")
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
        if let ConnOrDsn::Dsn(dsn) = &conn_or_dsn
            && dsn.contains("://")
        {
            return Err(Exception::invalid_argument(format!(
                "Usage of Doctrine DBAL URL with \"{CLASS}\" is not supported. Use a PDO DSN or \"{DOCTRINE_DBAL_ADAPTER}\" instead."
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
        let backend = Pdo {
            dsn,
            conn: Mutex::new(conn),
            options,
            namespace: namespace.to_vec(),
            marshaller: marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default())),
        };
        Self::new(backend, namespace, default_lifetime)
    }

    /// `createTable()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` when the table exists, upstream's
    /// `DomainException` for a driver it has no SQL for.
    pub fn create_table(&self) -> Result<(), Throwable> {
        self.backend().create_table()
    }
}

impl Pdo {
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
        let new = PdoConnection::new(self.dsn.as_deref().unwrap_or_default())?;
        *conn = Some(new.clone());
        Ok(new)
    }

    fn get_driver(&self) -> Result<&'static str, Throwable> {
        Ok(self.get_connection()?.driver_name())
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

    /// `createTable()`.
    fn create_table(&self) -> Result<(), Throwable> {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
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
    fn is_table_missing(&self, e: &Throwable) -> bool {
        let message = e.to_string();
        match self.get_driver() {
            Ok("sqlite") => message.contains("no such table:"),
            _ => false,
        }
    }

    /// `?,?,...` for `count` values.
    fn placeholders(count: usize) -> String {
        vec!["?"; count].join(",")
    }

    fn positional(
        values: impl IntoIterator<Item = Value>,
        from: i64,
    ) -> Vec<(Key, Value, ParameterType)> {
        values
            .into_iter()
            .zip(from..)
            .map(|(value, i)| (Key::Int(i), value, ParameterType::String))
            .collect()
    }

    fn id_value(id: &[u8]) -> Value {
        Value::String(PhpString::from(id.to_vec()))
    }
}

impl Backend for Pdo {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(MAX_KEY_LENGTH)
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
        let now = php_value::clock::time();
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
                    Value::Int(php_value::clock::time()),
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
        let (values, failed) = self.marshaller.marshall(&values)?;
        if values.is_empty() {
            return Ok(failed.is_empty());
        }

        let conn = self.get_connection()?;
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
        } = &self.options;
        let insert_sql = format!(
            "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, :data, :lifetime, :time)"
        );
        // `INSERT OR REPLACE` of the `sqlite` driver, the only one that
        // connects (the upserts of the other drivers are not ported)
        let sql = format!("INSERT OR REPLACE{}", &insert_sql[6..]);

        let now = php_value::clock::time();
        let lifetime = if lifetime == 0 {
            Value::Null
        } else {
            Value::Int(lifetime)
        };
        if let Err(e) = conn.prepare(&sql) {
            if self.is_table_missing(&e) {
                self.create_table()?;
            }
            conn.prepare(&sql)?;
        }

        for (id, data) in values {
            let data = marshaller::php_bytes(data.as_bytes());
            let params = [
                (Key::from(":id"), Self::id_value(&id), ParameterType::String),
                (
                    Key::from(":data"),
                    Value::String(PhpString::from(data)),
                    ParameterType::LargeObject,
                ),
                (
                    Key::from(":lifetime"),
                    lifetime.clone(),
                    ParameterType::Integer,
                ),
                (Key::from(":time"), Value::Int(now), ParameterType::Integer),
            ];
            if let Err(e) = conn.execute(&sql, &params) {
                if self.is_table_missing(&e) {
                    self.create_table()?;
                }
                conn.execute(&sql, &params)?;
            }
        }

        Ok(failed.is_empty())
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn duplicate(&self) -> Self {
        Self {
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
            Value::Int(php_value::clock::time()),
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
