//! PHP's `\PDO` and `\PDOStatement`, the part the PDO stores call
//! (features `pdo` and `postgresql`).
//!
//! [`PdoInterface`] is what `PdoStore` and `PostgreSqlStore` call on a
//! `\PDO`; [`Pdo`] implements it over the driver-level connections of the
//! Doctrine DBAL port (`php2rust-doctrine-dbal`): `pdo_sqlite` and
//! `pdo_pgsql`, whose calls finish when they are first polled, so the
//! stores stay synchronous. Another driver gives PHP's `PDOException`
//! "could not find driver". A test can give a store its own
//! [`PdoInterface`], as upstream's tests give a mock of `\PDO`.
//!
//! Errors are [`PdoException`]s: PHP's message (`SQLSTATE[42P01]: ...`),
//! the SQLSTATE and the driver's code (`errorInfo`).
//!
//! Upstream: none

use std::fmt;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};

use php_value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::ParameterType;
use php2rust_doctrine_dbal::driver::{
    Connection as DriverConnection, Driver as _, Result as DriverResult,
    Statement as DriverStatement,
};

/// `PDO::ERRMODE_EXCEPTION`.
pub const ERRMODE_EXCEPTION: i64 = 2;
/// `PDO::ERRMODE_SILENT`, PHP's default before 8.0 (and what a mock gives
/// without a map).
pub const ERRMODE_SILENT: i64 = 0;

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
}

/// Runs a call of the DBAL driver, which finishes when it is first polled.
fn now<F: Future>(future: F) -> PdoResult<F::Output> {
    match pin!(future)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => Ok(output),
        Poll::Pending => Err(PdoException::new("the PDO driver did not answer at once")),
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
}

impl fmt::Debug for Pdo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PDO")
            .field("driver", &self.driver)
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
    /// "could not find driver" for a driver other than `sqlite` and
    /// `pgsql`, or the error of connecting.
    pub fn new(dsn: &str, username: Option<&str>, password: Option<&str>) -> PdoResult<Self> {
        let Some((driver, rest)) = dsn.split_once(':') else {
            return Err(PdoException::new("invalid data source name"));
        };
        let (driver, connection) = match driver {
            "sqlite" => {
                let mut params = PhpArray::new();
                params.insert(Key::from("path"), Value::from(rest));
                let connection =
                    run(php2rust_doctrine_dbal::driver::pdo_sqlite::Driver.connect(&params))?;
                ("sqlite", connection)
            }
            "pgsql" => {
                let mut params = dsn_params(rest);
                if let Some(username) = username {
                    params.insert(Key::from("user"), Value::from(username));
                }
                if let Some(password) = password {
                    params.insert(Key::from("password"), Value::from(password));
                }
                let connection =
                    run(php2rust_doctrine_dbal::driver::pdo_pgsql::Driver::new().connect(&params))?;
                ("pgsql", connection)
            }
            _ => return Err(PdoException::new("could not find driver")),
        };
        Ok(Self {
            connection,
            driver,
            in_transaction: Arc::new(AtomicBool::new(false)),
        })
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
        ERRMODE_EXCEPTION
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
}
