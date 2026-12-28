//! Shared setup of the PDO and Doctrine DBAL store tests: the temporary
//! SQLite files, `POSTGRES_HOST`, `MYSQL_HOST`, and the locks that run the tests of one
//! database one at a time (they share its table and key names, as
//! PHPUnit runs them in order).
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_rustfony_lock::php;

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
