//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\Backend\MysqlBackend.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/Backend/MysqlBackend.php

use php2rs_compatibility_tools::value::version::version_compare;
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_messenger::exception::Result;

use super::{BackendInterface, StoredMessage, insert_params, insert_sql, transport_exception};
use crate::sql::{SqlConnection, SqlTransaction, first_value};

/// The SQL of `MySQL` and `MariaDB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MysqlBackend;

/// The `(\d+\.\d+\.\d+)` before the first `-MariaDB` that has one.
fn mariadb_version(version: &str) -> Option<&str> {
    version.match_indices("-MariaDB").find_map(|(end, _)| {
        let before = &version[..end];
        let start = before
            .rfind(|c: char| !c.is_ascii_digit() && c != '.')
            .map_or(0, |i| {
                i + before[i..].chars().next().map_or(0, char::len_utf8)
            });
        let mut parts = before[start..].rsplitn(3, '.');
        let (patch, minor, rest) = (parts.next()?, parts.next()?, parts.next()?);
        let major = rest.rsplit('.').next()?;
        if patch.is_empty() || minor.is_empty() || major.is_empty() {
            return None;
        }
        Some(&before[end - patch.len() - minor.len() - major.len() - 2..])
    })
}

impl BackendInterface for MysqlBackend {
    fn get_now_expression(&self) -> &'static str {
        "CAST(ROUND(UNIX_TIMESTAMP(CURRENT_TIMESTAMP(3)) * 1000) AS SIGNED)"
    }

    fn get_claim_lock_sql(&self) -> &'static str {
        " FOR UPDATE SKIP LOCKED"
    }

    fn get_never_delivered_order_by(&self) -> &'static str {
        // MySQL sorts the messages when "delivered_at" is in the ORDER BY, although it is NULL for all of them
        "id ASC"
    }

    fn validate_version(&self, connection: &dyn SqlConnection) -> Result<()> {
        let version = first_value(connection.query("SELECT VERSION() AS version")?, "version")?;
        let Some(Value::String(version)) = version else {
            return Err(transport_exception(
                "Could not determine the MySQL server version.",
            ));
        };
        let version = version.to_string_lossy();
        if version.contains("MariaDB") {
            let Some(version) = mariadb_version(&version) else {
                return Err(transport_exception(
                    "Could not determine the MariaDB server version.",
                ));
            };
            if version_compare(version.as_bytes(), b"10.6.0") < 0 {
                return Err(transport_exception(
                    "AMPHP SQL requires MariaDB 10.6 or newer.",
                ));
            }

            return Ok(());
        }
        if version_compare(version.as_bytes(), b"8.0.1") < 0 {
            return Err(transport_exception(
                "AMPHP SQL requires MySQL 8.0.1 or newer.",
            ));
        }

        Ok(())
    }

    fn setup(&self, connection: &dyn SqlConnection, table: &str) -> Result<()> {
        connection
            .query(&format!(
                "CREATE TABLE IF NOT EXISTS {table} (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    body LONGTEXT NOT NULL,
    headers LONGTEXT NOT NULL,
    queue_name VARBINARY(190) NOT NULL,
    created_at BIGINT NOT NULL,
    available_at BIGINT NOT NULL,
    delivered_at BIGINT DEFAULT NULL,
    INDEX {table}_available_idx (queue_name, available_at, delivered_at, id)
) ENGINE=InnoDB"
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
        let result = transaction.execute(
            &insert_sql(table, self.get_now_expression(), 1),
            &insert_params(std::slice::from_ref(message), queue_name),
        )?;

        Ok(result.get_last_insert_id().unwrap_or_default())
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

        // MySQL tells the ID of the first row only
        Ok(Vec::new())
    }
}
