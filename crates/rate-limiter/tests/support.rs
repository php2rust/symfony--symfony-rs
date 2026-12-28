//! Shared test helpers: the `time-sensitive` group's mocked clock, the
//! test-only `DummyWindow` state (Tests/Resources/DummyWindow.php) and
//! PHPUnit's assertions with a delta.
//!
//! Upstream: symfony/rate-limiter Tests/Resources/DummyWindow.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::clock::{self, MockClock};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_rate_limiter::limiter_interface::LIMITER_STATE_INTERFACE;
use php2rs_rustfony_rate_limiter::state_classes::StateClasses;
use php2rs_rustfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::{Error, LimiterStateInterface, State};

/// `#[Group('time-sensitive')]`: phpunit-bridge mocks the clock for the
/// test, starting from the real time; `sleep()` and `usleep()` move it.
pub fn time_sensitive() -> MockClock {
    clock::mock_at(clock::microtime())
}

/// `ClockMock::withClockMock($now)`.
pub fn with_clock_mock(now: f64) -> MockClock {
    clock::mock_at(now)
}

/// Serializes the tests that change PHP's default time zone (a process
/// setting) and those that read it.
pub fn default_timezone_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `new InMemoryStorage()`.
pub fn storage() -> Arc<InMemoryStorage> {
    Arc::new(InMemoryStorage::new())
}

/// The storage as limiters take it.
pub fn shared(storage: &Arc<InMemoryStorage>) -> Arc<dyn StorageInterface> {
    Arc::clone(storage) as Arc<dyn StorageInterface>
}

/// `new \DateInterval($duration)`.
pub fn interval(duration: &str) -> DateInterval {
    DateInterval::new(duration.as_bytes()).unwrap().unwrap()
}

/// `new \DateTimeImmutable($text)` (in UTC, the default zone of these
/// tests, unless the text names one).
pub fn date(text: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, Some(&DateTimeZone::utc())).unwrap()
}

/// `new \DateTimeImmutable($text, new \DateTimeZone($zone))`.
pub fn date_in(text: &str, zone: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, Some(&DateTimeZone::new(zone).unwrap())).unwrap()
}

/// `$timestamp` as a float, for `ClockMock::withClockMock()`.
pub fn seconds(date: &DateTimeImmutable) -> f64 {
    php2rs_rustfony_rate_limiter::php::float(date.get_timestamp())
}

/// `assertEqualsWithDelta($expected, $actual, $delta)`.
#[track_caller]
pub fn assert_delta(expected: f64, actual: f64, delta: f64) {
    assert!(
        (expected - actual).abs() <= delta,
        "{actual} is not within {delta} of {expected}"
    );
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_error<T: std::fmt::Debug>(result: Result<T, Error>, class: &str, message: &str) {
    let error = result.expect_err("an exception");
    assert!(error.is_a(class), "{} is not a {class}", error.class());
    assert!(
        error.message().contains(message),
        "\"{}\" does not contain \"{message}\"",
        error.message()
    );
}

/// The payload of the `testUnserializeRejectsObjectInTypedIdProperty`
/// tests: an object of `class` whose `id` is a `gadget` object with a
/// `__toString()`, then the other properties.
pub fn gadget_payload(class: &str, gadget: &str, properties: &[(&str, Value)]) -> Vec<u8> {
    let mut data = PhpArray::new();
    data.insert(
        "id",
        Value::Object(Arc::new(GenericObject::new(gadget, PhpArray::new()))),
    );
    for (name, value) in properties {
        data.insert(*name, value.clone());
    }
    serialize(&Value::Object(Arc::new(GenericObject::new(class, data))))
        .as_bytes()
        .to_vec()
}

/// `unserialize($payload)` of a state: PHP's `__unserialize()` throws a
/// `BadMethodCallException` (before any `__toString()` runs); here the
/// payload reads back as no state.
#[track_caller]
pub fn assert_rejected(payload: &[u8]) {
    assert!(StateClasses::new().unserialize(payload).is_none());
}

/// Tests/Resources/DummyWindow.php: a state of no limiter's class.
#[derive(Debug, Clone)]
pub struct DummyWindow {
    id: String,
    expiration_time: Option<i64>,
}

impl Default for DummyWindow {
    fn default() -> Self {
        Self {
            id: "test".to_owned(),
            expiration_time: Some(10),
        }
    }
}

impl DummyWindow {
    pub fn state() -> State {
        Arc::new(Self::default())
    }
}

impl LimiterStateInterface for DummyWindow {
    fn get_id(&self) -> String {
        self.id.clone()
    }

    fn get_expiration_time(&self) -> Option<i64> {
        self.expiration_time
    }
}

impl PhpObject for DummyWindow {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\RateLimiter\\Tests\\Resources\\DummyWindow"
    }

    fn properties(&self) -> PhpArray {
        let class = self.class();
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{class}\0id"),
            Value::String(self.id.as_str().into()),
        );
        properties.insert(
            format!("\0{class}\0expirationTime"),
            self.expiration_time.map_or(Value::Null, Value::Int),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == LIMITER_STATE_INTERFACE
    }
}
