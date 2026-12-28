//! Port of the `Middleware\IdleConnection` namespace: a DBAL driver
//! middleware that notes when each connection expires, and a kernel
//! listener that closes the expired connections at the start of a main
//! request.
//!
//! The `\ArrayObject` that the driver and the listener share is
//! [`ConnectionExpiries`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/IdleConnection/Driver.php

mod listener;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use listener::{CLASS as LISTENER_CLASS, Listener};
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::clock::time;
use php2rust_doctrine_dbal::driver::api::ExceptionConverter;
use php2rust_doctrine_dbal::driver::middleware::AbstractDriverMiddleware;
use php2rust_doctrine_dbal::driver::{
    BoxFuture, Connection as ConnectionInterface, Driver as DriverInterface, PlatformBox,
};
use php2rust_doctrine_dbal::{Exception, ServerVersionProvider};

/// The `\ArrayObject<string, int>` of connection name => expiry
/// timestamp, in insertion order. Clones share the same entries.
#[derive(Debug, Clone, Default)]
pub struct ConnectionExpiries(Arc<Mutex<Vec<(String, i64)>>>);

impl ConnectionExpiries {
    /// `new \ArrayObject($entries)`.
    #[must_use]
    pub fn new(entries: impl IntoIterator<Item = (String, i64)>) -> Self {
        let expiries = Self::default();
        for (name, expiry) in entries {
            expiries.offset_set(&name, expiry);
        }
        expiries
    }

    fn entries(&self) -> MutexGuard<'_, Vec<(String, i64)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$expiries[$name] = $expiry`.
    pub fn offset_set(&self, name: &str, expiry: i64) {
        let mut entries = self.entries();
        match entries.iter_mut().find(|(key, _)| key == name) {
            Some(entry) => entry.1 = expiry,
            None => entries.push((name.to_owned(), expiry)),
        }
    }

    /// `$expiries[$name] ?? null`.
    #[must_use]
    pub fn offset_get(&self, name: &str) -> Option<i64> {
        self.entries()
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, expiry)| *expiry)
    }

    /// `$expiries->offsetExists($name)`.
    #[must_use]
    pub fn offset_exists(&self, name: &str) -> bool {
        self.offset_get(name).is_some()
    }

    /// `$expiries->offsetUnset($name)`.
    pub fn offset_unset(&self, name: &str) {
        self.entries().retain(|(key, _)| key != name);
    }

    /// `$expiries->getArrayCopy()`.
    #[must_use]
    pub fn get_array_copy(&self) -> Vec<(String, i64)> {
        self.entries().clone()
    }
}

/// `final class Driver extends AbstractDriverMiddleware`.
pub struct Driver {
    parent: AbstractDriverMiddleware,
    connection_expiries: ConnectionExpiries,
    ttl: i64,
    connection_name: String,
}

impl Driver {
    /// `Driver::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\Middleware\\IdleConnection\\Driver";

    /// `new Driver($driver, $connectionExpiries, $ttl, $connectionName)`.
    #[must_use]
    pub fn new(
        driver: Arc<dyn DriverInterface>,
        connection_expiries: ConnectionExpiries,
        ttl: i64,
        connection_name: &str,
    ) -> Self {
        Self {
            parent: AbstractDriverMiddleware::new(driver),
            connection_expiries,
            ttl,
            connection_name: connection_name.to_owned(),
        }
    }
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
            let timestamp = time();
            let connection = self.parent.connect(params).await?;
            self.connection_expiries
                .offset_set(&self.connection_name, timestamp + self.ttl);

            Ok(connection)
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
