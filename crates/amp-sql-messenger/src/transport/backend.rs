//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\Backend\BackendInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/Backend/BackendInterface.php

mod mysql_backend;
mod postgres_backend;
mod sqlite_backend;

pub use mysql_backend::MysqlBackend;
use php2rs_compatibility_tools::value::{PhpString, Value};
pub use postgres_backend::PostgresBackend;
pub use sqlite_backend::SqliteBackend;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};

use crate::sql::{SqlConnection, SqlTransaction};

/// A message as it is stored: its body, its headers and its delay in
/// milliseconds.
pub type StoredMessage = (String, String, i64);

/// The SQL of a database.
pub trait BackendInterface: Send + Sync {
    /// `getNowExpression()`.
    fn get_now_expression(&self) -> &'static str;

    /// `getClaimLockSql()`.
    fn get_claim_lock_sql(&self) -> &'static str;

    /// Returns the order of the never-delivered messages that have the same "`available_at`", written so that the
    /// database reads them in the order of the index.
    fn get_never_delivered_order_by(&self) -> &'static str;

    /// `validateVersion($connection)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` for a server that is too old, or whose
    /// version is not known.
    fn validate_version(&self, connection: &dyn SqlConnection) -> Result<()>;

    /// `setup($connection, $table)`.
    ///
    /// # Errors
    ///
    /// An error of the database.
    fn setup(&self, connection: &dyn SqlConnection, table: &str) -> Result<()>;

    /// Returns the inserted message ID as provided by the driver; the caller
    /// validates and normalizes it.
    ///
    /// # Errors
    ///
    /// An error of the database.
    fn insert(
        &self,
        transaction: &dyn SqlTransaction,
        table: &str,
        message: &StoredMessage,
        queue_name: &PhpString,
    ) -> Result<Value>;

    /// Inserts several messages with one statement and returns their IDs as provided by the driver, in the order of
    /// the messages, or an empty list when the driver cannot tell the ID of each row.
    ///
    /// # Errors
    ///
    /// An error of the database.
    fn insert_batch(
        &self,
        transaction: &dyn SqlTransaction,
        table: &str,
        messages: &[StoredMessage],
        queue_name: &PhpString,
    ) -> Result<Vec<Value>>;
}

/// `new TransportException($message)`.
fn transport_exception(message: &str) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message).into_throwable()
}

/// The `INSERT` of `count` messages, without what follows its rows.
fn insert_sql(table: &str, now: &str, count: usize) -> String {
    let values = vec![format!("(?, ?, ?, {now}, {now} + ?)"); count].join(", ");
    format!(
        "INSERT INTO {table} (body, headers, queue_name, created_at, available_at) VALUES {values}"
    )
}

/// The parameters of [`insert_sql()`].
fn insert_params(messages: &[StoredMessage], queue_name: &PhpString) -> Vec<Value> {
    messages
        .iter()
        .flat_map(|(body, headers, delay)| {
            [
                Value::from(body.as_str()),
                Value::from(headers.as_str()),
                Value::String(queue_name.clone()),
                Value::Int(*delay),
            ]
        })
        .collect()
}
