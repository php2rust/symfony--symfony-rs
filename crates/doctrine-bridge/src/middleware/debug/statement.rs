//! Port of `Middleware\Debug\Statement`: records each execution of a
//! prepared statement with its bound values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/Debug/Statement.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rust_doctrine_dbal::driver::middleware::AbstractStatementMiddleware;
use php2rust_doctrine_dbal::driver::{
    BoxFuture, Result as ResultInterface, Statement as StatementInterface,
};
use php2rust_doctrine_dbal::{Connection, Exception, ParameterType};
use symfony_stopwatch::Stopwatch;

use super::connection::{start_stopwatch, stop_stopwatch};
use super::query::parameter_type;
use super::{DebugDataHolder, Query};

/// `final class Statement extends AbstractStatementMiddleware`.
pub struct Statement {
    parent: AbstractStatementMiddleware,
    debug_data_holder: Arc<DebugDataHolder>,
    connection_name: String,
    stopwatch: Option<Arc<Stopwatch>>,
    query: Query,
}

impl Statement {
    /// `new Statement($statement, $debugDataHolder, $connectionName, $sql,
    /// $stopwatch, $connection)`.
    #[must_use]
    pub fn new(
        statement: Box<dyn StatementInterface>,
        debug_data_holder: Arc<DebugDataHolder>,
        connection_name: &str,
        sql: &str,
        stopwatch: Option<Arc<Stopwatch>>,
        connection: Option<Arc<Connection>>,
    ) -> Self {
        Self {
            parent: AbstractStatementMiddleware::new(statement),
            debug_data_holder,
            connection_name: connection_name.to_owned(),
            stopwatch,
            query: Query::with_connection(sql, connection),
        }
    }
}

impl StatementInterface for Statement {
    fn bind_value(
        &mut self,
        param: &Key,
        value: Value,
        r#type: ParameterType,
    ) -> Result<(), Exception> {
        self.query
            .set_value(param, value.clone(), parameter_type(r#type));
        self.parent.bind_value(param, value, r#type)
    }

    fn execute(&mut self) -> BoxFuture<'_, Result<Box<dyn ResultInterface>, Exception>> {
        Box::pin(async move {
            // clone to prevent variables by reference to change
            let mut query = self.query.clone();
            self.debug_data_holder
                .add_query(&self.connection_name, &query);
            start_stopwatch(self.stopwatch.as_deref());
            query.start();
            let result = self.parent.execute().await;
            query.stop();
            stop_stopwatch(self.stopwatch.as_deref());
            result
        })
    }
}
