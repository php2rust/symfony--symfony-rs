//! PHP's `\PDO` and `\PDOStatement`, the part the Symfony ports call:
//! symfony/lock's PDO stores and symfony/http-foundation's
//! `PdoSessionHandler`.
//!
//! [`PdoInterface`] is what a port calls on a `\PDO`; [`Pdo`] implements
//! it over the driver-level connections of the Doctrine DBAL port
//! (`php2rust-doctrine-dbal`): `pdo_sqlite`, `pdo_pgsql` and `pdo_mysql`, whose calls
//! finish when they are first polled, so the callers stay synchronous.
//! Another driver gives PHP's `PDOException` "could not find driver". A
//! test can give a port its own [`PdoInterface`], as upstream's tests give
//! a mock of `\PDO`.
//!
//! Errors are [`PdoException`]s: PHP's message (`SQLSTATE[42P01]: ...`),
//! the SQLSTATE and the driver's code (`errorInfo`).
//!
//! Upstream: none

use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::ParameterType;
use php2rust_doctrine_dbal::driver::{
    Connection as DriverConnection, Driver as _, Result as DriverResult,
    Statement as DriverStatement, poll_now,
};

/// `PDO::ERRMODE_EXCEPTION`.
pub const ERRMODE_EXCEPTION: i64 = 2;
/// `PDO::ERRMODE_SILENT`, PHP's default before 8.0 (and what a mock gives
/// without a map).
pub const ERRMODE_SILENT: i64 = 0;
/// `PDO::PARAM_NULL`.
pub const PARAM_NULL: i64 = 0;
/// `PDO::PARAM_INT`.
pub const PARAM_INT: i64 = 1;
/// `PDO::PARAM_STR`.
pub const PARAM_STR: i64 = 2;
/// `PDO::PARAM_LOB`.
pub const PARAM_LOB: i64 = 3;
/// `PDO::PARAM_BOOL`.
pub const PARAM_BOOL: i64 = 5;

/// PHP's `PDOException`: `getMessage()` and `errorInfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdoException {
    /// `getMessage()`.
    pub message: String,
    /// `errorInfo[0]`, the SQLSTATE.
    pub sql_state: Option<String>,
    /// `errorInfo[1]`, the driver's error code (`getCode()` when there is
    /// no `errorInfo`).
    pub code: i64,
}

impl PdoException {
    /// A `PDOException` with a message only.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            sql_state: None,
            code: 0,
        }
    }

    /// `new \PDOException($message, $code)` with a string code, as PHP's
    /// own exceptions carry the SQLSTATE.
    pub fn with_sql_state(message: impl Into<String>, sql_state: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            sql_state: Some(sql_state.into()),
            code: 0,
        }
    }

    /// `getCode()`: the SQLSTATE when there is one, else the code.
    pub fn get_code(&self) -> String {
        self.sql_state
            .clone()
            .unwrap_or_else(|| self.code.to_string())
    }

    /// The `PDOException` behind an error of the DBAL driver.
    pub fn from_dbal(e: &php2rust_doctrine_dbal::Exception) -> Self {
        Self {
            message: e.message().to_string_lossy().into_owned(),
            sql_state: e.sql_state().map(str::to_owned),
            code: e.code(),
        }
    }
}

impl fmt::Display for PdoException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PdoException {}

/// A result of a call to the database.
pub type PdoResult<T> = std::result::Result<T, PdoException>;

/// PHP's `\PDOStatement`, as the stores use it.
pub trait PdoStatementInterface: Send {
    /// `bindValue($param, $value)` (a string parameter).
    ///
    /// # Errors
    ///
    /// The `PDOException` of an unknown parameter.
    fn bind_value(&mut self, param: &str, value: Value) -> PdoResult<()>;

    /// `execute()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn execute(&mut self) -> PdoResult<()>;

    /// `rowCount()`: the rows the last `execute()` changed.
    fn row_count(&self) -> i64;

    /// `fetchColumn()`: the first column of the next row, `false` when
    /// there is none.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn fetch_column(&mut self) -> PdoResult<Value>;

    /// `bindParam($param, $value, $type)` or `bindValue($param, $value,
    /// $type)` with a `PDO::PARAM_*` type: a name (`:id`) or a position
    /// (from 1). A `PDO::PARAM_LOB` value may be a stream.
    ///
    /// # Errors
    ///
    /// The `PDOException` of an unknown parameter.
    fn bind(&mut self, param: &Key, value: Value, param_type: i64) -> PdoResult<()> {
        let _ = param_type;
        match param {
            Key::Str(name) => self.bind_value(&name.to_string_lossy(), value),
            Key::Int(_) => Err(PdoException::new(
                "SQLSTATE[HY093]: Invalid parameter number: parameter was not defined",
            )),
        }
    }

    /// `fetchAll(PDO::FETCH_NUM)`: the rows left, each a list of columns.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn fetch_all_num(&mut self) -> PdoResult<Vec<Vec<Value>>> {
        let mut rows = Vec::new();
        loop {
            match self.fetch_column()? {
                Value::Bool(false) => return Ok(rows),
                value => rows.push(vec![value]),
            }
        }
    }
}

/// PHP's `\PDO`, as the stores use it.
pub trait PdoInterface: Send + Sync + fmt::Debug {
    /// `getAttribute(PDO::ATTR_ERRMODE)`.
    fn err_mode(&self) -> i64;

    /// `getAttribute(PDO::ATTR_DRIVER_NAME)`.
    fn driver_name(&self) -> String;

    /// `prepare($sql)`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>>;

    /// `exec($sql)`: the rows changed.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn exec(&self, sql: &str) -> PdoResult<i64>;

    /// `inTransaction()`.
    fn in_transaction(&self) -> bool;

    /// `getAttribute(PDO::ATTR_SERVER_VERSION)`.
    fn server_version(&self) -> String {
        String::new()
    }

    /// `beginTransaction()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn begin_transaction(&self) -> PdoResult<()> {
        Err(PdoException::new(
            "This driver doesn't support transactions",
        ))
    }

    /// `commit()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn commit(&self) -> PdoResult<()> {
        Err(PdoException::new("There is no active transaction"))
    }

    /// `rollBack()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    fn roll_back(&self) -> PdoResult<()> {
        Err(PdoException::new("There is no active transaction"))
    }
}

/// Runs a call of the DBAL driver, which finishes when it is first polled.
fn now<F: Future>(future: F) -> PdoResult<F::Output> {
    match poll_now(future) {
        Some(output) => Ok(output),
        None => Err(PdoException::new(
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
        )),
    }
}

/// Runs a call of the DBAL driver and converts its error.
fn run<T, F>(future: F) -> PdoResult<T>
where
    F: Future<Output = Result<T, php2rust_doctrine_dbal::Exception>>,
{
    now(future)?.map_err(|e| PdoException::from_dbal(&e))
}

/// A `\PDO` of the Doctrine DBAL port's PDO drivers.
#[derive(Clone)]
pub struct Pdo {
    connection: Arc<dyn DriverConnection>,
    driver: &'static str,
    in_transaction: Arc<AtomicBool>,
    err_mode: Arc<AtomicI64>,
}

impl fmt::Debug for Pdo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PDO")
            .field("driver", &self.driver)
            .field("err_mode", &self.err_mode.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

/// The `key=value;...` pairs of a PDO DSN after its driver name.
fn dsn_params(rest: &str) -> PhpArray {
    let mut params = PhpArray::new();
    for pair in rest.split(';') {
        if let Some((name, value)) = pair.split_once('=') {
            params.insert(Key::from(name.trim()), Value::from(value.trim()));
        }
    }
    params
}

impl Pdo {
    /// `new \PDO($dsn, $username, $password)`, then
    /// `setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION)`.
    ///
    /// # Errors
    ///
    /// PHP's `PDOException`: "invalid data source name" without a `:`,
    /// "could not find driver" for a driver other than `sqlite`, `pgsql`
    /// and `mysql`, or the error of connecting.
    pub fn new(dsn: &str, username: Option<&str>, password: Option<&str>) -> PdoResult<Self> {
        Self::with_options(dsn, username, password, &PhpArray::new())
    }

    /// `new \PDO($dsn, $username, $password, $options)`: the attributes
    /// that the drivers of the DBAL port know, by their number.
    ///
    /// # Errors
    ///
    /// As for [`new()`](Self::new), and for an attribute that the driver
    /// refuses.
    pub fn with_options(
        dsn: &str,
        username: Option<&str>,
        password: Option<&str>,
        options: &PhpArray,
    ) -> PdoResult<Self> {
        let Some((driver, rest)) = dsn.split_once(':') else {
            return Err(PdoException::new("invalid data source name"));
        };
        let server_params = || {
            let mut params = dsn_params(rest);
            for (name, value) in [("user", username), ("password", password)] {
                if let Some(value) = value {
                    params.insert(Key::from(name), Value::from(value));
                }
            }
            if !options.is_empty() {
                params.insert(Key::from("driverOptions"), Value::Array(options.clone()));
            }
            params
        };
        let (driver, connection) = match driver {
            "sqlite" => {
                let mut params = PhpArray::new();
                params.insert(Key::from("path"), Value::from(rest));
                if !options.is_empty() {
                    params.insert(Key::from("driverOptions"), Value::Array(options.clone()));
                }
                let connection =
                    run(php2rust_doctrine_dbal::driver::pdo_sqlite::Driver.connect(&params))?;
                ("sqlite", connection)
            }
            "mysql" => {
                let connection = run(php2rust_doctrine_dbal::driver::pdo_mysql::Driver::new()
                    .connect(&server_params()))?;
                ("mysql", connection)
            }
            "pgsql" => {
                let connection = run(php2rust_doctrine_dbal::driver::pdo_pgsql::Driver::new()
                    .connect(&server_params()))?;
                ("pgsql", connection)
            }
            _ => return Err(PdoException::new("could not find driver")),
        };
        Ok(Self {
            connection,
            driver,
            in_transaction: Arc::new(AtomicBool::new(false)),
            err_mode: Arc::new(AtomicI64::new(ERRMODE_EXCEPTION)),
        })
    }

    /// `getAttribute(PDO::ATTR_DRIVER_NAME)`.
    pub const fn driver(&self) -> &'static str {
        self.driver
    }

    /// The driver-level connection of the DBAL port.
    pub const fn connection(&self) -> &Arc<dyn DriverConnection> {
        &self.connection
    }

    /// `setAttribute(PDO::ATTR_ERRMODE, $mode)`. Calls keep throwing: only
    /// what `getAttribute()` answers changes.
    pub fn set_err_mode(&self, mode: i64) {
        self.err_mode.store(mode, Ordering::SeqCst);
    }

    /// `commit()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database, or "There is no active
    /// transaction".
    pub fn commit(&self) -> PdoResult<()> {
        if !self.in_transaction.load(Ordering::SeqCst) {
            return Err(PdoException::new("There is no active transaction"));
        }
        self.in_transaction.store(false, Ordering::SeqCst);
        run(self.connection.commit())
    }

    /// `beginTransaction()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database, or "There is already an active
    /// transaction".
    pub fn begin_transaction(&self) -> PdoResult<()> {
        if self.in_transaction.load(Ordering::SeqCst) {
            return Err(PdoException::new("There is already an active transaction"));
        }
        run(self.connection.begin_transaction())?;
        self.in_transaction.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// `rollBack()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database, or "There is no active
    /// transaction".
    pub fn roll_back(&self) -> PdoResult<()> {
        if !self.in_transaction.load(Ordering::SeqCst) {
            return Err(PdoException::new("There is no active transaction"));
        }
        self.in_transaction.store(false, Ordering::SeqCst);
        run(self.connection.roll_back())
    }

    /// `query($sql)->fetchColumn()`.
    ///
    /// # Errors
    ///
    /// The `PDOException` of the database.
    pub fn query_column(&self, sql: &str) -> PdoResult<Value> {
        let mut statement = self.prepare(sql)?;
        statement.execute()?;
        statement.fetch_column()
    }
}

impl PdoInterface for Pdo {
    fn err_mode(&self) -> i64 {
        self.err_mode.load(Ordering::SeqCst)
    }

    fn driver_name(&self) -> String {
        self.driver.to_owned()
    }

    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        let statement = run(self.connection.prepare(sql))?;
        Ok(Box::new(PdoStatement {
            statement,
            result: None,
            row_count: 0,
        }))
    }

    fn exec(&self, sql: &str) -> PdoResult<i64> {
        run(self.connection.exec(sql))
    }

    fn in_transaction(&self) -> bool {
        self.in_transaction.load(Ordering::SeqCst)
    }

    fn server_version(&self) -> String {
        run(self.connection.get_server_version()).unwrap_or_default()
    }

    fn begin_transaction(&self) -> PdoResult<()> {
        Self::begin_transaction(self)
    }

    fn commit(&self) -> PdoResult<()> {
        Self::commit(self)
    }

    fn roll_back(&self) -> PdoResult<()> {
        Self::roll_back(self)
    }
}

/// The DBAL parameter type of a `PDO::PARAM_*` constant.
fn parameter_type(param_type: i64) -> ParameterType {
    match param_type {
        PARAM_NULL => ParameterType::Null,
        PARAM_INT => ParameterType::Integer,
        PARAM_LOB => ParameterType::LargeObject,
        PARAM_BOOL => ParameterType::Boolean,
        _ => ParameterType::String,
    }
}

/// A `\PDOStatement` of [`Pdo`].
struct PdoStatement {
    statement: Box<dyn DriverStatement>,
    result: Option<Box<dyn DriverResult>>,
    row_count: i64,
}

impl PdoStatementInterface for PdoStatement {
    fn bind_value(&mut self, param: &str, value: Value) -> PdoResult<()> {
        self.statement
            .bind_value(&Key::from(param), value, ParameterType::String)
            .map_err(|e| PdoException::from_dbal(&e))
    }

    fn execute(&mut self) -> PdoResult<()> {
        let result = run(self.statement.execute())?;
        self.row_count = result
            .row_count()
            .map_err(|e| PdoException::from_dbal(&e))?;
        self.result = Some(result);
        Ok(())
    }

    fn row_count(&self) -> i64 {
        self.row_count
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        let Some(result) = self.result.as_mut() else {
            return Ok(Value::Bool(false));
        };
        Ok(result
            .fetch_one()
            .map_err(|e| PdoException::from_dbal(&e))?
            .unwrap_or(Value::Bool(false)))
    }

    fn bind(&mut self, param: &Key, value: Value, param_type: i64) -> PdoResult<()> {
        self.statement
            .bind_value(param, value, parameter_type(param_type))
            .map_err(|e| PdoException::from_dbal(&e))
    }

    fn fetch_all_num(&mut self) -> PdoResult<Vec<Vec<Value>>> {
        let Some(result) = self.result.as_mut() else {
            return Ok(Vec::new());
        };
        Ok(result
            .fetch_all_numeric()
            .map_err(|e| PdoException::from_dbal(&e))?
            .into_iter()
            .map(|row| row.values().cloned().collect())
            .collect())
    }
}
