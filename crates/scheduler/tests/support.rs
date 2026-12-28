//! Shared test helpers: dates, PHPUnit-style trigger stubs and PHP
//! objects.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_scheduler::Result;
use php2rs_rustfony_scheduler::trigger::{Trigger, TriggerInterface};

/// `new \DateTimeImmutable($text)` (the default zone is UTC).
pub fn date(text: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, None).unwrap()
}

/// `new \DateTimeImmutable($text, new \DateTimeZone($zone))`.
pub fn date_in(text: &str, zone: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, Some(&DateTimeZone::new(zone).unwrap())).unwrap()
}

type NextRunDate = dyn Fn(&DateTimeImmutable) -> Result<Option<DateTimeImmutable>> + Send + Sync;

/// `$this->createStub(TriggerInterface::class)` with `getNextRunDate()`
/// and `__toString()` configured.
pub struct StubTrigger {
    next: Box<NextRunDate>,
    description: String,
}

impl fmt::Debug for StubTrigger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StubTrigger")
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}

impl StubTrigger {
    /// A stub whose `getNextRunDate()` runs `next`; `__toString()` gives
    /// `''` as a PHPUnit stub does.
    pub fn new(
        next: impl Fn(&DateTimeImmutable) -> Result<Option<DateTimeImmutable>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            next: Box::new(next),
            description: String::new(),
        }
    }

    /// A stub with nothing configured: `getNextRunDate()` gives `null`.
    pub fn null() -> Self {
        Self::new(|_| Ok(None))
    }

    #[must_use]
    pub fn with_description(mut self, description: &str) -> Self {
        description.clone_into(&mut self.description);
        self
    }

    pub fn shared(self) -> Trigger {
        Arc::new(self)
    }
}

impl TriggerInterface for StubTrigger {
    fn to_php_string(&self) -> String {
        self.description.clone()
    }

    fn get_next_run_date(&self, run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        (self.next)(run)
    }

    fn class(&self) -> &'static str {
        "MockObject_TriggerInterface"
    }
}

/// `(object) ['id' => $id]`.
pub fn object(id: &str) -> Object {
    let mut properties = PhpArray::new();
    properties.insert("id", Value::from(id));
    Arc::new(StdClass::from_array(properties))
}

/// `new \stdClass()`.
pub fn std_class() -> Object {
    Arc::new(StdClass::from_array(PhpArray::new()))
}

/// `$a === $b` for two lists of objects.
pub fn same_objects(a: &[Object], b: &[Object]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| php2rs_compatibility_tools::value::value::same_object(x, y))
}

/// `new class extends ArrayAdapter { ... }`: an array pool whose
/// `getItem()` and `save()` can fail, as the anonymous subclasses of
/// `CheckpointTest` and `MessageGeneratorTest` do. `get()` is `ArrayAdapter`'s,
/// through these two methods, as in PHP.
#[derive(Debug, Default)]
pub struct FlakyAdapter {
    inner: symfony_cache::ArrayAdapter,
    /// `$failure`: `"readonly"` (save fails) or `"dead"` (getItem reads a
    /// fresh pool, save fails).
    pub failure: std::sync::Mutex<Option<&'static str>>,
    /// `$saveResults`: the next results of `save()`, `true` once empty.
    pub save_results: std::sync::Mutex<std::collections::VecDeque<bool>>,
}

impl FlakyAdapter {
    pub fn set_failure(&self, failure: Option<&'static str>) {
        *self.failure.lock().unwrap() = failure;
    }

    pub fn set_save_results(&self, results: &[bool]) {
        *self.save_results.lock().unwrap() = results.iter().copied().collect();
    }
}

mod flaky {
    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
    use symfony_cache::adapter::AdapterInterface;
    use symfony_cache::{ArrayAdapter, CacheItem};
    use symfony_cache_contracts::{CacheInterface, Callback, ItemInterface, METADATA_SAVE_FAILED};

    use super::FlakyAdapter;

    impl CacheItemPoolInterface for FlakyAdapter {
        type Item = CacheItem;

        fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
            if *self.failure.lock().unwrap() == Some("dead") {
                return ArrayAdapter::new().get_item(key);
            }
            self.inner.get_item(key)
        }

        fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
            self.inner.get_items(keys)
        }

        fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
            self.inner.has_item(key)
        }

        fn clear(&self) -> bool {
            CacheItemPoolInterface::clear(&self.inner)
        }

        fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
            self.inner.delete_item(key)
        }

        fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
            self.inner.delete_items(keys)
        }

        fn save(&self, item: &CacheItem) -> bool {
            let shifted = self
                .save_results
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(true);
            shifted && self.failure.lock().unwrap().is_none() && self.inner.save(item)
        }

        fn save_deferred(&self, item: &CacheItem) -> bool {
            self.inner.save_deferred(item)
        }

        fn commit(&self) -> bool {
            self.inner.commit()
        }
    }

    impl CacheInterface for FlakyAdapter {
        type Item = CacheItem;

        fn get(
            &self,
            key: &[u8],
            callback: &mut Callback<'_, CacheItem>,
            beta: Option<f64>,
            metadata: &mut PhpArray,
        ) -> Result<Value, Throwable> {
            let mut item = self.get_item(key)?;
            *metadata = ItemInterface::get_metadata(&item);
            if beta == Some(f64::INFINITY) || !item.is_hit() {
                let mut save = true;
                let value = callback(&mut item, &mut save)?;
                item.set(value);
                if save && !self.save(&item) {
                    metadata.insert(METADATA_SAVE_FAILED, Value::Bool(true));
                }
            }
            Ok(item.get())
        }

        fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
            self.inner.delete_item(key)
        }
    }

    impl AdapterInterface for FlakyAdapter {
        fn clear_prefix(&self, prefix: &[u8]) -> bool {
            self.inner.clear_prefix(prefix)
        }

        fn debug_type(&self) -> String {
            "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter@anonymous".to_owned()
        }

        fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
            Some(self)
        }
    }
}

/// `Tests/Fixtures/SomeScheduleProvider.php`: a new schedule with the
/// messages at each `getSchedule()`.
#[cfg(feature = "messenger")]
pub struct SomeScheduleProvider {
    messages: Vec<php2rs_rustfony_scheduler::RecurringMessage>,
}

#[cfg(feature = "messenger")]
impl SomeScheduleProvider {
    pub const fn new(messages: Vec<php2rs_rustfony_scheduler::RecurringMessage>) -> Self {
        Self { messages }
    }
}

#[cfg(feature = "messenger")]
impl php2rs_rustfony_scheduler::ScheduleProviderInterface for SomeScheduleProvider {
    fn get_schedule(&self) -> std::sync::Arc<php2rs_rustfony_scheduler::Schedule> {
        let schedule = php2rs_rustfony_scheduler::Schedule::new(None);
        schedule.add(self.messages.clone()).unwrap();
        schedule
    }
}
