//! Shared test helpers: a PHPUnit mock of `PersistingStoreInterface`, the
//! `time-sensitive` group's mocked clock and `__METHOD__`.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::clock::{self, MockClock};
use php2rs_rustfony_semaphore::exception::Result;
use php2rs_rustfony_semaphore::{Exception, Key, PersistingStoreInterface, Store, php};
use rstest::fixture;

/// `#[Group('time-sensitive')]`: phpunit-bridge mocks the clock for the
/// test, starting from the real time; `sleep()` moves it.
pub fn time_sensitive() -> MockClock {
    clock::mock_at(clock::microtime())
}

/// `__METHOD__` of an upstream test.
pub fn method(class: &str, name: &str) -> String {
    format!("Symfony\\Component\\Semaphore\\Tests\\{class}::{name}")
}

/// One call of a mocked method: its name, key and TTL (0 for the methods
/// without one).
#[derive(Clone, Debug)]
pub struct Call {
    pub method: &'static str,
    pub key: Key,
    pub ttl: f64,
}

/// `$this->createMock(PersistingStoreInterface::class)`: records its
/// calls; `exists()` answers `exists`, and a method set in `throws`
/// throws that exception (`willThrowException()`).
#[derive(Debug, Default)]
pub struct MockStore {
    calls: Mutex<Vec<Call>>,
    throws: Mutex<Vec<(&'static str, Exception)>>,
    exists: Mutex<bool>,
    latency: Mutex<i64>,
}

impl MockStore {
    /// `->method($method)->willThrowException($e)`.
    pub fn throws(&self, method: &'static str, e: Exception) {
        lock(&self.throws).push((method, e));
    }

    /// `->method('exists')->willReturn($exists)`.
    pub fn exists_returns(&self, exists: bool) {
        *lock(&self.exists) = exists;
    }

    /// `save()` and `putOffExpiration()` take `$seconds` (`sleep()`).
    pub fn sleeps(&self, seconds: i64) {
        *lock(&self.latency) = seconds;
    }

    /// The calls of a method.
    pub fn calls(&self, method: &str) -> Vec<Call> {
        lock(&self.calls)
            .iter()
            .filter(|call| call.method == method)
            .cloned()
            .collect()
    }

    /// The store, shared.
    pub fn shared(self: &Arc<Self>) -> Store {
        Arc::<Self>::clone(self)
    }

    fn call(&self, method: &'static str, key: &Key, ttl: f64) -> Result<()> {
        lock(&self.calls).push(Call {
            method,
            key: key.clone(),
            ttl,
        });
        let latency = *lock(&self.latency);
        if latency > 0 && method != "delete" {
            php::sleep(latency);
        }
        match lock(&self.throws).iter().find(|(m, _)| *m == method) {
            Some((_, e)) => Err(e.clone()),
            None => Ok(()),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PersistingStoreInterface for MockStore {
    fn save(&self, key: &Key, ttl_in_second: f64) -> Result<()> {
        self.call("save", key, ttl_in_second)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        self.call("delete", key, 0.0)
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        self.call("exists", key, 0.0)?;
        Ok(*lock(&self.exists))
    }

    fn put_off_expiration(&self, key: &Key, ttl_in_second: f64) -> Result<()> {
        self.call("putOffExpiration", key, ttl_in_second)
    }
}

/// A fresh mocked store.
#[fixture]
pub fn store() -> Arc<MockStore> {
    Arc::new(MockStore::default())
}
