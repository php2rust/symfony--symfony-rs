//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\Backend\SqliteBackend.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/Backend/SqliteBackend.php

use php2rs_compatibility_tools::value::version::version_compare;
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_messenger::exception::Result;

use super::{BackendInterface, StoredMessage, insert_params, insert_sql, transport_exception};
use crate::sql::{SqlConnection, SqlTransaction, first_value};

/// The SQL of `SQLite`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SqliteBackend;

impl BackendInterface for SqliteBackend {
    fn get_now_expression(&self) -> &'static str {
        "CAST(unixepoch('subsec') * 1000 AS INTEGER)"
    }

    fn get_claim_lock_sql(&self) -> &'static str {
        ""
    }

    fn get_never_delivered_order_by(&self) -> &'static str {
        "delivered_at ASC, id ASC"
    }

    fn validate_version(&self, connection: &dyn SqlConnection) -> Result<()> {
        let version = first_value(
            connection.query("SELECT sqlite_version() AS version")?,
            "version",
        )?;
        let Some(Value::String(version)) = version else {
            return Err(transport_exception(
                "Could not determine the SQLite version.",
            ));
        };
        if version_compare(version.as_bytes(), b"3.42.0") < 0 {
            return Err(transport_exception(
                "AMPHP SQL requires SQLite 3.42 or newer.",
            ));
        }

        Ok(())
    }

    fn setup(&self, connection: &dyn SqlConnection, table: &str) -> Result<()> {
        connection.query(&format!(
            "CREATE TABLE IF NOT EXISTS {table} (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    body TEXT NOT NULL,
    headers TEXT NOT NULL,
    queue_name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    available_at INTEGER NOT NULL,
    delivered_at INTEGER DEFAULT NULL
)"
        ))?;
        connection
            .query(&format!(
                "CREATE INDEX IF NOT EXISTS {table}_available_idx ON {table} (queue_name, available_at, delivered_at, id)"
            ))
            .map(drop)
    }

    fn insert(
        &self,
        transaction: &dyn SqlTransaction,
        table: &str,
        message: &StoredMessage,
        queue_name: &PhpString,
    ) -> Result<Value> {
        transaction.execute(
            &insert_sql(table, self.get_now_expression(), 1),
            &insert_params(std::slice::from_ref(message), queue_name),
        )?;

        Ok(
            first_value(transaction.query("SELECT last_insert_rowid() AS id")?, "id")?
                .unwrap_or_default(),
        )
    }

    fn insert_batch(
        &self,
        transaction: &dyn SqlTransaction,
        table: &str,
        messages: &[StoredMessage],
        queue_name: &PhpString,
    ) -> Result<Vec<Value>> {
        transaction.execute(
            &insert_sql(table, self.get_now_expression(), messages.len()),
            &insert_params(messages, queue_name),
        )?;

        // RETURNING yields the rows in an arbitrary order
        Ok(Vec::new())
    }
}
