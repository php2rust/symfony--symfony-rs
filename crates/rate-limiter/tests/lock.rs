//! The lock each limiter holds while it reads, changes and saves its state
//! (upstream's tests pass only a stub).
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::rate::Rate;
use php2rs_rustfony_rate_limiter::policy::sliding_window_limiter::SlidingWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::token_bucket_limiter::TokenBucketLimiter;
use php2rs_rustfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::{
    Error, LimiterInterface, LimiterLock, LockError, RateLimiterFactory,
    RateLimiterFactoryInterface, State,
};
use symfony_lock::LockFactory;
use symfony_lock::store::InMemoryStore;

use crate::support::interval;

type Log = Arc<Mutex<Vec<&'static str>>>;

/// A lock that logs its calls; `conflict` makes `acquire()` throw.
struct LoggedLock {
    log: Log,
    conflict: bool,
}

impl LimiterLock for LoggedLock {
    fn acquire(&self) -> Result<(), LockError> {
        self.log.lock().unwrap().push("acquire");
        if self.conflict {
            return Err(LockError {
                class: "Symfony\\Component\\Lock\\Exception\\LockConflictedException".to_owned(),
                message: String::new(),
                parents: vec!["RuntimeException".to_owned()],
            });
        }
        Ok(())
    }

    fn release(&self) -> Result<(), LockError> {
        self.log.lock().unwrap().push("release");
        Ok(())
    }
}

/// A storage that logs its calls.
struct LoggedStorage(InMemoryStorage, Log);

impl StorageInterface for LoggedStorage {
    fn save(&self, state: &State) -> Result<(), Error> {
        self.1.lock().unwrap().push("save");
        self.0.save(state)
    }

    fn fetch(&self, id: &str) -> Result<Option<State>, Error> {
        self.1.lock().unwrap().push("fetch");
        self.0.fetch(id)
    }

    fn delete(&self, id: &str) -> Result<(), Error> {
        self.1.lock().unwrap().push("delete");
        self.0.delete(id)
    }
}

/// The three limiters, each with a limit of one and a logged lock.
fn limiters(conflict: bool) -> Vec<(Box<dyn LimiterInterface>, Log)> {
    (0..3)
        .map(|policy| {
            let log = Log::default();
            let storage = Arc::new(LoggedStorage(InMemoryStorage::new(), Arc::clone(&log)));
            let lock: Option<Arc<dyn LimiterLock>> = Some(Arc::new(LoggedLock {
                log: Arc::clone(&log),
                conflict,
            }));
            let hour = interval("PT1H");
            let limiter: Box<dyn LimiterInterface> = match policy {
                0 => Box::new(
                    FixedWindowLimiter::new("test", 1, hour, storage, None)
                        .unwrap()
                        .with_lock(lock),
                ),
                1 => Box::new(
                    SlidingWindowLimiter::new("test", 1, &hour, storage)
                        .unwrap()
                        .with_lock(lock),
                ),
                _ => Box::new(
                    TokenBucketLimiter::new("test", 1, Rate::new(hour, 1).unwrap(), storage)
                        .with_lock(lock),
                ),
            };
            (limiter, log)
        })
        .collect()
}

fn take(log: &Log) -> Vec<&'static str> {
    std::mem::take(&mut *log.lock().unwrap())
}

#[test]
fn the_lock_is_held_around_the_state() {
    for (limiter, log) in limiters(false) {
        assert!(limiter.consume(1).unwrap().is_accepted());
        assert_eq!(take(&log), ["acquire", "fetch", "save", "release"]);

        // refused: the exception leaves the locked part
        assert!(!limiter.consume(1).unwrap().is_accepted());
        assert_eq!(take(&log), ["acquire", "fetch", "release"]);

        // more tokens than the limit: refused before the lock
        assert!(limiter.reserve(2, None).is_err());
        assert_eq!(take(&log), [] as [&str; 0]);

        limiter.reset().unwrap();
        assert_eq!(take(&log), ["acquire", "delete", "release"]);
    }
}

#[test]
fn a_lock_that_cannot_be_acquired_throws() {
    for (limiter, log) in limiters(true) {
        let error = limiter.consume(1).unwrap_err();
        assert_eq!(
            error.class(),
            "Symfony\\Component\\Lock\\Exception\\LockConflictedException"
        );
        assert!(error.is_a("RuntimeException"));
        assert_eq!(take(&log), ["acquire"]);

        // reset() acquires inside its try block, so it releases
        assert!(limiter.reset().is_err());
        assert_eq!(take(&log), ["acquire", "release"]);
    }
}

#[test]
fn the_factory_gives_each_limiter_a_lock() {
    let config = php_array!["id" => "login", "policy" => "fixed_window", "limit" => 100, "interval" => "1 hour"];
    let factory = RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new()))
        .unwrap()
        .with_lock_factory(Some(Arc::new(LockFactory::new(Arc::new(
            InMemoryStore::new(),
        )))));

    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..10 {
                    let limiter = factory.create(Some("ip")).unwrap();
                    assert!(limiter.consume(1).unwrap().is_accepted());
                }
            });
        }
    });

    let limiter = factory.create(Some("ip")).unwrap();
    assert_eq!(limiter.consume(0).unwrap().get_remaining_tokens(), 60);
}
