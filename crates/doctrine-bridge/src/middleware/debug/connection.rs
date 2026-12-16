//! Port of `Middleware\Debug\Connection`: records the queries, the
//! statements and the transaction commands of a connection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/Debug/Connection.php

use std::future::Future;
use std::sync::Arc;

use php_value::{PhpString, Value};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_dbal::driver::middleware::AbstractConnectionMiddleware;
use php2rust_doctrine_dbal::driver::{
    BoxFuture, Connection as ConnectionInterface, NativeConnection, Result,
    Statement as DriverStatement,
};
use symfony_stopwatch::Stopwatch;

use super::{DebugDataHolder, Query, Statement};

/// `final class Connection extends AbstractConnectionMiddleware`.
#[expect(clippy::struct_field_names, reason = "upstream's $connectionName")]
pub struct Connection {
    parent: AbstractConnectionMiddleware,
    debug_data_holder: Arc<DebugDataHolder>,
    stopwatch: Option<Arc<Stopwatch>>,
    connection_name: String,
}

impl Connection {
    /// `new Connection($connection, $debugDataHolder, $stopwatch,
    /// $connectionName)`.
    #[must_use]
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        debug_data_holder: Arc<DebugDataHolder>,
        stopwatch: Option<Arc<Stopwatch>>,
        connection_name: &str,
    ) -> Self {
        Self {
            parent: AbstractConnectionMiddleware::new(connection),
            debug_data_holder,
            stopwatch,
            connection_name: connection_name.to_owned(),
        }
    }

    /// Adds the query, then runs `run` between `$query->start()` and
    /// `$query->stop()`, timed by the stopwatch (`try ... finally`).
    async fn record<T>(
        &self,
        sql: &str,
        run: impl Future<Output = std::result::Result<T, Exception>>,
    ) -> std::result::Result<T, Exception> {
        let mut query = Query::new(sql);
        self.debug_data_holder
            .add_query(&self.connection_name, &query);
        start_stopwatch(self.stopwatch.as_deref());
        query.start();
        let result = run.await;
        query.stop();
        stop_stopwatch(self.stopwatch.as_deref());
        result
    }
}

/// `$this->stopwatch?->start('doctrine', 'doctrine')`.
pub(super) fn start_stopwatch(stopwatch: Option<&Stopwatch>) {
    if let Some(stopwatch) = stopwatch {
        stopwatch.start("doctrine", Some("doctrine"));
    }
}

/// `$this->stopwatch?->stop('doctrine')`.
pub(super) fn stop_stopwatch(stopwatch: Option<&Stopwatch>) {
    if let Some(stopwatch) = stopwatch {
        // The event was started just before.
        let _ = stopwatch.stop("doctrine");
    }
}

impl ConnectionInterface for Connection {
    fn prepare<'a>(
        &'a self,
        sql: &'a str,
    ) -> BoxFuture<'a, std::result::Result<Box<dyn DriverStatement>, Exception>> {
        Box::pin(async move {
            Ok(Box::new(Statement::new(
                self.parent.prepare(sql).await?,
                Arc::clone(&self.debug_data_holder),
                &self.connection_name,
                sql,
                self.stopwatch.clone(),
            )) as Box<dyn DriverStatement>)
        })
    }

    fn query<'a>(
        &'a self,
        sql: &'a str,
    ) -> BoxFuture<'a, std::result::Result<Box<dyn Result>, Exception>> {
        Box::pin(self.record(sql, self.parent.query(sql)))
    }

    fn quote(&self, value: &[u8]) -> PhpString {
        self.parent.quote(value)
    }

    fn exec<'a>(&'a self, sql: &'a str) -> BoxFuture<'a, std::result::Result<i64, Exception>> {
        Box::pin(self.record(sql, self.parent.exec(sql)))
    }

    fn last_insert_id(&self) -> BoxFuture<'_, std::result::Result<Value, Exception>> {
        self.parent.last_insert_id()
    }

    fn begin_transaction(&self) -> BoxFuture<'_, std::result::Result<(), Exception>> {
        Box::pin(self.record("\"START TRANSACTION\"", self.parent.begin_transaction()))
    }

    fn commit(&self) -> BoxFuture<'_, std::result::Result<(), Exception>> {
        Box::pin(self.record("\"COMMIT\"", self.parent.commit()))
    }

    fn roll_back(&self) -> BoxFuture<'_, std::result::Result<(), Exception>> {
        Box::pin(self.record("\"ROLLBACK\"", self.parent.roll_back()))
    }

    fn get_server_version(&self) -> BoxFuture<'_, std::result::Result<String, Exception>> {
        self.parent.get_server_version()
    }

    fn get_native_connection(&self) -> NativeConnection {
        self.parent.get_native_connection()
    }
}
