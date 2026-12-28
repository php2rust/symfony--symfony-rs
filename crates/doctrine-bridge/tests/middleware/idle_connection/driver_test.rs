//! Port of `DriverTest`. The driver mock hands out a real in-memory
//! `SQLite` connection and counts its `connect()` calls.
//!
//! Upstream: symfony/doctrine-bridge Tests/Middleware/IdleConnection/DriverTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use php2rs_rustfony_doctrine_bridge::middleware::idle_connection::{ConnectionExpiries, Driver};
use php2rust_doctrine_dbal::driver::api::ExceptionConverter;
use php2rust_doctrine_dbal::driver::{
    BoxFuture, Connection as ConnectionInterface, Driver as DriverInterface, PlatformBox,
    pdo_sqlite,
};
use php2rust_doctrine_dbal::{Exception, ServerVersionProvider};
use php2rust_doctrine_orm::run_now::run_now;
use rstest::rstest;

/// `$this->createMock(DriverInterface::class)` whose `connect()` returns
/// a connection stub.
struct DriverMock {
    sqlite: pdo_sqlite::Driver,
    calls: AtomicUsize,
    connection: Mutex<Option<Arc<dyn ConnectionInterface>>>,
}

impl DriverMock {
    fn new() -> Self {
        Self {
            sqlite: pdo_sqlite::Driver::new(),
            calls: AtomicUsize::new(0),
            connection: Mutex::new(None),
        }
    }
}

impl DriverInterface for DriverMock {
    fn class(&self) -> &'static str {
        "Doctrine\\DBAL\\Driver"
    }

    fn connect<'a>(
        &'a self,
        _params: &'a PhpArray,
    ) -> BoxFuture<'a, Result<Arc<dyn ConnectionInterface>, Exception>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let mut params = PhpArray::new();
            params.insert("memory", Value::Bool(true));
            let connection = self.sqlite.connect(&params).await?;
            *self
                .connection
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&connection));
            Ok(connection)
        })
    }

    fn get_database_platform<'a>(
        &'a self,
        version_provider: &'a dyn ServerVersionProvider,
    ) -> BoxFuture<'a, Result<PlatformBox, Exception>> {
        self.sqlite.get_database_platform(version_provider)
    }

    fn get_exception_converter(&self) -> Arc<dyn ExceptionConverter> {
        self.sqlite.get_exception_converter()
    }
}

/// `#[Group('time-sensitive')]`: the clock stands still.
#[rstest]
fn testConnect() {
    let _clock = clock::mock(1_765_000_000);
    let driver_mock = Arc::new(DriverMock::new());
    let connection_expiries = ConnectionExpiries::default();

    let driver = Driver::new(
        Arc::clone(&driver_mock) as Arc<dyn DriverInterface>,
        connection_expiries.clone(),
        60,
        "default",
    );
    let connection = run_now(async { Ok(driver.connect(&PhpArray::new()).await) })
        .unwrap()
        .unwrap();

    let connection_mock = driver_mock
        .connection
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap();
    assert_eq!(
        (
            driver_mock.calls.load(Ordering::SeqCst),
            Arc::ptr_eq(&connection_mock, &connection),
            connection_expiries.offset_exists("default"),
            connection_expiries.offset_get("default"),
        ),
        (1, true, true, Some(clock::time() + 60)),
    );
}
