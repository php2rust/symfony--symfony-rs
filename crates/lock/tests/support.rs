//! Shared test helpers: PHPUnit mocks of the store and strategy
//! interfaces, a logger that records its calls, and the `time-sensitive`
//! group's mocked clock.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::clock::{self, MockClock};
use php2rs_rustfony_lock::exception::Result;
use php2rs_rustfony_lock::persisting_store_interface::{
    BlockingSharedLockStoreInterface, BlockingStoreInterface, PersistingStoreInterface,
    SharedLockStoreInterface,
};
use php2rs_rustfony_lock::strategy::StrategyInterface;
use php2rs_rustfony_lock::{Exception, Key, Store};
use psr_log::{Context, LogLevel, LoggerInterface};

/// `#[Group('time-sensitive')]`: phpunit-bridge mocks the clock for the
/// test, starting from the real time; `sleep()` and `usleep()` move it.
pub fn time_sensitive() -> MockClock {
    clock::mock_at(clock::microtime())
}

/// Which interface a mocked store implements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `PersistingStoreInterface`.
    Persisting,
    /// `BlockingStoreInterface`.
    Blocking,
    /// `SharedLockStoreInterface`.
    Shared,
    /// `BlockingSharedLockStoreInterface`.
    BlockingShared,
}

/// What a mocked method does: its result for a key and a TTL (0 for the
/// methods without one); `Ok(bool)` is `exists()`'s answer.
type Handler = Box<dyn FnMut(&Key, f64) -> Result<bool> + Send>;

/// One call of a mocked method.
#[derive(Clone, Debug)]
pub struct Call {
    pub method: &'static str,
    pub key: Key,
    pub ttl: f64,
}

/// `$this->createMock(XxxStoreInterface::class)`: every method does
/// nothing (`exists()` returns false) until a handler is set.
pub struct MockStore {
    kind: Kind,
    handlers: Mutex<HashMap<&'static str, Handler>>,
    calls: Mutex<Vec<Call>>,
}

impl std::fmt::Debug for MockStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MockStore")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl MockStore {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            handlers: Mutex::new(HashMap::new()),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// `->method($method)->willReturnCallback(...)`.
    pub fn on(
        self,
        method: &'static str,
        handler: impl FnMut(&Key, f64) -> Result<bool> + Send + 'static,
    ) -> Self {
        self.handlers
            .lock()
            .unwrap()
            .insert(method, Box::new(handler));
        self
    }

    /// `->method($method)->willReturn(...$values)`: the values in turn,
    /// then false (PHPUnit's null).
    pub fn returns(self, method: &'static str, values: &[bool]) -> Self {
        let values = values.to_vec();
        let mut next = 0;
        self.on(method, move |_, _| {
            let value = values.get(next).copied().unwrap_or(false);
            next += 1;
            Ok(value)
        })
    }

    /// `->method($method)->willThrowException($e)`.
    pub fn throws(self, method: &'static str, e: Exception) -> Self {
        self.on(method, move |_, _| Err(e.clone()))
    }

    /// The calls of `method`.
    pub fn calls(&self, method: &str) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| call.method == method)
            .cloned()
            .collect()
    }

    /// How many times `method` was called.
    pub fn count(&self, method: &str) -> usize {
        self.calls(method).len()
    }

    /// The store as `Lock` and `LockFactory` take it.
    pub fn shared(self: &Arc<Self>) -> Store {
        Arc::clone(self) as Store
    }

    fn call(&self, method: &'static str, key: &Key, ttl: f64) -> Result<bool> {
        self.calls.lock().unwrap().push(Call {
            method,
            key: key.clone(),
            ttl,
        });
        let mut handlers = self.handlers.lock().unwrap_or_else(PoisonError::into_inner);
        match handlers.get_mut(method) {
            Some(handler) => handler(key, ttl),
            None => Ok(false),
        }
    }
}

impl PersistingStoreInterface for MockStore {
    fn save(&self, key: &Key) -> Result<()> {
        self.call("save", key, 0.0).map(drop)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        self.call("delete", key, 0.0).map(drop)
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        self.call("exists", key, 0.0)
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        self.call("putOffExpiration", key, ttl).map(drop)
    }

    fn as_blocking(&self) -> Option<&dyn BlockingStoreInterface> {
        (self.kind == Kind::Blocking).then_some(self as &dyn BlockingStoreInterface)
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        matches!(self.kind, Kind::Shared | Kind::BlockingShared)
            .then_some(self as &dyn SharedLockStoreInterface)
    }

    fn as_blocking_shared(&self) -> Option<&dyn BlockingSharedLockStoreInterface> {
        (self.kind == Kind::BlockingShared).then_some(self as &dyn BlockingSharedLockStoreInterface)
    }
}

impl BlockingStoreInterface for MockStore {
    fn wait_and_save(&self, key: &Key) -> Result<()> {
        self.call("waitAndSave", key, 0.0).map(drop)
    }
}

impl SharedLockStoreInterface for MockStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        self.call("saveRead", key, 0.0).map(drop)
    }
}

impl BlockingSharedLockStoreInterface for MockStore {
    fn wait_and_save_read(&self, key: &Key) -> Result<()> {
        self.call("waitAndSaveRead", key, 0.0).map(drop)
    }
}

type StrategyHandler = Box<dyn FnMut(i64, i64) -> bool + Send>;

/// `$this->createMock(StrategyInterface::class)`: both methods return
/// false until a handler is set; calls are recorded with their arguments.
pub struct MockStrategy {
    is_met: Mutex<StrategyHandler>,
    can_be_met: Mutex<StrategyHandler>,
    calls: Mutex<Vec<(&'static str, i64, i64)>>,
}

impl std::fmt::Debug for MockStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MockStrategy")
    }
}

impl MockStrategy {
    /// `isMet()` and `canBeMet()` return these.
    #[expect(clippy::fn_params_excessive_bools, reason = "the two stubbed answers")]
    pub fn new(can_be_met: bool, is_met: bool) -> Self {
        Self {
            is_met: Mutex::new(Box::new(move |_, _| is_met)),
            can_be_met: Mutex::new(Box::new(move |_, _| can_be_met)),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// The `(first argument, second argument)` of each call of `method`.
    pub fn calls(&self, method: &str) -> Vec<(i64, i64)> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _, _)| *name == method)
            .map(|(_, a, b)| (*a, *b))
            .collect()
    }
}

impl StrategyInterface for MockStrategy {
    fn is_met(&self, number_of_success: i64, number_of_items: i64) -> bool {
        self.calls
            .lock()
            .unwrap()
            .push(("isMet", number_of_success, number_of_items));
        (self.is_met.lock().unwrap())(number_of_success, number_of_items)
    }

    fn can_be_met(&self, number_of_failure: i64, number_of_items: i64) -> bool {
        self.calls
            .lock()
            .unwrap()
            .push(("canBeMet", number_of_failure, number_of_items));
        (self.can_be_met.lock().unwrap())(number_of_failure, number_of_items)
    }
}

/// A logger that keeps its calls (the anonymous `AbstractLogger` of
/// `testSuccessReleaseLog`, and `createMock(LoggerInterface::class)`).
#[derive(Default)]
pub struct TestLogger {
    logs: Mutex<Vec<(LogLevel, String, Context)>>,
}

impl TestLogger {
    pub fn logs(&self) -> Vec<(LogLevel, String, Context)> {
        self.logs.lock().unwrap().clone()
    }
}

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.logs
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

/// `__METHOD__` of an upstream test.
pub fn method(class: &str, name: &str) -> String {
    format!("Symfony\\Component\\Lock\\Tests\\{class}::{name}")
}
