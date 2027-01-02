//! Shared setup of the PDO and Doctrine DBAL store tests: the temporary
//! SQLite files, `POSTGRES_HOST`, `MYSQL_HOST`, and the locks that run the tests of one
//! database one at a time (they share its table and key names, as
//! PHPUnit runs them in order).
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_lock::pdo::{
    ERRMODE_EXCEPTION, Pdo, PdoInterface, PdoResult, PdoStatementInterface,
};
use php2rs_rustfony_lock::php;
use php2rust_doctrine_dbal::connections::PrimaryReadReplicaConnection;
use php2rust_doctrine_dbal::{Connection, DriverManager};

use crate::mysql_daylight_saving_time_test_trait::MysqlParams;

/// `tempnam(sys_get_temp_dir(), $prefix)`: a new empty file.
pub fn tempnam(prefix: &str) -> String {
    let dir = std::env::temp_dir();
    loop {
        let path = dir.join(format!("{prefix}{:x}", php::random_int(0, i64::MAX)));
        if std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .is_ok()
        {
            return path.to_string_lossy().into_owned();
        }
    }
}

/// `getenv('POSTGRES_HOST')`; `None` (the test skips) without it.
pub fn postgres_host() -> Option<String> {
    let host = std::env::var("POSTGRES_HOST")
        .ok()
        .filter(|h| !h.is_empty());
    if host.is_none() {
        eprintln!("skipped: Missing POSTGRES_HOST env variable");
    }
    host
}

/// `getenv('MYSQL_HOST')`, `getenv('MYSQL_USERNAME') ?: 'root'` and
/// `getenv('MYSQL_PASSWORD') ?: ''`; `None` (the test skips) without
/// `MYSQL_HOST`.
pub fn mysql_params(dbname: &'static str) -> Option<MysqlParams> {
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let Some(host) = env("MYSQL_HOST") else {
        eprintln!("skipped: Missing MYSQL_HOST env variable");
        return None;
    };
    Some(MysqlParams {
        host,
        user: env("MYSQL_USERNAME").unwrap_or_else(|| "root".to_owned()),
        password: env("MYSQL_PASSWORD").unwrap_or_default(),
        dbname,
    })
}

/// Runs the tests that use the MySQL server one at a time.
pub fn mysql_guard() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    GUARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs the tests that use the PostgreSQL server one at a time.
pub fn postgres_guard() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    GUARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A lock for the tests of one test class.
pub fn class_guard(guard: &'static Mutex<()>) -> MutexGuard<'static, ()> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The integer of a database value (`(int) $value`).
pub fn int(value: &Value) -> i64 {
    let text = value.to_php_string().unwrap();
    text.to_string_lossy().parse().unwrap()
}

/// `createStub(\PDO::class)` of `testWaitAndSaveOnMariaDb`: a `MariaDB`
/// server, which gives NULL when the timeout of `GET_LOCK()` is negative.
#[derive(Debug)]
pub struct MariaDbStub;

/// Its statement; the timeout is 0 until it is bound.
struct MariaDbStatement {
    timeout: i64,
}

impl PdoStatementInterface for MariaDbStatement {
    fn bind_value(&mut self, param: &str, value: Value) -> PdoResult<()> {
        if param == "timeout" {
            self.timeout = int(&value);
        }
        Ok(())
    }

    fn execute(&mut self) -> PdoResult<()> {
        Ok(())
    }

    fn row_count(&self) -> i64 {
        0
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        Ok(if self.timeout < 0 {
            Value::Null
        } else {
            Value::Int(1)
        })
    }
}

impl PdoInterface for MariaDbStub {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        "mysql".to_owned()
    }

    fn prepare(&self, _sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        Ok(Box::new(MariaDbStatement { timeout: 0 }))
    }

    fn exec(&self, _sql: &str) -> PdoResult<i64> {
        Ok(0)
    }

    fn in_transaction(&self) -> bool {
        false
    }
}

/// A `PrimaryReadReplicaConnection` whose primary and replica are the
/// server of `$primary`.
pub fn primary_read_replica_connection(driver: &str, primary: &Connection) -> Arc<Connection> {
    let server = primary.get_params().clone();
    let mut params = PhpArray::new();
    params.insert(
        "wrapperClass",
        Value::from(PrimaryReadReplicaConnection::CLASS),
    );
    params.insert("driver", Value::from(driver));
    params.insert("primary", Value::Array(server.clone()));
    params.insert(
        "replica",
        Value::Array(PhpArray::list([Value::Array(server)])),
    );
    let config = primary.get_configuration().clone();

    Arc::new(DriverManager::get_connection(params, Some(config)).unwrap())
}

/// The `finally` block of the tests with a database of their own.
struct DropDatabase<'a>(&'a Pdo, &'static str);

impl Drop for DropDatabase<'_> {
    fn drop(&mut self) {
        let _ = self.0.exec(&format!("DROP DATABASE IF EXISTS {}", self.1));
    }
}

/// Runs a test with a new database of the `MySQL` server; does not run it
/// without `MYSQL_HOST`.
pub fn with_mysql_database(dbname: &'static str, test: impl FnOnce(&MysqlParams)) {
    let Some(params) = mysql_params(dbname) else {
        return;
    };
    let _guard = mysql_guard();
    let pdo = Pdo::new(
        &format!("mysql:host={}", params.host),
        Some(&params.user),
        Some(&params.password),
    )
    .unwrap();
    pdo.exec(&format!("CREATE DATABASE IF NOT EXISTS {dbname}"))
        .unwrap();
    let _finally = DropDatabase(&pdo, dbname);

    test(&params);
}
