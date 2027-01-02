//! Port of Symfony\Component\Scheduler\Generator\Checkpoint.php: the last
//! run of a schedule, kept in a cache and guarded by a lock.
//!
//! The saved state is the PHP array `[$time, $index, $from, $time in UTC,
//! $from in UTC, $progress]` (the last one only when it is not empty),
//! with the dates as `DateTimeImmutable` objects, so a pool shared with
//! PHP code reads the same thing.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/Checkpoint.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::{CacheItemInterface, Ttl};
use symfony_cache::CacheItem;
use symfony_cache::adapter::AdapterInterface;
use symfony_cache_contracts::{CacheInterface, METADATA_SAVE_FAILED};
use symfony_lock::LockInterface;

use super::checkpoint_interface::CheckpointInterface;
use crate::exception::{Error, Result};
use crate::php::timestamp;

/// `CACHE_EXPIRY`: 5 years.
const CACHE_EXPIRY: i64 = 5 * 365 * 86400;

/// A `CacheInterface` the checkpoint keeps its state in.
#[derive(Clone)]
pub enum StateCache {
    /// A cache that is also a `CacheItemPoolInterface` (every Symfony
    /// adapter).
    Pool(Arc<dyn AdapterInterface>),
    /// A cache that is only a `CacheInterface`.
    Cache(Arc<dyn CacheInterface<Item = CacheItem>>),
}

impl fmt::Debug for StateCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pool(pool) => f.debug_tuple("Pool").field(&pool.debug_type()).finish(),
            Self::Cache(_) => f.write_str("Cache"),
        }
    }
}

impl StateCache {
    /// A pool as the state cache.
    pub fn pool(pool: impl AdapterInterface + 'static) -> Self {
        Self::Pool(Arc::new(pool))
    }

    /// `$cache->get($key, $callback, $beta, $metadata)`: the value and the
    /// metadata.
    fn get(&self, key: &str, state: &PhpArray, beta: Option<f64>) -> Result<(Value, PhpArray)> {
        self.get_with(key, beta, |item: &mut CacheItem, _: &mut bool| {
            item.expires_after(Some(Ttl::Seconds(CACHE_EXPIRY)));
            Ok(Value::Array(state.clone()))
        })
    }

    /// `$cache->get($key, fn ($item, &$save) => null)` with `$save =
    /// false`: the cached value, or null without storing anything.
    ///
    /// # Errors
    ///
    /// What the cache throws.
    pub fn peek(&self, key: &str) -> Result<Value> {
        self.get_with(key, None, |_: &mut CacheItem, save: &mut bool| {
            *save = false;
            Ok(Value::Null)
        })
        .map(|(value, _)| value)
    }

    fn get_with(
        &self,
        key: &str,
        beta: Option<f64>,
        mut callback: impl FnMut(
            &mut CacheItem,
            &mut bool,
        ) -> std::result::Result<Value, psr_cache::Throwable>,
    ) -> Result<(Value, PhpArray)> {
        let mut metadata = PhpArray::new();
        let result = match self {
            Self::Pool(pool) => match pool.as_cache() {
                Some(cache) => cache.get(key.as_bytes(), &mut callback, beta, &mut metadata),
                None => {
                    return Err(Error::other(
                        "TypeError",
                        format!(
                            "{} is not a Symfony\\Contracts\\Cache\\CacheInterface",
                            pool.debug_type()
                        ),
                    ));
                }
            },
            Self::Cache(cache) => cache.get(key.as_bytes(), &mut callback, beta, &mut metadata),
        };
        let value = result.map_err(|e| Error::cache(&e))?;
        Ok((value, metadata))
    }
}

#[derive(Debug, Default)]
struct State {
    from: Option<DateTimeImmutable>,
    time: Option<DateTimeImmutable>,
    index: i64,
    /// `array<string, int|true>|null`.
    progress: Option<PhpArray>,
    reset: bool,
}

/// `Checkpoint`.
pub struct Checkpoint {
    name: String,
    lock: Option<Arc<dyn LockInterface>>,
    cache: Option<StateCache>,
    state: Mutex<State>,
}

impl fmt::Debug for Checkpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Checkpoint")
            .field("name", &self.name)
            .field("lock", &self.lock.is_some())
            .field("cache", &self.cache)
            .field("state", &*self.state())
            .finish()
    }
}

/// The date at `index` of the cached state, when it is one.
fn date_at(state: &PhpArray, index: i64) -> Option<DateTimeImmutable> {
    state
        .get(&Key::Int(index))
        .and_then(Value::as_object)
        .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
        .cloned()
}

fn type_error(property: &str, value: Option<&Value>) -> Error {
    let given = value.map_or_else(|| "null".to_owned(), Value::debug_type);
    Error::other(
        "TypeError",
        format!(
            "Cannot assign {given} to property Symfony\\Component\\Scheduler\\Generator\\Checkpoint::${property} of type {}",
            match property {
                "index" => "int",
                "progress" => "?array",
                _ => "DateTimeImmutable",
            }
        ),
    )
}

impl Checkpoint {
    /// `new Checkpoint($name, $lock, $cache)`.
    pub fn new(
        name: impl Into<String>,
        lock: Option<Arc<dyn LockInterface>>,
        cache: Option<StateCache>,
    ) -> Self {
        Self {
            name: name.into(),
            lock,
            cache,
            state: Mutex::new(State {
                index: -1,
                ..State::default()
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn acquire_from_cache(&self, cache: &StateCache, now: &DateTimeImmutable) -> Result<()> {
        // When the cache lost the state, restore the local one, unless
        // another worker held the lock in the meantime.
        let local = {
            let mut state = self.state();
            let local = match (&state.time, &state.from) {
                (Some(time), Some(from)) if !state.reset => PhpArray::list([
                    Value::new_object(time.clone()),
                    Value::Int(state.index),
                    Value::new_object(from.clone()),
                    Value::Null,
                    Value::Null,
                    state.progress.clone().map_or(Value::Null, Value::Array),
                ]),
                _ => PhpArray::list([
                    Value::new_object(now.clone()),
                    Value::Int(-1),
                    Value::new_object(now.clone()),
                ]),
            };
            state.reset = false;
            local
        };
        let (cached, _) = cache.get(&self.name, &local, None)?;
        // `+ [2 => $now, 3 => null, 4 => null, 5 => null]`
        let mut cached = match cached {
            Value::Array(array) => array,
            other => {
                return Err(Error::other(
                    "TypeError",
                    format!("Unsupported operand types: {} + array", other.debug_type()),
                ));
            }
        };
        let mut defaults = PhpArray::new();
        defaults.insert(2, Value::new_object(now.clone()));
        defaults.insert(3, Value::Null);
        defaults.insert(4, Value::Null);
        defaults.insert(5, Value::Null);
        cached.union(&defaults);

        let time =
            date_at(&cached, 0).ok_or_else(|| type_error("time", cached.get(&Key::Int(0))))?;
        let index = cached
            .get(&Key::Int(1))
            .and_then(|v| match v {
                Value::Int(i) => Some(*i),
                _ => None,
            })
            .ok_or_else(|| type_error("index", cached.get(&Key::Int(1))))?;
        let from =
            date_at(&cached, 2).ok_or_else(|| type_error("from", cached.get(&Key::Int(2))))?;
        let (time, from) = match (date_at(&cached, 3), date_at(&cached, 4)) {
            (Some(utc_time), Some(utc_from)) => (
                utc_time.set_timezone(&time.get_timezone()),
                utc_from.set_timezone(&from.get_timezone()),
            ),
            _ => (time, from),
        };
        let progress = match cached.get(&Key::Int(5)) {
            None | Some(Value::Null) => None,
            Some(Value::Array(progress)) => Some(progress.clone()),
            other => return Err(type_error("progress", other)),
        };
        self.state().from = Some(from);
        self.save_progress(&time, index, progress.as_ref())
    }
}

impl CheckpointInterface for Checkpoint {
    fn acquire(&self, now: &DateTimeImmutable) -> Result<bool> {
        if let Some(lock) = &self.lock
            && !lock.acquire(false).map_err(|e| Error::lock(&e))?
        {
            // Reset local state if a lock is acquired by another worker
            // and state is not shared through cache.
            self.state().reset = true;
            return Ok(false);
        }

        if let Some(cache) = &self.cache {
            self.acquire_from_cache(cache, now)?;
        } else {
            let reset = std::mem::take(&mut self.state().reset);
            if reset {
                self.save(now, -1)?;
            }
        }

        let mut state = self.state();
        state.time.get_or_insert_with(|| now.clone());
        state.from.get_or_insert_with(|| now.clone());
        Ok(true)
    }

    fn from(&self) -> DateTimeImmutable {
        self.state()
            .from
            .clone()
            .unwrap_or_else(DateTimeImmutable::now)
    }

    fn time(&self) -> DateTimeImmutable {
        self.state()
            .time
            .clone()
            .unwrap_or_else(DateTimeImmutable::now)
    }

    fn index(&self) -> i64 {
        self.state().index
    }

    fn progress(&self) -> Option<PhpArray> {
        self.state().progress.clone()
    }

    fn save(&self, time: &DateTimeImmutable, index: i64) -> Result<()> {
        self.save_progress(time, index, None)
    }

    fn save_progress(
        &self,
        time: &DateTimeImmutable,
        index: i64,
        progress: Option<&PhpArray>,
    ) -> Result<()> {
        let from = {
            let mut state = self.state();
            state.time = Some(time.clone());
            state.index = index;
            state.progress = progress.cloned();
            state.from.get_or_insert_with(|| time.clone()).clone()
        };

        let Some(cache) = &self.cache else {
            return Ok(());
        };

        // A serialized date can come back one hour off when clocks go
        // back, so the UTC copies keep the exact times. Older versions
        // read only the first three elements.
        let utc = DateTimeZone::utc();
        let mut state = PhpArray::list([
            Value::new_object(time.clone()),
            Value::Int(index),
            Value::new_object(from.clone()),
            Value::new_object(time.set_timezone(&utc)),
            Value::new_object(from.set_timezone(&utc)),
        ]);
        if let Some(progress) = progress.filter(|progress| !progress.is_empty()) {
            state.insert(5, Value::Array(progress.clone()));
        }

        let (_, metadata) = cache.get(&self.name, &state, Some(f64::INFINITY))?;

        // Cache pools report backend failures only through the metadata of
        // get(). Going on would load the default state on every tick and
        // skip all runs, or dispatch runs again after a restart.
        if metadata
            .get(&Key::from(METADATA_SAVE_FAILED))
            .is_some_and(|failed| !matches!(failed, Value::Null))
        {
            return Err(Error::runtime(format!(
                "Failed to save the \"{}\" scheduler checkpoint, the cache backend may be unavailable.",
                self.name
            )));
        }
        Ok(())
    }

    fn release(
        &self,
        now: &DateTimeImmutable,
        next_time: Option<&DateTimeImmutable>,
    ) -> Result<()> {
        let Some(lock) = &self.lock else {
            return Ok(());
        };
        let Some(next_time) = next_time else {
            return lock.release().map_err(|e| Error::lock(&e));
        };
        if let Some(remaining) = lock.get_remaining_lifetime()
            && 0.0 < remaining
        {
            // An expired lock might be held by another worker now; some
            // stores reject TTLs below one second.
            let ttl = timestamp(next_time) - timestamp(now) + remaining;
            if 1.0 <= ttl {
                lock.refresh(Some(ttl)).map_err(|e| Error::lock(&e))?;
            }
        }
        Ok(())
    }
}
