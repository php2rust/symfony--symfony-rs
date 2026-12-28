//! LockRegistryTest.php at symfony/cache. The other process that holds a
//! lock (`proc_open()` of a PHP script that calls `flock()`) is a second
//! handle of the file in this process: `flock()` locks belong to the
//! handle, so the two exclude each other as two processes do. Closing it
//! (dropping the `File`) releases the lock, as ending the process does.
//! `set_time_limit(2)` and `$_SERVER['REQUEST_TIME_FLOAT']` are
//! [`LockRegistry::set_time_limit`]. The registry is global, as upstream's
//! static state is: its tests run one at a time.
//!
//! `testFiles` is n/a: upstream's default lock files are its own PHP
//! sources, which a Rust build does not have (the default list is empty).
//!
//! Upstream: symfony/cache Tests/LockRegistryTest.php

use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_cache::lock_registry::{LockRegistry, TimeLimit};
use php2rs_rustfony_cache::{ArrayAdapter, CacheItem, CallbackWrapper, FilesystemAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_cache_contracts::{CacheInterface, Callback, METADATA_SAVE_FAILED};

/// The tests share the registry.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `new class extends AbstractLogger { public array $messages = []; }`.
#[derive(Default)]
struct Logger {
    messages: Mutex<Vec<String>>,
}

impl LoggerInterface for Logger {
    fn log(&self, _: LogLevel, message: &str, _: Context) {
        self.messages.lock().unwrap().push(message.to_owned());
    }
}

impl Logger {
    fn messages(&self) -> Vec<String> {
        self.messages.lock().unwrap().clone()
    }
}

/// `tempnam(sys_get_temp_dir(), 'sf_lock')`, removed on drop.
struct TempFile(PathBuf);

impl TempFile {
    fn new(n: usize) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sf_lock{}-{n}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        File::create(&path).unwrap();
        Self(path)
    }

    fn name(&self) -> PhpString {
        PhpString::from(self.0.to_string_lossy().as_ref())
    }

    /// `flock(fopen($file, 'r+'), $operation)` in the other process.
    fn hold(&self, exclusive: bool) -> File {
        let file = File::options()
            .read(true)
            .write(true)
            .open(&self.0)
            .unwrap();
        if exclusive {
            file.lock().unwrap();
        } else {
            file.lock_shared().unwrap();
        }
        file
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `abs(crc32($key)) % 2`.
fn slot(key: &[u8]) -> usize {
    crc32fast::hash(key) as usize % 2
}

fn microtime() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

/// Restores the registry's files and time limit, as the tests' `finally`
/// blocks do.
struct Restore {
    files: Option<Vec<PhpString>>,
    limit: TimeLimit,
}

impl Drop for Restore {
    fn drop(&mut self) {
        LockRegistry::set_time_limit(self.limit);
        if let Some(files) = self.files.take() {
            LockRegistry::set_files(files);
        }
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a cache callback returns a Result"
)]
fn bar(_: &mut CacheItem, _: &mut bool) -> Result<Value, Throwable> {
    Ok(Value::from("bar"))
}

#[test]
fn testLockIsDisabledOnCli() {
    let _serial = serial();
    let logger = Arc::new(Logger::default());
    let dir = std::env::temp_dir().join("symfony-cache-lock-registry");
    let pool = FilesystemAdapter::create(
        b"lock-registry",
        0,
        Some(dir.to_string_lossy().as_bytes()),
        None,
    )
    .unwrap();
    pool.clear();
    pool.set_logger(logger.clone());

    let mut metadata = PhpArray::new();
    assert_eq!(
        Value::from("bar"),
        pool.get(b"foo", &mut bar, None, &mut metadata).unwrap()
    );
    assert_eq!(Vec::<String>::new(), logger.messages());
    let _ = std::fs::remove_dir_all(dir);
}

/// The registry has no default lock files here, so the test gives it two.
#[test]
fn testComputeReportsFailedSaves() {
    let _serial = serial();
    let logger = Arc::new(Logger::default());
    let files = [TempFile::new(0), TempFile::new(1)];
    let _restore = Restore {
        files: Some(LockRegistry::set_files(
            files.iter().map(TempFile::name).collect(),
        )),
        limit: LockRegistry::set_time_limit(TimeLimit::default()),
    };
    let dir = std::env::temp_dir().join(format!("sf_cache_failed_saves-{}", std::process::id()));
    let create = || {
        FilesystemAdapter::create(
            b"lock-registry",
            0,
            Some(dir.to_string_lossy().as_bytes()),
            None,
        )
        .unwrap()
    };
    let pool = create();
    pool.clear();
    pool.set_logger(logger.clone());
    // `LockRegistry::compute(...)`, which gets the pool: another one of
    // the same directory here
    let registry_pool = create();
    let compute: CallbackWrapper = Arc::new(move |callback, item, save, context| {
        LockRegistry::compute(
            callback,
            item,
            save,
            &registry_pool,
            Some(&mut *context.set_metadata),
            context.logger,
            context.beta,
        )
    });
    pool.set_callback_wrapper(Some(compute));
    let failed = Key::from(METADATA_SAVE_FAILED);

    let mut metadata = PhpArray::new();
    pool.get(
        b"foo",
        &mut |_, _| Ok(Closure::object(|_| Value::Null)),
        None,
        &mut metadata,
    )
    .unwrap();
    assert_eq!(Some(&Value::Bool(true)), metadata.get(&failed));

    pool.get(b"bar", &mut bar, None, &mut metadata).unwrap();
    assert!(!metadata.contains_key(&failed));

    assert!(
        logger
            .messages()
            .contains(&"Lock acquired, now computing item \"{key}\"".to_owned())
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// `computeWhileSlotIsLocked($requestAge)`: the seconds the callback took.
fn compute_while_slot_is_locked(request_age: f64) -> f64 {
    let logger = Logger::default();
    let files = [TempFile::new(0), TempFile::new(1)];
    let pool = ArrayAdapter::new();
    let mut item = pool.get_item(b"foo").unwrap();

    let _held = files[slot(item.get_key())].hold(true);

    let _restore = Restore {
        files: Some(LockRegistry::set_files(
            files.iter().map(TempFile::name).collect(),
        )),
        limit: LockRegistry::set_time_limit(TimeLimit {
            max_execution_time: 2,
            request_time_float: Some(microtime() - request_age),
        }),
    };
    let mut save = true;
    let start = microtime();

    assert_eq!(
        Value::from("bar"),
        LockRegistry::compute(
            &mut bar,
            &mut item,
            &mut save,
            &pool,
            None,
            Some(&logger),
            None
        )
        .unwrap()
    );
    assert_eq!(
        vec![
            "Item \"{key}\" is locked, waiting for it to be released",
            "Lock on item \"{key}\" timed out, evicting slot",
            "Lock acquired, now computing item \"{key}\"",
        ],
        logger.messages()
    );

    microtime() - start
}

#[test]
fn testWaitLoopEndsBeforeMaxExecutionTime() {
    let _serial = serial();
    let elapsed = compute_while_slot_is_locked(0.0);

    assert!(
        elapsed > 0.5,
        "The wait loop should use the time budget that is left"
    );
    assert!(
        elapsed < 2.0,
        "The wait loop should end before max_execution_time"
    );
}

#[test]
fn testWaitLoopEndsAtOnceWhenMaxExecutionTimeIsNear() {
    let _serial = serial();
    let elapsed = compute_while_slot_is_locked(1.5);

    assert!(
        elapsed < 0.5,
        "The wait loop should end before max_execution_time"
    );
}

/// `new class extends ArrayAdapter` whose `get()` calls `$onGet`.
struct OnGetPool {
    inner: ArrayAdapter,
    /// The other process holding the shared lock (`$release('shared')`).
    shared: Mutex<Option<File>>,
}

impl CacheItemPoolInterface for OnGetPool {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.inner.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.inner.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.inner.has_item(key)
    }

    fn clear(&self) -> bool {
        self.inner.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.inner.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.inner.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.inner.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.inner.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.inner.commit()
    }
}

impl CacheInterface for OnGetPool {
    type Item = CacheItem;

    /// `$pool->onGet($callback)`.
    fn get(
        &self,
        _key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        _beta: Option<f64>,
        _metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        drop(self.shared.lock().unwrap().take());
        let mut save = false;
        let mut item = self.get_item(b"bar")?;
        LockRegistry::compute(
            callback,
            &mut item,
            &mut save,
            &ArrayAdapter::new(),
            None,
            None,
            None,
        )
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.inner.delete_item(key)
    }
}

/// Calls `LockRegistry::compute()` for an item whose slot is read-locked
/// by another process, so that the wait loop succeeds and the pool is
/// asked for the item. Computing that nested item evicts its own slot,
/// while the outer call still holds the handle of the first one.
#[test]
fn testEvictingASlotKeepsTheHandlesOfTheOtherSlotsOpen() {
    let _serial = serial();
    let logger = Logger::default();
    let files = [TempFile::new(0), TempFile::new(1)];
    let shared_file = &files[slot(b"foo")];
    let wedged_file = &files[slot(b"bar")];

    let shared = shared_file.hold(false);
    let _wedged = wedged_file.hold(true);

    let pool = OnGetPool {
        inner: ArrayAdapter::new(),
        shared: Mutex::new(Some(shared)),
    };

    let mut item = pool.get_item(b"foo").unwrap();
    let _restore = Restore {
        files: Some(LockRegistry::set_files(
            files.iter().map(TempFile::name).collect(),
        )),
        limit: LockRegistry::set_time_limit(TimeLimit {
            max_execution_time: 2,
            request_time_float: Some(microtime() - 1.5),
        }),
    };
    let mut save = true;

    assert_eq!(
        Value::from("bar"),
        LockRegistry::compute(
            &mut bar,
            &mut item,
            &mut save,
            &pool,
            None,
            Some(&logger),
            None
        )
        .unwrap()
    );
    assert_eq!(
        vec![
            "Item \"{key}\" is locked, waiting for it to be released",
            "Item \"{key}\" not found while lock was released, now retrying",
            "Lock acquired, now computing item \"{key}\"",
        ],
        logger.messages()
    );
}

/// Four requests ask for the same missing item at once, each on its own
/// thread: one computes it, and the others wait and read what it saved.
#[test]
fn parallel_requests_compute_an_item_once() {
    let _serial = serial();
    let file = TempFile::new(0);
    let _restore = Restore {
        files: Some(LockRegistry::set_files(vec![file.name()])),
        limit: LockRegistry::set_time_limit(TimeLimit::default()),
    };
    let pool = ArrayAdapter::new();
    let computed = AtomicUsize::new(0);
    let start = Barrier::new(4);

    let values: Vec<Value> = thread::scope(|scope| {
        let requests: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let mut item = pool.get_item(b"foo").unwrap();
                    let mut compute = |_: &mut CacheItem, _: &mut bool| {
                        computed.fetch_add(1, Ordering::SeqCst);
                        thread::sleep(Duration::from_millis(300));
                        Ok(Value::from("bar"))
                    };
                    start.wait();
                    LockRegistry::compute(
                        &mut compute,
                        &mut item,
                        &mut true,
                        &pool,
                        None,
                        None,
                        None,
                    )
                    .unwrap()
                })
            })
            .collect();
        requests
            .into_iter()
            .map(|request| request.join().unwrap())
            .collect()
    });

    assert_eq!(vec![Value::from("bar"); 4], values);
    assert_eq!(1, computed.load(Ordering::SeqCst));
}
