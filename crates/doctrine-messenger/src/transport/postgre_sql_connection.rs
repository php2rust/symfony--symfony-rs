//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\PostgreSqlConnection.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/PostgreSqlConnection.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::ParameterTypes;
use php2rust_doctrine_dbal::driver::pgsql::{PGSQL_ASSOC, PGSQL_CONNECTION_OK, PgSql};
use php2rust_doctrine_dbal::schema::Schema;
use symfony_messenger::exception::Result;

use super::connection::{
    Connection, ConnectionInterface, ExecuteStatement, NewMessage, default_options, get, now_ms,
    string_of,
};
use super::dbal::{DbalConnection, DbalThrowable};

/// `PostgreSqlConnection::DEFAULT_OPTIONS`.
///
/// * `check_delayed_interval`: the interval to check for delayed
///   messages, in milliseconds. 0 disables checks. Default: 60000.
/// * `get_notify_timeout`: the maximum time
///   `PostgreSqlNotifyOnIdleListener` waits for a NOTIFY while the worker
///   is idle, in milliseconds. 0 disables waiting. Default: 60000.
pub fn postgre_sql_default_options() -> Vec<(&'static str, Value)> {
    let mut options = default_options();
    options.push(("check_delayed_interval", Value::Int(60000)));
    options.push(("get_notify_timeout", Value::Int(60000)));
    options
}

/// The Doctrine connection of PostgreSQL, which uses LISTEN/NOTIFY.
pub struct PostgreSqlConnection {
    inner: Connection,
    listening: AtomicBool,
    notify_handled_externally: AtomicBool,
}

impl PostgreSqlConnection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\PostgreSqlConnection";

    /// `new PostgreSqlConnection($configuration, $driverConnection)`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "upstream's constructor takes the configuration array by value"
    )]
    pub fn new(configuration: PhpArray, driver_connection: Arc<dyn DbalConnection>) -> Self {
        Self {
            inner: Connection::with_defaults(
                &configuration,
                driver_connection,
                &postgre_sql_default_options(),
            ),
            listening: AtomicBool::new(false),
            notify_handled_externally: AtomicBool::new(false),
        }
    }

    /// `PostgreSqlConnection::buildConfiguration($dsn, $options)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid DSN, option value or
    /// unknown option.
    pub fn build_configuration(dsn: &str, options: &PhpArray) -> Result<PhpArray> {
        Connection::build_configuration_with(dsn, options, &postgre_sql_default_options())
    }

    /// `isListening()`.
    pub fn is_listening(&self) -> bool {
        self.listening.load(Ordering::Relaxed)
    }

    /// `getDriverConnection()`.
    pub fn get_driver_connection(&self) -> &Arc<dyn DbalConnection> {
        self.inner.driver_connection()
    }

    fn execute(&self, sql: &str) -> Result<i64> {
        self.inner
            .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
    }

    /// `LISTEN "<table_name>"`. This is secure because the table name must
    /// be a valid identifier:
    /// <https://www.postgresql.org/docs/current/sql-syntax-lexical.html#SQL-SYNTAX-IDENTIFIERS>
    fn listen_sql(&self) -> String {
        format!("LISTEN \"{}\"", self.inner.option("table_name"))
    }

    /// `listen($registerOnDatabase)`: registers a LISTEN on the PostgreSQL
    /// connection for the configured table, and disables the LISTEN/NOTIFY
    /// wait in `get()`, assuming an external listener (e.g.
    /// `PostgreSqlNotifyOnIdleListener`) handles it.
    ///
    /// When `register_on_database` is false, only marks `get()` as
    /// externally handled.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    pub fn listen(&self, register_on_database: bool) -> Result<()> {
        if register_on_database {
            self.execute(&self.listen_sql())?;
            self.listening.store(true, Ordering::Relaxed);
        }
        self.notify_handled_externally
            .store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Whether `notification` is for this table and one of `queue_names`.
    fn is_for(&self, notification: &PhpArray, queue_names: &[String]) -> bool {
        let field = |key: &str| notification.get(&Key::from(key)).map(string_of);
        field("message").as_deref() == Some(self.inner.option("table_name").as_str())
            && field("payload").is_some_and(|payload| queue_names.contains(&payload))
    }

    /// `waitForNotify($timeoutMs, $queueNames)`: blocks until a NOTIFY is
    /// received or the timeout expires. `true` if a notification was
    /// received for one of the queues (the queue of this connection by
    /// default).
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    pub fn wait_for_notify(&self, timeout_ms: i64, queue_names: Option<&[String]>) -> Result<bool> {
        self.listen(true)?;

        let own = [self.inner.option("queue_name")];
        let queue_names = queue_names.unwrap_or(&own);
        let mut notified = false;
        let mut timeout_ms = timeout_ms;

        // one NOTIFY is sent per inserted message: after the first one, drain the ones that queued up while the worker was busy, so that they don't end the next waits at once
        while let Some(notification) = self.get_driver_connection().get_notify(timeout_ms)? {
            timeout_ms = 0;
            notified = notified || self.is_for(&notification, queue_names);
        }

        Ok(notified)
    }

    /// `unlisten()`.
    fn unlisten(&self) -> Result<()> {
        if !self.listening.swap(false, Ordering::Relaxed) {
            return Ok(());
        }

        // when the connection is closed, its LISTEN is gone too: do not reconnect just to UNLISTEN
        if self.get_driver_connection().is_connected() {
            self.execute(&format!("UNLISTEN \"{}\"", self.inner.option("table_name")))?;
        }
        Ok(())
    }
}

impl PostgreSqlConnection {
    /// `__destruct()`: drops the LISTEN, unless the connection is broken
    /// or closed (a broken or closed connection does not keep its LISTEN).
    /// Dropping the connection calls it.
    pub fn destruct(&self) {
        let _ = self.unlisten();
    }
}

impl Drop for PostgreSqlConnection {
    fn drop(&mut self) {
        self.destruct();
    }
}

/// `getPgSqlNotification($connection, $timeoutMs)`: the next notification
/// of the pgsql driver's native connection, waiting up to `timeout_ms` for
/// one; `None` for `false`.
///
/// # Errors
///
/// The `Error` of a closed connection.
pub(crate) fn get_pg_sql_notification(
    connection: &Mutex<PgSql>,
    timeout_ms: i64,
) -> Result<Option<PhpArray>> {
    let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(notification) = connection
        .get_notify(PGSQL_ASSOC)
        .map_err(DbalThrowable::throwable)?
    {
        return Ok(Some(notification));
    }

    // stream_select() throws a ValueError on the socket of a connection that libpq already dropped
    if connection
        .connection_status()
        .map_err(DbalThrowable::throwable)?
        != PGSQL_CONNECTION_OK
    {
        return Ok(None);
    }

    // A signal interrupts the wait with a warning: the worker handles the signal right after
    let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
    connection
        .wait_for_socket(timeout)
        .map_err(DbalThrowable::throwable)?;

    connection
        .get_notify(PGSQL_ASSOC)
        .map_err(DbalThrowable::throwable)
}

impl ConnectionInterface for PostgreSqlConnection {
    fn reset(&self) {
        self.inner.reset();
        let _ = self.unlisten();
    }

    fn get_configuration(&self) -> PhpArray {
        self.inner.get_configuration()
    }

    fn send(&self, body: &PhpString, headers: &Value, delay: i64) -> Result<String> {
        self.inner.send(body, headers, delay)
    }

    fn send_batch(&self, messages: &[(Key, NewMessage)]) -> Result<Vec<(Key, String)>> {
        self.inner.send_batch(messages)
    }

    fn close_if_disconnected(&self) -> Result<bool> {
        if !self.inner.close_if_disconnected()? {
            return Ok(false);
        }

        // The LISTEN died with the connection: it is registered again by the next get() or waitForNotify(), and unlisten() must not try to reach a server that may still be down
        self.listening.store(false, Ordering::Relaxed);

        Ok(true)
    }

    fn get(&self, fetch_size: i64) -> Result<Option<Vec<PhpArray>>> {
        let queue_emptied_at = self.inner.queue_emptied_at();
        let (true, Some(queue_emptied_at)) = (
            !self.notify_handled_externally.load(Ordering::Relaxed),
            queue_emptied_at,
        ) else {
            return self.inner.get(fetch_size);
        };

        // Fallback: when no external listener handles LISTEN/NOTIFY, only collect the
        // notifications that already arrived. Waiting for one is up to
        // PostgreSqlNotifyOnIdleListener, which knows how long the worker can afford to
        // block, while get() is called for a single receiver of that worker.
        self.execute(&self.listen_sql())?;

        self.listening.store(true, Ordering::Relaxed);

        let notification = self.get_driver_connection().get_notify(0)?;
        let configuration = self.inner.get_configuration();
        let check_delayed_interval = get(&configuration, "check_delayed_interval")
            .map_or(0.0, php2rs_compatibility_tools::value::ops::to_float);
        let own = [self.inner.option("queue_name")];
        if
        // no notifications, or for another table or queue
        !notification.is_some_and(|n| self.is_for(&n, &own))
            // delayed messages
            && now_ms() - queue_emptied_at < check_delayed_interval
        {
            std::thread::sleep(Duration::from_millis(1));

            return Ok(None);
        }

        self.inner.get(fetch_size)
    }

    fn ack(&self, id: &str) -> Result<bool> {
        self.inner.ack(id)
    }

    fn reject(&self, id: &str) -> Result<bool> {
        self.inner.reject(id)
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.inner.keepalive(id, seconds)
    }

    fn setup(&self) -> Result<()> {
        self.inner.setup()
    }

    fn get_message_count(&self) -> Result<i64> {
        self.inner.get_message_count()
    }

    fn find_all(&self, limit: Option<i64>) -> Result<Vec<PhpArray>> {
        self.inner.find_all(limit)
    }

    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<PhpArray>> + '_> {
        Box::new(self.inner.find_all_in_batches())
    }

    fn find(&self, id: &Value) -> Result<Option<PhpArray>> {
        self.inner.find(id)
    }

    fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &dyn DbalConnection,
        is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> bool,
    ) -> Result<Schema> {
        self.inner
            .configure_schema(schema, for_connection, is_same_database)
    }
}
