//! What the transport uses of `amphp/sql`: the interfaces
//! `Amp\Sql\SqlConnection`, `SqlTransaction` and `SqlResult`, its errors,
//! the configurations of its three drivers and their connection pools
//! (on the drivers of the Doctrine DBAL port).
//!
//! Upstream: none

mod config;
mod error;
mod pool;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_messenger::exception::Result;

pub use self::config::{
    ConnectContext, MysqlConfig, PostgresConfig, SqliteConfig, SqliteTransactionMode, TlsContext,
};
pub use self::error::{SqlError, SqlErrorClass};
pub use self::pool::SqlConnectionPool;

/// `Amp\Sql\SqlResult`: the rows of a statement.
pub trait SqlResult: Send {
    /// `fetchRow()`: the next row, `None` after the last one.
    ///
    /// # Errors
    ///
    /// An error of the driver.
    fn fetch_row(&mut self) -> Result<Option<PhpArray>>;

    /// `$result instanceof MysqlResult ? $result->getLastInsertId() : null`.
    fn get_last_insert_id(&self) -> Option<Value> {
        None
    }
}

/// `iterator_to_array($result, false)`.
///
/// # Errors
///
/// An error of the driver.
pub fn rows_of(mut result: Box<dyn SqlResult>) -> Result<Vec<PhpArray>> {
    let mut rows = Vec::new();
    while let Some(row) = result.fetch_row()? {
        rows.push(row);
    }
    Ok(rows)
}

/// `$result->fetchRow()[$column] ?? null`.
///
/// # Errors
///
/// An error of the driver.
pub fn first_value(mut result: Box<dyn SqlResult>, column: &str) -> Result<Option<Value>> {
    Ok(result
        .fetch_row()?
        .and_then(|row| row.get(&column.into()).cloned())
        .filter(|value| !value.is_null()))
}

/// `Amp\Sql\SqlExecutor`: runs statements.
pub trait SqlExecutor: Send + Sync {
    /// `query($sql)`.
    ///
    /// # Errors
    ///
    /// An error of the driver.
    fn query(&self, sql: &str) -> Result<Box<dyn SqlResult>>;

    /// `execute($sql, $params)`.
    ///
    /// # Errors
    ///
    /// An error of the driver.
    fn execute(&self, sql: &str, params: &[Value]) -> Result<Box<dyn SqlResult>>;
}

/// `Amp\Sql\SqlConnection`, which a connection pool is too.
pub trait SqlConnection: SqlExecutor {
    /// `beginTransaction()`.
    ///
    /// # Errors
    ///
    /// An error of the driver.
    fn begin_transaction(&self) -> Result<Box<dyn SqlTransaction>>;

    /// `onClose($onClose)`: runs `on_close` once the connection is closed.
    fn on_close(&self, on_close: Box<dyn FnOnce() + Send>);

    /// `close()`.
    fn close(&self);
}

/// `Amp\Sql\SqlTransaction`.
pub trait SqlTransaction: SqlExecutor {
    /// `commit()`.
    ///
    /// # Errors
    ///
    /// An error of the driver.
    fn commit(&self) -> Result<()>;

    /// `rollback()`.
    ///
    /// # Errors
    ///
    /// An error of the driver.
    fn rollback(&self) -> Result<()>;

    /// `isActive()`.
    fn is_active(&self) -> bool;
}
