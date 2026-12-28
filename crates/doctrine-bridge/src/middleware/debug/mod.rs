//! Port of the `Middleware\Debug` namespace: a DBAL driver middleware that
//! records each query (its SQL, parameters, types and duration, and whether
//! it ran on the primary database) in a [`DebugDataHolder`], and times it with a stopwatch.
//!
//! The wrappers follow the DBAL's own logging middleware: each holds the
//! abstract middleware it extends and delegates the methods it does not
//! change.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/Debug/Middleware.php Middleware/Debug/Driver.php

mod connection;
mod debug_data_holder;
mod query;
mod statement;

use std::sync::Arc;

pub use connection::Connection;
pub use debug_data_holder::DebugDataHolder;
use php2rs_compatibility_tools::value::PhpArray;
use php2rust_doctrine_dbal::driver::api::ExceptionConverter;
use php2rust_doctrine_dbal::driver::middleware::{
    AbstractDriverMiddleware, Middleware as MiddlewareInterface,
};
use php2rust_doctrine_dbal::driver::{
    BoxFuture, Connection as ConnectionInterface, Driver as DriverInterface, PlatformBox,
};
use php2rust_doctrine_dbal::{Exception, ServerVersionProvider};
use php2rust_doctrine_persistence::ConnectionRegistry;
pub use query::{Query, hrtime, parameter_type};
pub use statement::Statement;
use symfony_stopwatch::Stopwatch;

/// `final class Middleware implements Doctrine\DBAL\Driver\Middleware`.
#[derive(Clone)]
pub struct Middleware {
    debug_data_holder: Arc<DebugDataHolder>,
    stopwatch: Option<Arc<Stopwatch>>,
    connection_name: String,
    connection_registry: Option<Arc<dyn ConnectionRegistry>>,
}

impl std::fmt::Debug for Middleware {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Middleware")
            .field("connection_name", &self.connection_name)
            .finish_non_exhaustive()
    }
}

impl Middleware {
    /// `new Middleware($debugDataHolder, $stopwatch, $connectionName)`.
    #[must_use]
    pub fn new(
        debug_data_holder: Arc<DebugDataHolder>,
        stopwatch: Option<Arc<Stopwatch>>,
        connection_name: &str,
    ) -> Self {
        Self {
            debug_data_holder,
            stopwatch,
            connection_name: connection_name.to_owned(),
            connection_registry: None,
        }
    }

    /// The `$connectionRegistry` argument: with it, the data of a query
    /// tells whether it ran on the primary database.
    #[must_use]
    pub fn with_connection_registry(self, registry: Arc<dyn ConnectionRegistry>) -> Self {
        Self {
            connection_registry: Some(registry),
            ..self
        }
    }
}

impl MiddlewareInterface for Middleware {
    fn wrap(&self, driver: Arc<dyn DriverInterface>) -> Arc<dyn DriverInterface> {
        Arc::new(Driver {
            parent: AbstractDriverMiddleware::new(driver),
            debug_data_holder: Arc::clone(&self.debug_data_holder),
            stopwatch: self.stopwatch.clone(),
            connection_name: self.connection_name.clone(),
            connection_registry: self.connection_registry.clone(),
        })
    }
}

/// `final class Driver extends AbstractDriverMiddleware`.
pub struct Driver {
    parent: AbstractDriverMiddleware,
    debug_data_holder: Arc<DebugDataHolder>,
    stopwatch: Option<Arc<Stopwatch>>,
    connection_name: String,
    connection_registry: Option<Arc<dyn ConnectionRegistry>>,
}

impl Driver {
    /// `Driver::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\Middleware\\Debug\\Driver";
}

impl DriverInterface for Driver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn connect<'a>(
        &'a self,
        params: &'a PhpArray,
    ) -> BoxFuture<'a, Result<Arc<dyn ConnectionInterface>, Exception>> {
        Box::pin(async move {
            let connection = self.parent.connect(params).await?;

            Ok(Arc::new(Connection::new(
                connection,
                Arc::clone(&self.debug_data_holder),
                self.stopwatch.clone(),
                &self.connection_name,
                self.connection_registry.clone(),
            )) as Arc<dyn ConnectionInterface>)
        })
    }

    fn get_database_platform<'a>(
        &'a self,
        version_provider: &'a dyn ServerVersionProvider,
    ) -> BoxFuture<'a, Result<PlatformBox, Exception>> {
        self.parent.get_database_platform(version_provider)
    }

    fn get_exception_converter(&self) -> Arc<dyn ExceptionConverter> {
        self.parent.get_exception_converter()
    }
}
