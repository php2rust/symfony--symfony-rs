//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrinePostgreSqlNotifyIntegrationTest.php.
//!
//! The connections are on the pgsql driver, whose native connection is
//! the DBAL port's `PgSql` (`pg_send_query()`, `pg_get_result()`,
//! `pg_get_pid()`, `pg_consume_input()`, `pg_close()`). Needs
//! `POSTGRES_HOST` (user `postgres`, password `password`); skips without
//! it.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrinePostgreSqlNotifyIntegrationTest.php

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::dbal::{
    DbalConnection, DbalResult, SchemaManagerInterface, run,
};
use php2rs_rustfony_doctrine_messenger::transport::{ConnectionInterface, PostgreSqlConnection};
use php2rust_doctrine_dbal::driver::pgsql::PgSql;
use php2rust_doctrine_dbal::platforms::SharedPlatform;
use php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory;
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{Configuration, Connection, DriverManager, ParameterTypes};
use symfony_messenger::exception::Result;

use crate::support::{lock, map, serial};

const NOTIFY_DELAY_IN_SECONDS: f64 = 0.3;
const LONG_TIMEOUT_IN_MS: i64 = 10000;

/// `$driverConnection` and `$senderConnection`.
struct Fixture {
    driver_connection: Arc<Connection>,
    sender_connection: Arc<Connection>,
}

/// `setUp()`: two connections to `pgsql://postgres:password@$host`, or
/// `None` (the test skips) without `POSTGRES_HOST`.
fn set_up() -> Option<Fixture> {
    let Ok(host) = std::env::var("POSTGRES_HOST") else {
        eprintln!("skipped: Missing POSTGRES_HOST env variable");
        return None;
    };

    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));

    let params = DsnParser::new::<&str, &str>([])
        .parse(format!("pgsql://postgres:password@{host}").as_bytes())
        .unwrap();
    let connect =
        || Arc::new(DriverManager::get_connection(params.clone(), Some(config.clone())).unwrap());
    Some(Fixture {
        driver_connection: connect(),
        sender_connection: connect(),
    })
}

/// `getNativeConnection()`: the `PgSql\Connection` of the pgsql driver.
fn native_connection(connection: &Connection) -> Arc<Mutex<PgSql>> {
    run(connection.get_native_connection())
        .unwrap()
        .downcast::<Mutex<PgSql>>()
        .unwrap()
}

fn native(native: &Mutex<PgSql>) -> MutexGuard<'_, PgSql> {
    lock(native)
}

impl Fixture {
    /// `tearDown()`.
    fn tear_down(self) {
        use php2rust_doctrine_dbal::schema::AbstractSchemaManager as _;

        let sender = native_connection(&self.sender_connection);
        while native(&sender).get_result().unwrap().is_some() {}

        let schema_manager = run(self.sender_connection.create_schema_manager()).unwrap();
        run(schema_manager.drop_table("queue_table")).unwrap();
        self.sender_connection.close();
        self.driver_connection.close();
    }

    /// `createPostgreSqlConnection($getNotifyTimeout)`.
    fn create_postgre_sql_connection(&self, get_notify_timeout: i64) -> PostgreSqlConnection {
        let connection = PostgreSqlConnection::new(
            configuration(get_notify_timeout),
            Arc::clone(&self.driver_connection) as Arc<dyn DbalConnection>,
        );
        connection.setup().unwrap();

        connection
    }
}

fn configuration(get_notify_timeout: i64) -> PhpArray {
    map(vec![
        ("table_name", Value::from("queue_table")),
        ("get_notify_timeout", Value::Int(get_notify_timeout)),
    ])
}

/// `self::LONG_TIMEOUT_IN_MS / 2000`.
fn long_timeout_halved_in_seconds() -> f64 {
    f64::from(i32::try_from(LONG_TIMEOUT_IN_MS).unwrap()) / 2000.0
}

/// `assertWaitedForTheDelay($startedAt)`.
fn assert_waited_for_the_delay(started_at: Instant) {
    let elapsed = started_at.elapsed().as_secs_f64();

    assert!(elapsed >= NOTIFY_DELAY_IN_SECONDS - 0.05, "{elapsed}");
    assert!(elapsed < long_timeout_halved_in_seconds(), "{elapsed}");
}

#[test]
fn testWaitForNotifyWakesUpOnNotify() {
    let _serial = serial();
    let Some(fixture) = set_up() else {
        return;
    };
    let connection = fixture.create_postgre_sql_connection(LONG_TIMEOUT_IN_MS);
    connection.listen(true).unwrap();

    let started_at = Instant::now();
    let sender = native_connection(&fixture.sender_connection);
    native(&sender)
        .send_query(&format!(
            "SELECT pg_sleep({NOTIFY_DELAY_IN_SECONDS:.6}); SELECT pg_notify('queue_table', 'default')"
        ))
        .unwrap();

    assert!(
        connection
            .wait_for_notify(LONG_TIMEOUT_IN_MS, None)
            .unwrap()
    );
    assert_waited_for_the_delay(started_at);

    drop(connection);
    fixture.tear_down();
}

#[test]
fn testWaitForNotifyTimesOutWithoutNotify() {
    let _serial = serial();
    let Some(fixture) = set_up() else {
        return;
    };
    let connection = fixture.create_postgre_sql_connection(LONG_TIMEOUT_IN_MS);

    let started_at = Instant::now();

    #[expect(
        clippy::cast_possible_truncation,
        reason = "upstream's (int) of a whole number of milliseconds"
    )]
    let timeout_ms = (NOTIFY_DELAY_IN_SECONDS * 1000.0) as i64;
    assert!(!connection.wait_for_notify(timeout_ms, None).unwrap());
    assert_waited_for_the_delay(started_at);

    drop(connection);
    fixture.tear_down();
}

#[test]
fn testWaitForNotifyDoesNotWaitForANotifyReceivedBeforeTheWait() {
    let _serial = serial();
    let Some(fixture) = set_up() else {
        return;
    };
    let connection = fixture.create_postgre_sql_connection(LONG_TIMEOUT_IN_MS);
    connection.listen(true).unwrap();

    run(fixture.sender_connection.execute_statement(
        "SELECT pg_notify('queue_table', 'default')",
        &PhpArray::new(),
        &ParameterTypes::new(),
    ))
    .unwrap();
    std::thread::sleep(Duration::from_millis(100));

    let started_at = Instant::now();

    assert!(
        connection
            .wait_for_notify(LONG_TIMEOUT_IN_MS, None)
            .unwrap()
    );
    assert!(started_at.elapsed().as_secs_f64() < long_timeout_halved_in_seconds());

    drop(connection);
    fixture.tear_down();
}

/// The anonymous subclass of `Connection` whose `executeStatement()` calls
/// `$afterListen` after a `LISTEN`.
struct AfterListenConnection {
    inner: Arc<Connection>,
    after_listen: Box<dyn Fn() + Send + Sync>,
}

impl DbalConnection for AfterListenConnection {
    fn get_database_platform(&self) -> Result<SharedPlatform> {
        DbalConnection::get_database_platform(&*self.inner)
    }

    fn get_configuration(&self) -> &Configuration {
        DbalConnection::get_configuration(&*self.inner)
    }

    fn begin_transaction(&self) -> Result<()> {
        DbalConnection::begin_transaction(&*self.inner)
    }

    fn commit(&self) -> Result<()> {
        DbalConnection::commit(&*self.inner)
    }

    fn roll_back(&self) -> Result<()> {
        DbalConnection::roll_back(&*self.inner)
    }

    fn is_transaction_active(&self) -> bool {
        DbalConnection::is_transaction_active(&*self.inner)
    }

    fn is_connected(&self) -> bool {
        DbalConnection::is_connected(&*self.inner)
    }

    fn close(&self) {
        DbalConnection::close(&*self.inner);
    }

    fn execute_query(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Box<dyn DbalResult>> {
        DbalConnection::execute_query(&*self.inner, sql, params, types)
    }

    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<i64> {
        let result = DbalConnection::execute_statement(&*self.inner, sql, params, types)?;

        if sql.starts_with("LISTEN") {
            (self.after_listen)();
        }

        Ok(result)
    }

    fn fetch_first_column(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Vec<Value>> {
        DbalConnection::fetch_first_column(&*self.inner, sql, params, types)
    }

    fn fetch_one(&self, sql: &str) -> Result<Option<Value>> {
        DbalConnection::fetch_one(&*self.inner, sql)
    }

    fn last_insert_id(&self) -> Result<Value> {
        DbalConnection::last_insert_id(&*self.inner)
    }

    fn insert(&self, table: &str, data: &PhpArray, types: &ParameterTypes) -> Result<i64> {
        DbalConnection::insert(&*self.inner, table, data, types)
    }

    fn delete(&self, table: &str, criteria: &PhpArray) -> Result<i64> {
        DbalConnection::delete(&*self.inner, table, criteria)
    }

    fn create_schema_manager(&self) -> Result<Box<dyn SchemaManagerInterface + '_>> {
        DbalConnection::create_schema_manager(&*self.inner)
    }

    fn get_notify(&self, timeout_ms: i64) -> Result<Option<PhpArray>> {
        DbalConnection::get_notify(&*self.inner, timeout_ms)
    }

    fn supports_notify(&self) -> bool {
        DbalConnection::supports_notify(&*self.inner)
    }
}

#[test]
fn testWaitForNotifyReturnsFalseWhenTheConnectionIsLostBeforeTheWait() {
    let _serial = serial();
    let Some(fixture) = set_up() else {
        return;
    };
    let driver_connection = Arc::new(
        DriverManager::get_connection(
            fixture.driver_connection.get_params().clone(),
            Some(fixture.driver_connection.get_configuration().clone()),
        )
        .unwrap(),
    );
    let after_listen = {
        let driver_connection = Arc::clone(&driver_connection);
        let sender_connection = Arc::clone(&fixture.sender_connection);
        move || {
            let native_connection = native_connection(&driver_connection);
            let pid = native(&native_connection).get_pid().unwrap();
            run(sender_connection.execute_statement(
                &format!("SELECT pg_terminate_backend({pid}, 5000)"),
                &PhpArray::new(),
                &ParameterTypes::new(),
            ))
            .unwrap();
            std::thread::sleep(Duration::from_millis(100));
            // Takes the FATAL of the server out of the socket, so that the next read of libpq finds it closed
            native(&native_connection).consume_input().unwrap();
        }
    };
    let driver_connection = Arc::new(AfterListenConnection {
        inner: driver_connection,
        after_listen: Box::new(after_listen),
    });

    let connection = PostgreSqlConnection::new(
        configuration(LONG_TIMEOUT_IN_MS),
        driver_connection as Arc<dyn DbalConnection>,
    );
    connection.setup().unwrap();

    let started_at = Instant::now();

    assert!(
        !connection
            .wait_for_notify(LONG_TIMEOUT_IN_MS, None)
            .unwrap()
    );
    assert!(started_at.elapsed().as_secs_f64() < long_timeout_halved_in_seconds());

    drop(connection);
    fixture.tear_down();
}

#[test]
fn testDestructDoesNotThrowWhenTheNativeConnectionIsAlreadyClosed() {
    let _serial = serial();
    let Some(fixture) = set_up() else {
        return;
    };
    let connection = fixture.create_postgre_sql_connection(1);
    connection.get(1).unwrap();
    connection.get(1).unwrap();
    assert!(connection.is_listening());

    native(&native_connection(&fixture.driver_connection))
        .close()
        .unwrap();
    connection.destruct();

    assert!(!connection.is_listening());

    // DBAL closes the native connection once more when it releases its driver connection
    fixture.driver_connection.close();

    drop(connection);
    fixture.tear_down();
}
