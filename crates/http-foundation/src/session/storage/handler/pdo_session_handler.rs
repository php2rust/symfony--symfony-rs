//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\PdoSessionHandler.php
//! (feature `pdo`): sessions in a table of a PDO database, one row per
//! session (id, data, expiry, time of the write).
//!
//! PHP's `\PDO` is `symfony_php_pdo`: a [`PdoInterface`], which a test
//! may replace (upstream's tests give a `MockPdo`), or a [`Pdo`] on the
//! Doctrine DBAL port's drivers, which a DSN connects lazily. Only the
//! `sqlite:` and `pgsql:` DSNs connect; another driver gives PHP's
//! `PDOException` "could not find driver". The SQL of every driver is
//! kept. `db_connection_options` are read but not given to the driver.
//!
//! The locking strategies are upstream's: none, an advisory lock
//! (`GET_LOCK()`, `pg_advisory_lock()`), or a transaction with a row
//! lock (SQLite: `BEGIN IMMEDIATE TRANSACTION`). A missing session is
//! inserted empty under a transactional lock, so that concurrent requests
//! wait; an expired one reads as `''`. `gc()` only marks: the expired
//! rows are deleted by `close()`. `__serialize()` and `__unserialize()`,
//! which refuse, have no counterpart.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/PdoSessionHandler.php

use std::fmt;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOLEAN, filter_var};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{Column, Index, PrimaryKeyConstraint, Schema, Table};
use symfony_php_pdo::{
    ERRMODE_EXCEPTION, PARAM_INT, PARAM_LOB, PARAM_STR, Pdo, PdoException, PdoInterface, PdoResult,
    PdoStatementInterface,
};

use super::abstract_session_handler::{AbstractSessionHandler, Backend};
use super::{
    ClearableSessionHandlerInterface, ExistingSession, HandlerResult, SessionHandlerInterface,
    SessionIdInterface, SessionUpdateTimestampHandlerInterface, max_lifetime,
};
use crate::exception::{Class, Error};
use crate::php_session::ini_get;
use crate::streamed_response::Throwable;

/// `PdoSessionHandler::class`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\PdoSessionHandler";

/// `PdoSessionHandler::LOCK_NONE`: no locking; the last write wins.
pub const LOCK_NONE: i64 = 0;
/// `PdoSessionHandler::LOCK_ADVISORY`: an application-level lock.
pub const LOCK_ADVISORY: i64 = 1;
/// `PdoSessionHandler::LOCK_TRANSACTIONAL`: a row lock in a transaction
/// (the default).
pub const LOCK_TRANSACTIONAL: i64 = 2;

pub use super::Ttl;

/// The `$options` of the constructor.
#[derive(Debug, Clone)]
#[expect(clippy::struct_field_names, reason = "upstream's option names")]
pub struct Options {
    /// `db_table` (`sessions`).
    pub db_table: String,
    /// `db_id_col` (`sess_id`).
    pub db_id_col: String,
    /// `db_data_col` (`sess_data`).
    pub db_data_col: String,
    /// `db_lifetime_col` (`sess_lifetime`).
    pub db_lifetime_col: String,
    /// `db_time_col` (`sess_time`).
    pub db_time_col: String,
    /// `db_username` for a lazy connection.
    pub db_username: Option<String>,
    /// `db_password` for a lazy connection.
    pub db_password: Option<String>,
    /// `db_connection_options` for a lazy connection.
    pub db_connection_options: PhpArray,
    /// `lock_mode` ([`LOCK_TRANSACTIONAL`]).
    pub lock_mode: i64,
    /// `ttl`: `session.gc_maxlifetime` when `None`.
    pub ttl: Option<Ttl>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            db_table: "sessions".to_owned(),
            db_id_col: "sess_id".to_owned(),
            db_data_col: "sess_data".to_owned(),
            db_lifetime_col: "sess_lifetime".to_owned(),
            db_time_col: "sess_time".to_owned(),
            db_username: None,
            db_password: None,
            db_connection_options: PhpArray::new(),
            lock_mode: LOCK_TRANSACTIONAL,
            ttl: None,
        }
    }
}

fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    match options.get(&Key::from(name)) {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

impl Options {
    /// The options of a PHP array: its known keys, `??` the defaults.
    pub fn from_array(options: &PhpArray) -> Self {
        let mut out = Self::default();
        let set = |name: &str, field: &mut String| {
            if let Some(value) = string_option(options, name) {
                *field = value;
            }
        };
        set("db_table", &mut out.db_table);
        set("db_id_col", &mut out.db_id_col);
        set("db_data_col", &mut out.db_data_col);
        set("db_lifetime_col", &mut out.db_lifetime_col);
        set("db_time_col", &mut out.db_time_col);
        out.db_username = string_option(options, "db_username");
        out.db_password = string_option(options, "db_password");
        if let Some(Value::Array(connection_options)) =
            options.get(&Key::from("db_connection_options"))
        {
            out.db_connection_options = connection_options.clone();
        }
        if let Some(mode) = options
            .get(&Key::from("lock_mode"))
            .filter(|v| !v.is_null())
        {
            out.lock_mode = php2rs_compatibility_tools::value::numeric::int_cast(mode);
        }
        if let Some(ttl) = options.get(&Key::from("ttl")).filter(|v| !v.is_null()) {
            out.ttl = Some(Ttl::Seconds(
                php2rs_compatibility_tools::value::numeric::int_cast(ttl),
            ));
        }
        out
    }
}

/// `configureSchema()`'s `$isSameDatabase`, given the connection's
/// `exec()`.
pub type IsSameDatabase<'a> = &'a dyn Fn(&dyn Fn(&str) -> PdoResult<i64>) -> bool;

/// `\PDO|string|null $pdoOrDsn`.
#[derive(Debug, Clone)]
pub enum PdoOrDsn {
    /// A `\PDO`.
    Pdo(Arc<dyn PdoInterface>),
    /// A DSN, or a URL (with `://`) turned into one.
    Dsn(String),
    /// `null`: `session.save_path` is the DSN.
    SavePath,
}

/// `$this->dsn`: `false` when a `\PDO` was given.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Dsn {
    False,
    Null,
    Some(String),
}

#[derive(Default)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
struct State {
    pdo: Option<Arc<dyn PdoInterface>>,
    driver: Option<String>,
    username: Option<String>,
    password: Option<String>,
    unlock_statements: Vec<Box<dyn PdoStatementInterface>>,
    session_expired: bool,
    in_transaction: bool,
    gc_called: bool,
}

/// `new PdoSessionHandler($pdoOrDsn, $options)`.
pub struct PdoSessionHandler {
    parent: AbstractSessionHandler,
    dsn: Dsn,
    table: String,
    id_col: String,
    data_col: String,
    lifetime_col: String,
    time_col: String,
    connection_options: PhpArray,
    lock_mode: i64,
    ttl: Option<Ttl>,
    existing_session: ExistingSession,
    state: Mutex<State>,
}

impl fmt::Debug for PdoSessionHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PdoSessionHandler")
            .field("table", &self.table)
            .field("ttl", &self.ttl)
            .field("lock_mode", &self.lock_mode)
            .finish_non_exhaustive()
    }
}

fn throwable(error: Error) -> Throwable {
    Arc::new(error)
}

fn pdo_error(error: PdoException) -> Throwable {
    Arc::new(error)
}

fn dbal_error(error: php2rust_doctrine_dbal::Exception) -> Throwable {
    Arc::new(error)
}

fn bytes(value: &[u8]) -> Value {
    Value::String(PhpString::from(value))
}

/// `PHP 8.6 calls updateTimestamp() instead of write() for a session that
/// is still empty`: `''` (igbinary does not exist here).
const fn is_empty_data(data: &[u8]) -> bool {
    data.is_empty()
}

/// `substr($s, 1)`: a URL path without its leading slash.
fn without_first(path: &str) -> &str {
    path.get(1..).unwrap_or_default()
}

/// The `PDOException` a `Throwable` is, if it is one.
fn as_pdo_exception(error: &Throwable) -> Option<&PdoException> {
    error.downcast_ref::<PdoException>()
}

impl PdoSessionHandler {
    /// `new PdoSessionHandler($pdoOrDsn, $options)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when a `\PDO`'s error mode is not
    /// `PDO::ERRMODE_EXCEPTION`, or for a URL without a scheme or of an
    /// unsupported one.
    pub fn new(pdo_or_dsn: PdoOrDsn, options: Options) -> HandlerResult<Self> {
        let mut state = State::default();
        let dsn = match pdo_or_dsn {
            PdoOrDsn::Pdo(pdo) => {
                if pdo.err_mode() != ERRMODE_EXCEPTION {
                    return Err(throwable(Error::new(
                        Class::PhpInvalidArgument,
                        format!(
                            "\"{CLASS}\" requires PDO error mode attribute be set to throw Exceptions (i.e. $pdo->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION))."
                        ),
                    )));
                }
                state.driver = Some(pdo.driver_name());
                state.pdo = Some(pdo);
                Dsn::False
            }
            PdoOrDsn::Dsn(dsn) if dsn.contains("://") => {
                Dsn::Some(build_dsn_from_url(&dsn, &mut state)?)
            }
            PdoOrDsn::Dsn(dsn) => Dsn::Some(dsn),
            PdoOrDsn::SavePath => Dsn::Null,
        };
        if options.db_username.is_some() {
            state.username = options.db_username;
        }
        if options.db_password.is_some() {
            state.password = options.db_password;
        }
        Ok(Self {
            parent: AbstractSessionHandler::default(),
            dsn,
            table: options.db_table,
            id_col: options.db_id_col,
            data_col: options.db_data_col,
            lifetime_col: options.db_lifetime_col,
            time_col: options.db_time_col,
            connection_options: options.db_connection_options,
            lock_mode: options.lock_mode,
            ttl: options.ttl,
            existing_session: ExistingSession::default(),
            state: Mutex::new(state),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->dsn`: `None` when it is `false` (a `\PDO` was given) or
    /// `null` (`session.save_path`).
    pub fn dsn(&self) -> Option<&str> {
        match &self.dsn {
            Dsn::Some(dsn) => Some(dsn),
            Dsn::False | Dsn::Null => None,
        }
    }

    /// `$this->username`.
    pub fn username(&self) -> Option<String> {
        self.state().username.clone()
    }

    /// `$this->password`.
    pub fn password(&self) -> Option<String> {
        self.state().password.clone()
    }

    /// `$this->connectionOptions`.
    pub const fn connection_options(&self) -> &PhpArray {
        &self.connection_options
    }

    /// `isSessionExpired()`: the session read exists but has expired.
    pub fn is_session_expired(&self) -> bool {
        self.state().session_expired
    }

    /// `getConnection()`: the `\PDO`, connecting with the DSN or
    /// `session.save_path` first.
    ///
    /// # Errors
    ///
    /// The `PDOException` of connecting.
    pub fn get_connection(&self) -> HandlerResult<Arc<dyn PdoInterface>> {
        let connected = self.state().pdo.clone();
        if let Some(pdo) = connected {
            return Ok(pdo);
        }
        let dsn = match &self.dsn {
            Dsn::Some(dsn) if !dsn.is_empty() => dsn.clone(),
            _ => ini_get("save_path")
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        };
        self.connect(&dsn)
    }

    /// `connect($dsn)`.
    fn connect(&self, dsn: &str) -> HandlerResult<Arc<dyn PdoInterface>> {
        let mut state = self.state();
        let pdo: Arc<dyn PdoInterface> = Arc::new(
            Pdo::new(dsn, state.username.as_deref(), state.password.as_deref())
                .map_err(pdo_error)?,
        );
        state.driver = Some(pdo.driver_name());
        state.pdo = Some(Arc::clone(&pdo));
        Ok(pdo)
    }

    /// The connection and `$this->driver`, once connected.
    fn pdo(&self) -> HandlerResult<(Arc<dyn PdoInterface>, String)> {
        let state = self.state();
        match (&state.pdo, &state.driver) {
            (Some(pdo), Some(driver)) => Ok((Arc::clone(pdo), driver.clone())),
            _ => Err(throwable(Error::new(
                Class::PhpError,
                format!("Typed property {CLASS}::$pdo must not be accessed before initialization"),
            ))),
        }
    }

    /// `$this->driver`.
    fn driver(&self) -> HandlerResult<String> {
        self.state().driver.clone().ok_or_else(|| {
            throwable(Error::new(
                Class::PhpError,
                format!(
                    "Typed property {CLASS}::$driver must not be accessed before initialization"
                ),
            ))
        })
    }

    /// `configureSchema($schema, $isSameDatabase)`: the table added to
    /// `$schema` unless it has it or `$isSameDatabase` (given the
    /// connection's `exec()`) says it is another database.
    ///
    /// # Errors
    ///
    /// The `PDOException` of connecting, `\DomainException` for a driver
    /// without a table definition, or DBAL's exception of building it.
    pub fn configure_schema(
        &self,
        schema: Schema,
        is_same_database: Option<IsSameDatabase<'_>>,
    ) -> HandlerResult<Schema> {
        if schema.has_table(&self.table) {
            return Ok(schema);
        }
        if let Some(is_same_database) = is_same_database {
            let pdo = self.get_connection()?;
            if !is_same_database(&|sql| pdo.exec(sql)) {
                return Ok(schema);
            }
        }
        let table = self.build_schema_table()?;
        schema.edit().add_table(table).create().map_err(dbal_error)
    }

    /// `buildSchemaTable()`.
    fn build_schema_table(&self) -> HandlerResult<Table> {
        let driver = self.driver()?;
        let column = |name: &str, type_name: &str| {
            Column::editor()
                .set_unquoted_name(name)
                .set_type_name(type_name)
                .set_not_null(true)
        };
        let (id, data, lifetime, time, options) = match driver.as_str() {
            "mysql" => (
                column(&self.id_col, "binary").set_length(Some(128)),
                column(&self.data_col, "blob"),
                column(&self.lifetime_col, "integer").set_unsigned(true),
                column(&self.time_col, "integer").set_unsigned(true),
                true,
            ),
            "sqlite" => (
                column(&self.id_col, "text"),
                column(&self.data_col, "blob"),
                column(&self.lifetime_col, "integer"),
                column(&self.time_col, "integer"),
                false,
            ),
            "pgsql" => (
                column(&self.id_col, "string").set_length(Some(128)),
                column(&self.data_col, "binary"),
                column(&self.lifetime_col, "integer"),
                column(&self.time_col, "integer"),
                false,
            ),
            "oci" => (
                column(&self.id_col, "string").set_length(Some(128)),
                column(&self.data_col, "blob"),
                column(&self.lifetime_col, "integer"),
                column(&self.time_col, "integer"),
                false,
            ),
            "sqlsrv" => (
                column(&self.id_col, "string").set_length(Some(128)),
                column(&self.data_col, "blob"),
                column(&self.lifetime_col, "integer").set_unsigned(true),
                column(&self.time_col, "integer").set_unsigned(true),
                false,
            ),
            _ => {
                return Err(throwable(Error::new(
                    Class::PhpDomain,
                    format!(
                        "Creating the session table is currently not implemented for PDO driver \"{driver}\"."
                    ),
                )));
            }
        };
        let build = || {
            let mut editor = Table::editor()
                .set_unquoted_name(&self.table, None)
                .add_column(id.create()?)
                .add_column(data.create()?)
                .add_column(lifetime.create()?)
                .add_column(time.create()?);
            if options {
                let mut engine = PhpArray::new();
                engine.insert("engine", Value::from("InnoDB"));
                editor = editor.set_options(engine);
            }
            editor
                .add_primary_key_constraint(PrimaryKeyConstraint::new(
                    None,
                    vec![UnqualifiedName::unquoted(&self.id_col)?],
                    true,
                )?)
                .add_index(
                    Index::editor()
                        .set_unquoted_name(&format!("{}_idx", self.lifetime_col))
                        .set_unquoted_column_names(&[&self.lifetime_col])
                        .create()?,
                )
                .create()
        };
        build().map_err(dbal_error)
    }

    /// `createTable()`: the table, and the index on the lifetime column.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database (the table exists, ...), or
    /// `\DomainException` for an unsupported driver.
    pub fn create_table(&self) -> HandlerResult<()> {
        self.get_connection()?;
        let (pdo, driver) = self.pdo()?;
        let Self {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = self;
        let sql = match driver.as_str() {
            "mysql" => format!(
                "CREATE TABLE {table} ({id_col} VARBINARY(128) NOT NULL PRIMARY KEY, {data_col} BLOB NOT NULL, {lifetime_col} INTEGER UNSIGNED NOT NULL, {time_col} INTEGER UNSIGNED NOT NULL) ENGINE = InnoDB"
            ),
            "sqlite" => format!(
                "CREATE TABLE {table} ({id_col} TEXT NOT NULL PRIMARY KEY, {data_col} BLOB NOT NULL, {lifetime_col} INTEGER NOT NULL, {time_col} INTEGER NOT NULL)"
            ),
            "pgsql" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR(128) NOT NULL PRIMARY KEY, {data_col} BYTEA NOT NULL, {lifetime_col} INTEGER NOT NULL, {time_col} INTEGER NOT NULL)"
            ),
            "oci" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR2(128) NOT NULL PRIMARY KEY, {data_col} BLOB NOT NULL, {lifetime_col} INTEGER NOT NULL, {time_col} INTEGER NOT NULL)"
            ),
            "sqlsrv" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR(128) NOT NULL PRIMARY KEY, {data_col} VARBINARY(MAX) NOT NULL, {lifetime_col} INTEGER NOT NULL, {time_col} INTEGER NOT NULL)"
            ),
            _ => {
                return Err(throwable(Error::new(
                    Class::PhpDomain,
                    format!(
                        "Creating the session table is currently not implemented for PDO driver \"{driver}\"."
                    ),
                )));
            }
        };
        let created = pdo.exec(&sql).and_then(|_| {
            pdo.exec(&format!(
                "CREATE INDEX {lifetime_col}_idx ON {table} ({lifetime_col})"
            ))
        });
        if let Err(e) = created {
            self.rollback()?;
            return Err(pdo_error(e));
        }
        Ok(())
    }

    /// Runs a call of the database; a `PDOException` rolls the
    /// transaction back first.
    fn guarded<T>(&self, result: PdoResult<T>) -> HandlerResult<T> {
        match result {
            Ok(value) => Ok(value),
            Err(e) => {
                self.rollback()?;
                Err(pdo_error(e))
            }
        }
    }

    /// `beginTransaction()`.
    fn begin_transaction(&self) -> HandlerResult<()> {
        if self.state().in_transaction {
            return Ok(());
        }
        let (pdo, driver) = self.pdo()?;
        if driver == "sqlite" {
            pdo.exec("BEGIN IMMEDIATE TRANSACTION").map_err(pdo_error)?;
        } else {
            if driver == "mysql" {
                pdo.exec("SET TRANSACTION ISOLATION LEVEL READ COMMITTED")
                    .map_err(pdo_error)?;
            }
            pdo.begin_transaction().map_err(pdo_error)?;
        }
        self.state().in_transaction = true;
        Ok(())
    }

    /// `commit()`.
    fn commit(&self) -> HandlerResult<()> {
        if !self.state().in_transaction {
            return Ok(());
        }
        let (pdo, driver) = self.pdo()?;
        let committed = if driver == "sqlite" {
            pdo.exec("COMMIT").map(|_| ())
        } else {
            pdo.commit()
        };
        match committed {
            Ok(()) => {
                self.state().in_transaction = false;
                Ok(())
            }
            Err(e) => {
                self.rollback()?;
                Err(pdo_error(e))
            }
        }
    }

    /// `rollback()`: only within a transaction.
    fn rollback(&self) -> HandlerResult<()> {
        if !self.state().in_transaction {
            return Ok(());
        }
        let (pdo, driver) = self.pdo()?;
        if driver == "sqlite" {
            pdo.exec("ROLLBACK").map_err(pdo_error)?;
        } else {
            pdo.roll_back().map_err(pdo_error)?;
        }
        self.state().in_transaction = false;
        Ok(())
    }

    /// `doAdvisoryLock($sessionId)`: the statement that releases the lock.
    #[expect(clippy::unused_self, reason = "upstream's method")]
    fn do_advisory_lock(
        &self,
        pdo: &dyn PdoInterface,
        driver: &str,
        session_id: &[u8],
    ) -> HandlerResult<Box<dyn PdoStatementInterface>> {
        match driver {
            "mysql" => {
                let lock_id = bytes(&session_id[..session_id.len().min(64)]);
                let mut stmt = pdo
                    .prepare("SELECT GET_LOCK(:key, 50)")
                    .map_err(pdo_error)?;
                stmt.bind(&Key::from(":key"), lock_id.clone(), PARAM_STR)
                    .map_err(pdo_error)?;
                stmt.execute().map_err(pdo_error)?;
                let mut release = pdo.prepare("DO RELEASE_LOCK(:key)").map_err(pdo_error)?;
                release
                    .bind(&Key::from(":key"), lock_id, PARAM_STR)
                    .map_err(pdo_error)?;
                Ok(release)
            }
            "pgsql" => {
                let key = Value::Int(convert_string_to_int(session_id));
                let mut stmt = pdo
                    .prepare("SELECT pg_advisory_lock(:key)")
                    .map_err(pdo_error)?;
                stmt.bind(&Key::from(":key"), key.clone(), PARAM_INT)
                    .map_err(pdo_error)?;
                stmt.execute().map_err(pdo_error)?;
                let mut release = pdo
                    .prepare("SELECT pg_advisory_unlock(:key)")
                    .map_err(pdo_error)?;
                release
                    .bind(&Key::from(":key"), key, PARAM_INT)
                    .map_err(pdo_error)?;
                Ok(release)
            }
            "sqlite" => Err(throwable(Error::new(
                Class::PhpDomain,
                "SQLite does not support advisory locks.",
            ))),
            _ => Err(throwable(Error::new(
                Class::PhpDomain,
                format!(
                    "Advisory locks are currently not implemented for PDO driver \"{driver}\"."
                ),
            ))),
        }
    }

    /// `getSelectSql()`: the locking read of the driver.
    fn get_select_sql(&self, driver: &str) -> HandlerResult<String> {
        let Self {
            table,
            id_col,
            data_col,
            lifetime_col,
            ..
        } = self;
        if self.lock_mode == LOCK_TRANSACTIONAL {
            self.begin_transaction()?;
            match driver {
                "mysql" | "oci" | "pgsql" => {
                    return Ok(format!(
                        "SELECT {data_col}, {lifetime_col} FROM {table} WHERE {id_col} = :id FOR UPDATE"
                    ));
                }
                "sqlsrv" => {
                    return Ok(format!(
                        "SELECT {data_col}, {lifetime_col} FROM {table} WITH (UPDLOCK, ROWLOCK) WHERE {id_col} = :id"
                    ));
                }
                // we already locked when starting transaction
                "sqlite" => {}
                _ => {
                    return Err(throwable(Error::new(
                        Class::PhpDomain,
                        format!(
                            "Transactional locks are currently not implemented for PDO driver \"{driver}\"."
                        ),
                    )));
                }
            }
        }
        Ok(format!(
            "SELECT {data_col}, {lifetime_col} FROM {table} WHERE {id_col} = :id"
        ))
    }

    /// The session data as the driver binds it: a `php://memory` stream
    /// for `oci` and `sqlsrv`, the string otherwise.
    fn data_param(driver: &str, data: &[u8]) -> HandlerResult<Value> {
        if matches!(driver, "oci" | "sqlsrv") {
            return memory_stream(data);
        }
        Ok(bytes(data))
    }

    /// `getInsertStatement($sessionId, $sessionData, $maxlifetime)`.
    fn get_insert_statement(
        &self,
        pdo: &dyn PdoInterface,
        driver: &str,
        session_id: &[u8],
        data: &[u8],
        max_lifetime: i64,
    ) -> HandlerResult<Box<dyn PdoStatementInterface>> {
        let Self {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = self;
        let sql = if driver == "oci" {
            format!(
                "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, EMPTY_BLOB(), :expiry, :time) RETURNING {data_col} into :data"
            )
        } else {
            format!(
                "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, :data, :expiry, :time)"
            )
        };
        self.named_statement(
            pdo,
            &sql,
            session_id,
            Self::data_param(driver, data)?,
            max_lifetime,
        )
    }

    /// `getUpdateStatement($sessionId, $sessionData, $maxlifetime)`.
    fn get_update_statement(
        &self,
        pdo: &dyn PdoInterface,
        driver: &str,
        session_id: &[u8],
        data: &[u8],
        max_lifetime: i64,
    ) -> HandlerResult<Box<dyn PdoStatementInterface>> {
        let Self {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = self;
        let sql = if driver == "oci" {
            format!(
                "UPDATE {table} SET {data_col} = EMPTY_BLOB(), {lifetime_col} = :expiry, {time_col} = :time WHERE {id_col} = :id RETURNING {data_col} into :data"
            )
        } else {
            format!(
                "UPDATE {table} SET {data_col} = :data, {lifetime_col} = :expiry, {time_col} = :time WHERE {id_col} = :id"
            )
        };
        self.named_statement(
            pdo,
            &sql,
            session_id,
            Self::data_param(driver, data)?,
            max_lifetime,
        )
    }

    /// A statement with `:id`, `:data`, `:expiry` and `:time` bound.
    #[expect(clippy::unused_self, reason = "the statements are upstream's methods")]
    fn named_statement(
        &self,
        pdo: &dyn PdoInterface,
        sql: &str,
        session_id: &[u8],
        data: Value,
        max_lifetime: i64,
    ) -> HandlerResult<Box<dyn PdoStatementInterface>> {
        let mut stmt = pdo.prepare(sql).map_err(pdo_error)?;
        let now = time();
        stmt.bind(&Key::from(":id"), bytes(session_id), PARAM_STR)
            .map_err(pdo_error)?;
        stmt.bind(&Key::from(":data"), data, PARAM_LOB)
            .map_err(pdo_error)?;
        stmt.bind(
            &Key::from(":expiry"),
            Value::Int(now.saturating_add(max_lifetime)),
            PARAM_INT,
        )
        .map_err(pdo_error)?;
        stmt.bind(&Key::from(":time"), Value::Int(now), PARAM_INT)
            .map_err(pdo_error)?;
        Ok(stmt)
    }

    /// `getMergeStatement($sessionId, $data, $maxlifetime)`: the upsert of
    /// the driver, `None` without one.
    fn get_merge_statement(
        &self,
        pdo: &dyn PdoInterface,
        driver: &str,
        session_id: &[u8],
        data: &[u8],
        max_lifetime: i64,
    ) -> HandlerResult<Option<Box<dyn PdoStatementInterface>>> {
        let Self {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
            ..
        } = self;
        let at_least = |version: &str| {
            php2rs_compatibility_tools::value::version::version_compare(
                pdo.server_version().as_bytes(),
                version.as_bytes(),
            ) >= 0
        };
        let merge_sql = match driver {
            "mysql" => format!(
                "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, :data, :expiry, :time) ON DUPLICATE KEY UPDATE {data_col} = VALUES({data_col}), {lifetime_col} = VALUES({lifetime_col}), {time_col} = VALUES({time_col})"
            ),
            // MERGE is only available since SQL Server 2008 and must be terminated by semicolon
            "sqlsrv" if at_least("10") => format!(
                "MERGE INTO {table} WITH (HOLDLOCK) USING (SELECT 1 AS dummy) AS src ON ({id_col} = ?) WHEN NOT MATCHED THEN INSERT ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (?, ?, ?, ?) WHEN MATCHED THEN UPDATE SET {data_col} = ?, {lifetime_col} = ?, {time_col} = ?;"
            ),
            "sqlite" => format!(
                "INSERT OR REPLACE INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, :data, :expiry, :time)"
            ),
            "pgsql" if at_least("9.5") => format!(
                "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (:id, :data, :expiry, :time) ON CONFLICT ({id_col}) DO UPDATE SET ({data_col}, {lifetime_col}, {time_col}) = (EXCLUDED.{data_col}, EXCLUDED.{lifetime_col}, EXCLUDED.{time_col})"
            ),
            // MERGE is not supported with LOBs
            _ => return Ok(None),
        };
        if driver != "sqlsrv" {
            return self
                .named_statement(pdo, &merge_sql, session_id, bytes(data), max_lifetime)
                .map(Some);
        }
        let mut stmt = pdo.prepare(&merge_sql).map_err(pdo_error)?;
        let data_stream = memory_stream(data)?;
        let now = time();
        let expiry = Value::Int(now.saturating_add(max_lifetime));
        let binds = [
            (1, bytes(session_id), PARAM_STR),
            (2, bytes(session_id), PARAM_STR),
            (3, data_stream.clone(), PARAM_LOB),
            (4, expiry.clone(), PARAM_INT),
            (5, Value::Int(now), PARAM_INT),
            (6, data_stream, PARAM_LOB),
            (7, expiry, PARAM_INT),
            (8, Value::Int(now), PARAM_INT),
        ];
        for (position, value, param_type) in binds {
            stmt.bind(&Key::Int(position), value, param_type)
                .map_err(pdo_error)?;
        }
        Ok(Some(stmt))
    }

    fn lazy_open(&self, save_path: &[u8]) -> HandlerResult<()> {
        let connected = {
            let mut state = self.state();
            state.session_expired = false;
            state.pdo.is_some()
        };
        if !connected {
            let dsn = match &self.dsn {
                Dsn::Some(dsn) if !dsn.is_empty() => dsn.clone(),
                _ => String::from_utf8_lossy(save_path).into_owned(),
            };
            self.connect(&dsn)?;
        }
        Ok(())
    }
}

/// `fopen('php://memory', 'r+')` holding `data`, rewound.
fn memory_stream(data: &[u8]) -> HandlerResult<Value> {
    let memory_error = || {
        throwable(Error::new(
            Class::PhpRuntime,
            "Failed to open the php://memory stream.",
        ))
    };
    let stream = php2rs_compatibility_tools::value::stream::fopen(b"php://memory", b"r+")
        .ok()
        .flatten()
        .ok_or_else(memory_error)?;
    php2rs_compatibility_tools::value::stream::fwrite(&stream, data).map_err(|_| memory_error())?;
    php2rs_compatibility_tools::value::stream::rewind(&stream).map_err(|_| memory_error())?;
    Ok(Value::Resource(stream))
}

/// `convertStringToInt($string)` on a 64-bit PHP: the first 8 bytes,
/// little-endian, as a signed integer.
fn convert_string_to_int(string: &[u8]) -> i64 {
    let byte = |i: usize| i64::from(string.get(i).copied().unwrap_or(0));
    let int1 = (byte(7) << 24) + (byte(6) << 16) + (byte(5) << 8) + byte(4);
    let int2 = (byte(3) << 24) + (byte(2) << 16) + (byte(1) << 8) + byte(0);
    int2.wrapping_add(int1.wrapping_shl(32))
}

/// The options of a PostgreSQL URL's query that go into the DSN.
const PGSQL_OPTIONS: [&str; 6] = [
    "sslmode",
    "sslrootcert",
    "sslcert",
    "sslkey",
    "sslcrl",
    "gssencmode",
];

/// `buildDsnFromUrl($dsnOrUrl)`: the PDO DSN of a URL, and its user and
/// password as the lazy connection's.
#[expect(clippy::too_many_lines, reason = "upstream's method, kept whole")]
fn build_dsn_from_url(dsn_or_url: &str, state: &mut State) -> HandlerResult<String> {
    // (pdo_)?sqlite3?:///... => (pdo_)?sqlite3?://localhost/... or else the URL will be invalid
    let mut url = dsn_or_url.to_owned();
    for scheme in ["pdo_sqlite3", "pdo_sqlite", "sqlite3", "sqlite"] {
        if let Some(rest) = dsn_or_url.strip_prefix(scheme)
            && let Some(rest) = rest.strip_prefix(":///")
        {
            url = format!("{scheme}://localhost/{rest}");
            break;
        }
    }
    let Some(parsed) = php2rs_compatibility_tools::value::url::parse_url(url.as_bytes()) else {
        // If the URL is not valid, let's assume it might be a DSN already.
        return Ok(dsn_or_url.to_owned());
    };
    let decode = |part: &Option<Vec<u8>>| {
        part.as_ref().map(|part| {
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurldecode(part))
                .into_owned()
        })
    };
    let host = decode(&parsed.host);
    let port = parsed.port.map(|port| port.to_string());
    let path = decode(&parsed.path);
    let query = decode(&parsed.query);
    // Override the default username and password. Values passed through options will still win over these in the constructor.
    if let Some(user) = decode(&parsed.user) {
        state.username = Some(user);
    }
    if let Some(pass) = decode(&parsed.pass) {
        state.password = Some(pass);
    }
    let Some(scheme) = decode(&parsed.scheme) else {
        return Err(throwable(Error::new(
            Class::PhpInvalidArgument,
            "URLs without scheme are not supported to configure the PdoSessionHandler.",
        )));
    };
    let mut driver = match scheme.as_str() {
        "mssql" => "sqlsrv",
        "mysql2" => "mysql", // Amazon RDS, for some weird reason
        "postgres" | "postgresql" => "pgsql",
        "sqlite3" => "sqlite",
        other => other,
    };
    // Doctrine DBAL supports passing its internal pdo_* driver names directly too (allowing both dashes and underscores). This allows supporting the same here.
    if driver.starts_with("pdo_") || driver.starts_with("pdo-") {
        driver = &driver[4..];
    }
    let mut dsn = String::new();
    match driver {
        "mysql" | "pgsql" => {
            if driver == "mysql" {
                dsn.push_str("mysql:");
                if let Some(query) = query.as_deref().filter(|q| !q.is_empty()) {
                    let params =
                        php2rs_compatibility_tools::value::vars::parse_str(query.as_bytes());
                    let param = |name: &str| {
                        params
                            .get(&Key::from(name))
                            .map(|v| {
                                v.to_php_string()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned()
                            })
                            .filter(|v| !v.is_empty())
                    };
                    if let Some(charset) = param("charset") {
                        let _ = write!(dsn, "charset={charset};");
                    }
                    if let Some(socket) = param("unix_socket") {
                        let _ = write!(dsn, "unix_socket={socket};");
                        if let Some(path) = &path {
                            let _ = write!(dsn, "dbname={};", without_first(path));
                        }
                        return Ok(dsn);
                    }
                }
                // If "unix_socket" is not in the query, we continue with the same process as pgsql
            } else {
                dsn.push_str("pgsql:");
            }
            if let Some(host) = host.filter(|h| !h.is_empty()) {
                let _ = write!(dsn, "host={host};");
            }
            if let Some(port) = port {
                let _ = write!(dsn, "port={port};");
            }
            if let Some(path) = &path {
                let _ = write!(dsn, "dbname={};", without_first(path));
            }
            if driver == "pgsql" {
                let params = php2rs_compatibility_tools::value::vars::parse_str(
                    query.unwrap_or_default().as_bytes(),
                );
                for option in PGSQL_OPTIONS {
                    if let Some(Value::String(value)) = params.get(&Key::from(option))
                        && !value.is_empty()
                    {
                        let _ = write!(dsn, "{option}={};", value.to_string_lossy());
                    }
                }
            }
            Ok(dsn)
        }
        "sqlite" => Ok(format!(
            "sqlite:{}",
            without_first(path.as_deref().unwrap_or_default())
        )),
        "sqlsrv" => {
            dsn.push_str("sqlsrv:server=");
            if let Some(host) = host {
                dsn.push_str(&host);
            }
            if let Some(port) = port {
                let _ = write!(dsn, ",{port}");
            }
            if let Some(path) = &path {
                let _ = write!(dsn, ";Database={}", without_first(path));
            }
            Ok(dsn)
        }
        _ => Err(throwable(Error::new(
            Class::PhpInvalidArgument,
            format!(
                "The scheme \"{scheme}\" is not supported by the PdoSessionHandler URL configuration. Pass a PDO DSN directly."
            ),
        ))),
    }
}

impl Backend for PdoSessionHandler {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        match self.parent.read(self, session_id) {
            Err(e) if as_pdo_exception(&e).is_some() => {
                self.rollback()?;
                Err(e)
            }
            other => other,
        }
    }

    /// `doRead($sessionId)`: the session's data, `''` when it is missing
    /// or expired.
    fn do_read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        let (pdo, driver) = self.pdo()?;
        if self.lock_mode == LOCK_ADVISORY {
            let unlock = self.do_advisory_lock(&*pdo, &driver, session_id)?;
            self.state().unlock_statements.push(unlock);
        }
        self.existing_session.set_read(session_id, b"");
        let select_sql = self.get_select_sql(&driver)?;
        let mut select = pdo.prepare(&select_sql).map_err(pdo_error)?;
        select
            .bind(&Key::from(":id"), bytes(session_id), PARAM_STR)
            .map_err(pdo_error)?;
        let mut inserted = false;
        loop {
            select.execute().map_err(pdo_error)?;
            let rows = select.fetch_all_num().map_err(pdo_error)?;
            if let Some(row) = rows.first() {
                let expiry = row
                    .get(1)
                    .map_or(0, php2rs_compatibility_tools::value::numeric::int_cast);
                if expiry < time() {
                    self.state().session_expired = true;
                    return Ok(Some(PhpString::default()));
                }
                let data = match row.first() {
                    Some(Value::Resource(stream)) => {
                        php2rs_compatibility_tools::value::stream::stream_get_contents(
                            stream, None, -1,
                        )
                        .map_err(|e| throwable(Error::new(Class::PhpError, e.to_string())))?
                        .unwrap_or_default()
                    }
                    Some(value) => value.to_php_string().unwrap_or_default(),
                    None => PhpString::default(),
                };
                self.existing_session.set_read(session_id, data.as_bytes());
                return Ok(Some(data));
            }
            if inserted {
                self.rollback()?;
                return Err(throwable(Error::new(
                    Class::PhpRuntime,
                    "Failed to read session: INSERT reported a duplicate id but next SELECT did not return any data.",
                )));
            }
            let strict = filter_var(
                &Value::String(ini_get("use_strict_mode").unwrap_or_default()),
                FILTER_VALIDATE_BOOLEAN,
                &Value::Null,
            )
            .is_ok_and(|v| v.is_truthy());
            if !strict && self.lock_mode == LOCK_TRANSACTIONAL && driver != "sqlite" {
                // In strict mode, session fixation is not possible: new sessions always start with a unique
                // random id, so that concurrency is not possible and this code path can be skipped.
                // Exclusive-reading of non-existent rows does not block, so we need to do an insert to block
                // until other connections to the session are committed.
                let mut insert = self.get_insert_statement(&*pdo, &driver, session_id, b"", 0)?;
                inserted = true;
                if let Err(e) = insert.execute() {
                    // Catch duplicate key error because other connection created the session already.
                    // It would only not be the case when the other connection destroyed the session.
                    if e.get_code().starts_with("23") {
                        // Retrieve finished session data written by concurrent connection by restarting the loop.
                        // We have to start a new transaction as a failed query will mark the current transaction as
                        // aborted in PostgreSQL and disallow further queries within it.
                        self.rollback()?;
                        self.begin_transaction()?;
                        continue;
                    }
                    return Err(pdo_error(e));
                }
            }
            return Ok(Some(PhpString::default()));
        }
    }

    /// `doWrite($sessionId, $data)`: the upsert of the driver, or an
    /// update then an insert.
    fn do_write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        let max_lifetime = max_lifetime(self.ttl.as_ref());
        let (pdo, driver) = self.pdo()?;
        // A session destroyed after it was read, for example by a concurrent logout, must not be recreated
        if self.existing_session.is(session_id) {
            let mut update =
                self.get_update_statement(&*pdo, &driver, session_id, data, max_lifetime)?;
            let executed = update.execute();
            self.guarded(executed)?;
            return Ok(true);
        }
        // We use a single MERGE SQL query when supported by the database.
        if let Some(mut merge) =
            self.get_merge_statement(&*pdo, &driver, session_id, data, max_lifetime)?
        {
            let executed = merge.execute();
            self.guarded(executed)?;
            return Ok(true);
        }
        let mut update =
            self.get_update_statement(&*pdo, &driver, session_id, data, max_lifetime)?;
        let executed = update.execute();
        self.guarded(executed)?;
        // When MERGE is not supported, like in Postgres < 9.5, we have to use this approach that can result in
        // duplicate key errors when the same session is written simultaneously (given the LOCK_NONE behavior).
        if update.row_count() == 0 {
            let mut insert =
                self.get_insert_statement(&*pdo, &driver, session_id, data, max_lifetime)?;
            let inserted = match insert.execute() {
                // Handle integrity violation SQLSTATE 23000 (or a subclass like 23505 in Postgres) for duplicate keys
                Err(e) if e.get_code().starts_with("23") => update.execute(),
                other => other,
            };
            self.guarded(inserted)?;
        }
        Ok(true)
    }

    /// `doDestroy($sessionId)`.
    fn do_destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.existing_session.forget(session_id);
        let (pdo, _) = self.pdo()?;
        // delete the record associated with this id
        let sql = format!("DELETE FROM {} WHERE {} = :id", self.table, self.id_col);
        let deleted = pdo.prepare(&sql).and_then(|mut stmt| {
            stmt.bind(&Key::from(":id"), bytes(session_id), PARAM_STR)?;
            stmt.execute()
        });
        self.guarded(deleted)?;
        Ok(true)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.parent.destroy(self, session_id)
    }
}

impl ClearableSessionHandlerInterface for PdoSessionHandler {
    fn clear(&self) -> HandlerResult<()> {
        self.get_connection()?
            .exec(&format!("DELETE FROM {}", self.table))
            .map_err(pdo_error)?;
        Ok(())
    }
}

impl SessionHandlerInterface for PdoSessionHandler {
    fn as_clearable(&self) -> Option<&dyn ClearableSessionHandlerInterface> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn write_class(&self) -> String {
        super::abstract_session_handler::CLASS.to_owned()
    }

    fn open(&self, save_path: &[u8], session_name: &[u8]) -> HandlerResult<bool> {
        self.lazy_open(save_path)?;
        Ok(self.parent.open(save_path, session_name))
    }

    /// `close()`: commits, releases the advisory locks, deletes the
    /// expired sessions after `gc()`, and drops a lazy connection.
    fn close(&self) -> HandlerResult<bool> {
        self.commit()?;
        let unlock_statements = std::mem::take(&mut self.state().unlock_statements);
        for mut unlock in unlock_statements {
            unlock.execute().map_err(pdo_error)?;
        }
        let gc_called = std::mem::take(&mut self.state().gc_called);
        if gc_called {
            let (pdo, _) = self.pdo()?;
            // delete the session records that have expired
            let sql = format!(
                "DELETE FROM {} WHERE {} < :time",
                self.table, self.lifetime_col
            );
            let mut stmt = pdo.prepare(&sql).map_err(pdo_error)?;
            stmt.bind(&Key::from(":time"), Value::Int(time()), PARAM_INT)
                .map_err(pdo_error)?;
            stmt.execute().map_err(pdo_error)?;
        }
        if self.dsn != Dsn::False {
            // only close lazy-connection
            let mut state = self.state();
            state.pdo = None;
            state.driver = None;
        }
        Ok(true)
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        Backend::read(self, session_id)
    }

    fn write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        self.parent.write(self, session_id, data)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Backend::destroy(self, session_id)
    }

    /// `gc($maxlifetime)`: delayed to `close()`, outside the transactional
    /// and blocking read-write process.
    fn gc(&self, _max_lifetime: i64) -> HandlerResult<Option<i64>> {
        self.state().gc_called = true;
        Ok(Some(0))
    }

    fn as_update_timestamp(&self) -> Option<&dyn SessionUpdateTimestampHandlerInterface> {
        Some(self)
    }

    fn as_session_id(&self) -> Option<&dyn SessionIdInterface> {
        Some(self)
    }
}

impl SessionUpdateTimestampHandlerInterface for PdoSessionHandler {
    fn validate_id(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Ok(self.parent.validate_id(self, session_id))
    }

    /// `updateTimestamp($sessionId, $data)`: a new expiry; empty data
    /// destroys the session.
    fn update_timestamp(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        if is_empty_data(data) {
            return Backend::destroy(self, session_id);
        }
        let now = time();
        let expiry = now.saturating_add(max_lifetime(self.ttl.as_ref()));
        let (pdo, _) = self.pdo()?;
        let sql = format!(
            "UPDATE {} SET {} = :expiry, {} = :time WHERE {} = :id",
            self.table, self.lifetime_col, self.time_col, self.id_col
        );
        let updated = pdo.prepare(&sql).and_then(|mut stmt| {
            stmt.bind(&Key::from(":id"), bytes(session_id), PARAM_STR)?;
            stmt.bind(&Key::from(":expiry"), Value::Int(expiry), PARAM_INT)?;
            stmt.bind(&Key::from(":time"), Value::Int(now), PARAM_INT)?;
            stmt.execute()
        });
        self.guarded(updated)?;
        Ok(true)
    }
}

impl SessionIdInterface for PdoSessionHandler {
    fn create_sid(&self) -> HandlerResult<PhpString> {
        super::create_sid()
    }
}
