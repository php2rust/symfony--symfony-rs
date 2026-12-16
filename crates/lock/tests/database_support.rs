//! Shared setup of the PDO and Doctrine DBAL store tests: the temporary
//! SQLite files, `POSTGRES_HOST`, and the locks that run the tests of one
//! database one at a time (they share its table and key names, as
//! PHPUnit runs them in order).
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard, PoisonError};

use symfony_lock::php;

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

/// Runs the tests that use the PostgreSQL server one at a time.
pub fn postgres_guard() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    GUARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A lock for the tests of one test class.
pub fn class_guard(guard: &'static Mutex<()>) -> MutexGuard<'static, ()> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}
