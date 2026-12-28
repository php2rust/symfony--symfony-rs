//! Port of Symfony\Component\Cache\LockRegistry.php: protects against
//! cache stampedes by computing items under a pool of file locks. At most
//! one process computes a given slot at a time; the others wait for it and
//! then read the item it saved.
//!
//! Two parts of PHP's environment have no Rust source and are settings of
//! this module:
//!
//! - The default lock files: upstream locks its own `Adapter/*.php` source
//!   files, which a Rust build does not have. The default list is empty,
//!   so locking is off (as upstream's default is on Windows) until
//!   [`LockRegistry::set_files`] gives it existing files.
//! - `ini_get('max_execution_time')` and `$_SERVER['REQUEST_TIME_FLOAT']`,
//!   which bound the wait: [`LockRegistry::set_time_limit`] gives them
//!   ([`TimeLimit`]; the default is the command line's: no limit).
//!
//! A lock is `flock()`: [`File::try_lock`] and its shared form. A PHP
//! process serves one request at a time, so upstream's static properties
//! belong to one request. Here many requests share the process, each on
//! its own thread: a thread has its own handles, held locks, evicted slots
//! and time limit, and only the list of files is shared. `flock()` locks
//! belong to the handle, so two threads exclude each other as two PHP
//! processes do. A thread's handles stay open until it ends, also an
//! evicted slot's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache LockRegistry.php

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_log::{LoggerInterface, context};
use symfony_cache_contracts::{CacheInterface, Callback};

use crate::cache_item::{CacheItem, microtime};

/// `max_execution_time` and the time the request started, which bound how
/// long [`LockRegistry::compute`] waits for a lock.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TimeLimit {
    /// `ini_get('max_execution_time')`: seconds, `0` for no limit.
    pub max_execution_time: i64,
    /// `$_SERVER['REQUEST_TIME_FLOAT']`; `None` is "now".
    pub request_time_float: Option<f64>,
}

/// A lock file that this thread opened.
#[expect(
    clippy::disallowed_types,
    reason = "a computation holds its lock file while the callback uses the registry again"
)]
type LockFile = std::rc::Rc<File>;

/// A lock file opened by [`LockRegistry::compute`]: `None` when it could
/// not be opened.
type Handle = Option<LockFile>;

/// The registry's state in one request.
#[derive(Default)]
struct State {
    /// `self::$openedFiles`.
    opened_files: HashMap<PhpString, Handle>,
    /// `self::$lockedFiles`.
    locked_files: HashSet<PhpString>,
    /// The slots that `compute()` took out of `self::$files`.
    evicted_files: HashSet<PhpString>,
    time_limit: TimeLimit,
}

/// `self::$files`, as [`LockRegistry::set_files`] configured it.
static FILES: RwLock<Vec<PhpString>> = RwLock::new(Vec::new());

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(f)
}

/// `self::$signalingException`: what the callback given to the pool's
/// `get()` throws on a miss.
#[derive(Debug)]
struct Signal;

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("")
    }
}

impl std::error::Error for Signal {}

fn is_signal(e: &Throwable) -> bool {
    let error: &(dyn std::error::Error + 'static) = &**e;
    error.downcast_ref::<Signal>().is_some()
}

/// `$setMetadata($item, $saved)`: called on the item before a computed value
/// is saved (`None`), then with the result of `save()`.
pub type SetMetadata<'a> = dyn FnMut(&mut CacheItem, Option<bool>) + 'a;

/// `LockRegistry`.
#[derive(Debug, Clone, Copy)]
pub struct LockRegistry;

impl LockRegistry {
    /// `LockRegistry::setFiles($files)`: the existing files used as keys
    /// to acquire locks; their number is the number of requests that may
    /// compute items at the same time, on every thread. Releases and
    /// closes the files this thread opened so far. Returns the previous
    /// list.
    pub fn set_files(files: Vec<PhpString>) -> Vec<PhpString> {
        with_state(|state| {
            for file in state.opened_files.values().flatten() {
                let _ = file.unlock();
            }
            state.opened_files.clear();
            state.locked_files.clear();
            state.evicted_files.clear();
        });
        let mut configured = FILES.write().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *configured, files)
    }

    /// Sets `max_execution_time` and the request's start time, for this
    /// thread; returns the previous ones.
    pub fn set_time_limit(limit: TimeLimit) -> TimeLimit {
        with_state(|state| std::mem::replace(&mut state.time_limit, limit))
    }

    /// `LockRegistry::compute($callback, $item, &$save, $pool,
    /// $setMetadata, $logger, $beta)`: the value of `callback`, computed
    /// under the lock of the item's slot and saved to `pool`; or, when
    /// another process held the lock, the value it saved.
    ///
    /// # Errors
    ///
    /// What the callback or the pool throw.
    pub fn compute<P>(
        callback: &mut Callback<'_, CacheItem>,
        item: &mut CacheItem,
        save: &mut bool,
        pool: &P,
        mut set_metadata: Option<&mut SetMetadata<'_>>,
        logger: Option<&dyn LoggerInterface>,
        beta: Option<f64>,
    ) -> Result<Value, Throwable>
    where
        P: CacheInterface<Item = CacheItem> + CacheItemPoolInterface<Item = CacheItem> + ?Sized,
    {
        let key_bytes = item.get_key().to_vec();
        let key_context = || context([("key", Value::String(PhpString::from(&key_bytes[..])))]);
        let slot = with_state(|state| slot_of(state, &key_bytes));
        let Some((file, lock)) = slot else {
            return callback(item, save);
        };
        loop {
            let handle = &lock;
            let outcome = (|| -> Result<Outcome, Throwable> {
                // race to get the lock in non-blocking mode
                let attempt = handle.try_lock();
                let locked = attempt.is_ok();
                let would_block = matches!(attempt, Err(TryLockError::WouldBlock));
                if locked || !would_block {
                    if let Some(logger) = logger {
                        logger.info(
                            &format!(
                                "Lock {}, now computing item \"{{key}}\"",
                                if locked { "acquired" } else { "not supported" }
                            ),
                            key_context(),
                        );
                    }
                    with_state(|state| state.locked_files.insert(file.clone()));
                    let value = callback(item, save)?;
                    if *save {
                        if let Some(set_metadata) = set_metadata.as_deref_mut() {
                            set_metadata(item, None);
                        }
                        item.set(value.clone());
                        let saved = pool.save(item);
                        *save = false;
                        if let Some(set_metadata) = set_metadata.as_deref_mut() {
                            set_metadata(item, Some(saved));
                        }
                    }
                    return Ok(Outcome::Computed(value));
                }
                // if we failed the race, retry locking in blocking mode to wait for the winner
                if let Some(logger) = logger {
                    logger.info(
                        "Item \"{key}\" is locked, waiting for it to be released",
                        key_context(),
                    );
                }
                if !wait_for_shared_lock(handle) {
                    return Ok(Outcome::TimedOut);
                }
                Ok(Outcome::Released)
            })();
            // finally
            let _ = handle.unlock();
            with_state(|state| state.locked_files.remove(&file));
            match outcome? {
                Outcome::Computed(value) => return Ok(value),
                Outcome::Released => {}
                Outcome::TimedOut => {
                    if let Some(logger) = logger {
                        logger.warning(
                            "Lock on item \"{key}\" timed out, evicting slot",
                            key_context(),
                        );
                    }
                    // don't close the handle: a parent call to compute() might still use it
                    with_state(|state| state.evicted_files.insert(file));
                    return Self::compute(callback, item, save, pool, set_metadata, logger, beta);
                }
            }
            if beta == Some(f64::INFINITY) {
                if let Some(logger) = logger {
                    logger.info("Force-recomputing item \"{key}\"", key_context());
                }
                continue;
            }

            if let Some(value) = fetch_released(pool, &key_bytes, logger)? {
                *save = false;
                return Ok(value);
            }
        }
    }
}

/// `$pool->get($item->getKey(), self::$signalingCallback, 0)` once the
/// holder released the lock: the value it saved, `None` when there is
/// none (the caller retries).
fn fetch_released<P>(
    pool: &P,
    key: &[u8],
    logger: Option<&dyn LoggerInterface>,
) -> Result<Option<Value>, Throwable>
where
    P: CacheInterface<Item = CacheItem> + ?Sized,
{
    let key_context = || context([("key", Value::String(PhpString::from(key)))]);
    let mut signaling_callback =
        |_: &mut CacheItem, _: &mut bool| -> Result<Value, Throwable> { Err(Arc::new(Signal)) };
    let mut metadata = php2rs_compatibility_tools::value::PhpArray::new();
    match pool.get(key, &mut signaling_callback, Some(0.0), &mut metadata) {
        Ok(value) => {
            if let Some(logger) = logger {
                logger.info(
                    "Item \"{key}\" retrieved after lock was released",
                    key_context(),
                );
            }
            Ok(Some(value))
        }
        Err(e) if is_signal(&e) => {
            if let Some(logger) = logger {
                logger.info(
                    "Item \"{key}\" not found while lock was released, now retrying",
                    key_context(),
                );
            }
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// How a turn of `compute()`'s loop ended.
enum Outcome {
    /// The value was computed under the exclusive lock.
    Computed(Value),
    /// The holder released the lock: read what it saved.
    Released,
    /// The wait for the lock timed out: evict the slot.
    TimedOut,
}

/// The slot of the key: its lock file and the handle, `None` when locking
/// is off, this request already holds a lock, or the file cannot be opened.
fn slot_of(state: &mut State, key: &[u8]) -> Option<(PhpString, LockFile)> {
    if !state.locked_files.is_empty() {
        return None;
    }
    let file = {
        let configured = FILES.read().unwrap_or_else(PoisonError::into_inner);
        let files: Vec<&PhpString> = configured
            .iter()
            .filter(|file| !state.evicted_files.contains(*file))
            .collect();
        let index = (crc32fast::hash(key) as usize).checked_rem(files.len())?;
        files[index].clone()
    };
    let handle = open(state, &file)?;
    Some((file, handle))
}

/// Waits for a shared lock on the handle, polling every 100 ms: for 30
/// seconds at most, and no later than 1 second before
/// `max_execution_time`. `false` when it timed out.
fn wait_for_shared_lock(handle: &File) -> bool {
    let mut deadline = microtime() + 30.0;
    let limit = with_state(|state| state.time_limit);
    // max_execution_time counts wall time on Windows, on Apple Silicon and on ZTS builds with zend-max-execution-timers
    // (e.g. FrankenPHP): stop waiting 1s before that limit, to leave time for evicting the slot and computing the value.
    // A limit that is already past means the timer counts CPU time or was restarted by set_time_limit(): ignore it then.
    if 0 < limit.max_execution_time {
        #[expect(clippy::cast_precision_loss, reason = "PHP adds an int to a float")]
        let end =
            limit.request_time_float.unwrap_or_else(microtime) + limit.max_execution_time as f64;
        if microtime() < end {
            deadline = deadline.min(end - 1.0);
        }
    }
    loop {
        if handle.try_lock_shared().is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
        if microtime() >= deadline {
            return false;
        }
    }
}

/// `self::open($file)`: the file opened for reading and writing, else for
/// reading, once per thread; `None` when it cannot be opened.
fn open(state: &mut State, file: &PhpString) -> Option<LockFile> {
    if let Some(handle) = state.opened_files.get(file) {
        return handle.clone();
    }
    let opened = php2rs_compatibility_tools::value::path::to_path(file.as_bytes())
        .and_then(|path| open_file(&path))
        .map(LockFile::new);
    state.opened_files.insert(file.clone(), opened.clone());
    opened
}

fn open_file(path: &Path) -> Option<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .or_else(|_| File::open(path))
        .ok()
}
