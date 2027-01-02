//! Upstream: symfony/lock Tests/LockTest.php
//!
//! A PHPUnit mock's expectations are checked when the test method has
//! returned, after its locks were destroyed: the tests here drop the lock
//! (PHP's `__destruct()`) before they check the calls.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_rustfony_lock::exception::Result;
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface;
use php2rs_rustfony_lock::store::InMemoryStore;
use php2rs_rustfony_lock::store::expiring_store_trait::check_not_expired;
use php2rs_rustfony_lock::{
    Exception, ExceptionClass, Key, Lock, LockInterface, SharedLockInterface, Store,
};
use psr_log::{ContextValue, LogLevel};
use rstest::rstest;

use crate::support::{Kind, MockStore, TestLogger, method, time_sensitive};

fn key(test: &str) -> Key {
    Key::new(method("LockTest", test))
}

fn mock(kind: Kind) -> MockStore {
    MockStore::new(kind)
}

/// `$store->method('save')->willReturnCallback(...)`: succeeds or throws
/// `LockConflictedException('boom')` at random.
fn random_conflict(_: &Key, _: f64) -> Result<bool> {
    if php2rs_rustfony_lock::php::random_int(0, 1) == 1 {
        return Ok(false);
    }
    Err(Exception::new(ExceptionClass::LockConflicted, "boom"))
}

fn is_releasing(e: &Exception) -> bool {
    e.is_a("Symfony\\Component\\Lock\\Exception\\LockReleasingException")
}

#[rstest]
#[case::acquire(Lock::acquire, "save")]
#[case::acquire_read(Lock::acquire_read, "saveRead")]
fn testBlockingRetryStartsWithAFreshLifetime(
    #[case] acquire: fn(&Lock, bool) -> Result<bool>,
    #[case] save: &'static str,
) {
    let mut attempt = 0;
    let store = Arc::new(mock(Kind::Shared).on(save, move |key, _| {
        attempt += 1;
        if attempt == 1 {
            key.reduce_lifetime(0.0);
            return Err(Exception::conflicted());
        }

        key.reduce_lifetime(30.0);
        Ok(false)
    }));

    let lock = Lock::new(
        key("testBlockingRetryStartsWithAFreshLifetime"),
        store.shared(),
        None,
        true,
    );
    assert!(acquire(&lock, true).unwrap());
    assert_eq!(2, store.count(save));
}

#[test]
fn testAcquireNoBlocking() {
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(key("testAcquireNoBlocking"), store.shared(), None, true);

    assert!(lock.acquire(false).unwrap());
    drop(lock);
    assert_eq!(1, store.count("save"));
}

#[test]
fn testAcquireNoBlockingWithPersistingStoreInterface() {
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testAcquireNoBlockingWithPersistingStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire(false).unwrap());
    drop(lock);
    assert_eq!(1, store.count("save"));
}

#[test]
fn testAcquireBlockingWithPersistingStoreInterface() {
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testAcquireBlockingWithPersistingStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire(true).unwrap());
    drop(lock);
    assert_eq!(1, store.count("save"));
}

#[test]
fn testAcquireBlockingRetryWithPersistingStoreInterface() {
    let store = Arc::new(
        mock(Kind::Persisting)
            .on("save", random_conflict)
            .returns("exists", &[true, false]),
    );
    let lock = Lock::new(
        key("testAcquireBlockingRetryWithPersistingStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire(true).unwrap());
}

#[test]
fn testAcquireReturnsFalse() {
    let store = Arc::new(
        mock(Kind::Persisting)
            .throws("save", Exception::conflicted())
            .returns("exists", &[true, false]),
    );
    let lock = Lock::new(key("testAcquireReturnsFalse"), store.shared(), None, true);

    assert!(!lock.acquire(false).unwrap());
    drop(lock);
    assert_eq!(1, store.count("save"));
}

#[test]
fn testAcquireReturnsFalseStoreInterface() {
    let store = Arc::new(
        mock(Kind::Persisting)
            .throws("save", Exception::conflicted())
            .returns("exists", &[true, false]),
    );
    let lock = Lock::new(
        key("testAcquireReturnsFalseStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(!lock.acquire(false).unwrap());
    drop(lock);
    assert_eq!(1, store.count("save"));
}

#[test]
fn testAcquireBlockingWithBlockingStoreInterface() {
    let store = Arc::new(mock(Kind::Blocking).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testAcquireBlockingWithBlockingStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire(true).unwrap());
    drop(lock);
    assert_eq!(0, store.count("save"));
    assert_eq!(1, store.count("waitAndSave"));
}

/// `->with($key, $ttl)`: the calls of `method` were with an equal key
/// and this TTL.
fn assert_called_with(store: &MockStore, method: &str, key: &Key, ttl: f64) {
    for call in store.calls(method) {
        assert!(call.key == *key, "{call:?}");
        assert!((call.ttl - ttl).abs() < f64::EPSILON, "{call:?}");
    }
}

#[test]
fn testAcquireSetsTtl() {
    let key = key("testAcquireSetsTtl");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    lock.acquire(false).unwrap();
    drop(lock);
    assert_eq!(1, store.count("save"));
    assert_eq!(1, store.count("putOffExpiration"));
    assert_called_with(&store, "putOffExpiration", &key, 10.0);
}

#[test]
fn testRefresh() {
    let key = key("testRefresh");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    lock.refresh(None).unwrap();
    drop(lock);
    assert_eq!(1, store.count("putOffExpiration"));
    assert_called_with(&store, "putOffExpiration", &key, 10.0);
}

#[test]
fn testRefreshCustom() {
    let key = key("testRefreshCustom");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    lock.refresh(Some(20.0)).unwrap();
    drop(lock);
    assert_eq!(1, store.count("putOffExpiration"));
    assert_called_with(&store, "putOffExpiration", &key, 20.0);
}

#[test]
fn testIsAquired() {
    let key = key("testIsAquired");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true, false]));
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    assert!(lock.is_acquired().unwrap());
    drop(lock);
    assert_eq!(2, store.count("exists"));
    assert_called_with(&store, "exists", &key, 0.0);
}

#[test]
fn testRelease() {
    let key = key("testRelease");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[false]));
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    lock.release().unwrap();
    drop(lock);
    assert_eq!(1, store.count("delete"));
    assert_eq!(1, store.count("exists"));
    assert_called_with(&store, "delete", &key, 0.0);
    assert_called_with(&store, "exists", &key, 0.0);
}

#[test]
fn testReleaseStoreInterface() {
    let key = key("testReleaseStoreInterface");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[false]));
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    lock.release().unwrap();
    drop(lock);
    assert_eq!(1, store.count("delete"));
    assert_eq!(1, store.count("exists"));
    assert_called_with(&store, "delete", &key, 0.0);
}

#[test]
fn testReleaseOnDestruction() {
    let store = Arc::new(mock(Kind::Blocking).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testReleaseOnDestruction"),
        store.shared(),
        Some(10.0),
        true,
    );

    lock.acquire(false).unwrap();
    drop(lock);
    assert_eq!(1, store.count("delete"));
}

#[test]
fn testNoAutoReleaseWhenNotConfigured() {
    let store = Arc::new(mock(Kind::Blocking).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testNoAutoReleaseWhenNotConfigured"),
        store.shared(),
        Some(10.0),
        false,
    );

    lock.acquire(false).unwrap();
    drop(lock);
    assert_eq!(0, store.count("delete"));
}

#[test]
fn testReleaseOnDestructionAfterFailedPromotion() {
    let store: Store = Arc::new(InMemoryStore::new());
    let resource = method("LockTest", "testReleaseOnDestructionAfterFailedPromotion");
    let lock = Lock::new(Key::new(&resource), Arc::clone(&store), None, true);
    let other = Lock::new(Key::new(&resource), store, None, true);

    assert!(lock.acquire_read(false).unwrap());
    assert!(other.acquire_read(false).unwrap());
    assert!(!lock.acquire(false).unwrap());

    drop(lock);

    assert!(other.acquire(false).unwrap());
}

#[test]
fn testReleaseOnDestructionAfterFailedDemotion() {
    let store = Arc::new(
        mock(Kind::Shared)
            .throws("saveRead", Exception::conflicted())
            .returns("exists", &[true, false]),
    );
    let lock = Lock::new(
        key("testReleaseOnDestructionAfterFailedDemotion"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire(false).unwrap());
    assert!(!lock.acquire_read(false).unwrap());

    drop(lock);
    assert_eq!(1, store.count("delete"));
}

/// The store of `testFailedAcquireKeepsTheLifetimeOfTheLockThatIsHeld`.
fn store_with_conflict(conflict: &Arc<AtomicBool>) -> MockStore {
    let save = |conflict: Arc<AtomicBool>| {
        move |key: &Key, _: f64| {
            key.reduce_lifetime(300.0);

            if conflict.load(Ordering::SeqCst) {
                return Err(Exception::conflicted());
            }
            Ok(false)
        }
    };
    mock(Kind::Shared)
        .on("save", save(Arc::clone(conflict)))
        .on("saveRead", save(Arc::clone(conflict)))
        .on("exists", |key, _| Ok(!key.is_expired()))
        .on("putOffExpiration", |key, ttl| {
            key.reduce_lifetime(ttl);
            Ok(false)
        })
}

/// `assertEqualsWithDelta($expected, $lock->getRemainingLifetime(), 0.1)`.
#[track_caller]
fn assert_remaining_lifetime(expected: f64, lock: &Lock) {
    let lifetime = lock.get_remaining_lifetime().unwrap();
    assert!((expected - lifetime).abs() <= 0.1, "{lifetime}");
}

#[rstest]
#[case::read_after_write(Lock::acquire, Lock::acquire_read)]
#[case::write_after_read(Lock::acquire_read, Lock::acquire)]
fn testFailedAcquireKeepsTheLifetimeOfTheLockThatIsHeld(
    #[case] first: fn(&Lock, bool) -> Result<bool>,
    #[case] second: fn(&Lock, bool) -> Result<bool>,
) {
    let _clock = time_sensitive();
    let conflict = Arc::new(AtomicBool::new(false));
    let store = Arc::new(store_with_conflict(&conflict));
    let lock = Lock::new(
        key("testFailedAcquireKeepsTheLifetimeOfTheLockThatIsHeld"),
        store.shared(),
        Some(10.0),
        false,
    );

    assert!(first(&lock, false).unwrap());
    php2rs_rustfony_lock::php::sleep(4);
    conflict.store(true, Ordering::SeqCst);
    assert!(!second(&lock, false).unwrap());

    assert_remaining_lifetime(6.0, &lock);
    php2rs_rustfony_lock::php::sleep(7);
    assert!(lock.is_expired());
}

#[rstest]
#[case::acquire(|lock: &Lock| lock.acquire(false).map(drop), "save")]
#[case::acquire_read(|lock: &Lock| lock.acquire_read(false).map(drop), "saveRead")]
#[case::refresh(|lock: &Lock| lock.refresh(None), "putOffExpiration")]
fn testStoreFailureCannotExtendAnExistingLease(
    #[case] operation: fn(&Lock) -> Result<()>,
    #[case] method: &'static str,
) {
    let _clock = time_sensitive();
    let key = key("testStoreFailureCannotExtendAnExistingLease");
    key.reduce_lifetime(10.0);
    let store = Arc::new(mock(Kind::Shared).on(method, |key, _| {
        key.reduce_lifetime(300.0);

        Err(Exception::new(
            ExceptionClass::runtime(),
            "Store unavailable",
        ))
    }));
    let lock = Lock::new(key, store.shared(), Some(300.0), false);

    php2rs_rustfony_lock::php::sleep(4);
    let e = operation(&lock).expect_err("The store error should be reported.");
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\LockAcquiringException"),
        "{e:?}"
    );
    assert_remaining_lifetime(6.0, &lock);
    php2rs_rustfony_lock::php::sleep(7);
    assert!(lock.is_expired());
}

#[test]
fn testReleaseThrowsExceptionWhenDeletionFail() {
    let key = key("testReleaseThrowsExceptionWhenDeletionFail");
    let store = Arc::new(
        mock(Kind::Persisting)
            .throws("delete", Exception::runtime("Boom"))
            .returns("exists", &[true]),
    );
    let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

    let e = lock.release().unwrap_err();
    assert!(is_releasing(&e), "{e:?}");
    drop(lock);
    assert_eq!(1, store.count("delete"));
    assert_eq!(0, store.count("exists"));
    assert_called_with(&store, "delete", &key, 0.0);
}

#[test]
fn testReleaseThrowsExceptionWhenExistsFail() {
    let key = key("testReleaseThrowsExceptionWhenExistsFail");
    let previous = Exception::runtime("Connection lost");
    let store = Arc::new(mock(Kind::Persisting).throws("exists", previous.clone()));
    let lock = Lock::new(key, store.shared(), Some(10.0), true);

    let e = lock
        .release()
        .expect_err("A LockReleasingException should have been thrown.");
    assert!(is_releasing(&e), "{e:?}");
    assert!(e.previous().is_some_and(|p| p.same(&previous)));
    drop(lock);
    assert_eq!(1, store.count("delete"));
    assert_eq!(1, store.count("exists"));
}

#[test]
fn testReleaseThrowsExceptionIfNotWellDeleted() {
    let key = key("testReleaseThrowsExceptionIfNotWellDeleted");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true]));
    let lock = Lock::new(key, store.shared(), Some(10.0), true);

    let e = lock.release().unwrap_err();
    assert!(is_releasing(&e), "{e:?}");
    drop(lock);
    assert_eq!(1, store.count("delete"));
    assert_eq!(1, store.count("exists"));
}

/// `['resource' => $key]` holds this very key.
fn context_is_key(context: &[(String, ContextValue)], key: &Key) -> bool {
    matches!(
        context,
        [(name, ContextValue::Value(value))]
            if name == "resource" && Key::from_value(value).is_some_and(|k| k.same(key))
    )
}

#[test]
fn testReleaseThrowsAndLog() {
    let key = key("testReleaseThrowsAndLog");
    let store = Arc::new(mock(Kind::Persisting).returns("exists", &[true]));
    let logger = Arc::new(TestLogger::default());
    let mut lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);
    lock.set_logger(Arc::clone(&logger) as php2rs_rustfony_lock::Logger);

    let e = lock.release().unwrap_err();
    assert!(is_releasing(&e), "{e:?}");
    drop(lock);

    let notices: Vec<_> = logger
        .logs()
        .into_iter()
        .filter(|(level, _, _)| *level == LogLevel::Notice)
        .collect();
    // `$this->atLeastOnce()`.
    assert_ne!(0, notices.len());
    for (_, message, context) in notices {
        assert_eq!("Failed to release the \"{resource}\" lock.", message);
        assert!(context_is_key(&context, &key), "{context:?}");
    }
    assert_eq!(1, store.count("delete"));
    assert_eq!(1, store.count("exists"));
}

#[test]
fn testSuccessReleaseLog() {
    let key = Key::new(php2rs_rustfony_lock::php::random_int(100, 1000).to_string());
    let store: Store = Arc::new(InMemoryStore::new());
    let logger = Arc::new(TestLogger::default());
    let mut lock = Lock::new(key.clone(), store, Some(10.0), true);
    lock.set_logger(Arc::clone(&logger) as php2rs_rustfony_lock::Logger);

    lock.release().unwrap();

    let logs = logger.logs();
    assert_eq!(1, logs.len(), "{logs:?}");
    assert_eq!(LogLevel::Debug, logs[0].0);
    assert_eq!("Successfully released the \"{resource}\" lock.", logs[0].1);
    assert!(context_is_key(&logs[0].2, &key), "{:?}", logs[0].2);
}

/// `provideExpiredDates`: the TTLs (`None`: `resetLifetime()`) and
/// whether the lock is then expired.
fn provide_expired_dates() -> Vec<(Vec<Option<f64>>, bool)> {
    vec![
        (vec![Some(-0.1)], true),
        (vec![Some(0.1), Some(-0.1)], true),
        (vec![Some(-0.1), Some(0.1)], true),
        (vec![], false),
        (vec![Some(0.1)], false),
        (vec![Some(-0.1), None], false),
    ]
}

fn expiration(test: &str) {
    for (ttls, expected) in provide_expired_dates() {
        let key = key(test);
        let store = Arc::new(mock(Kind::Persisting));
        let lock = Lock::new(key.clone(), store.shared(), Some(10.0), true);

        for ttl in &ttls {
            match ttl {
                None => key.reset_lifetime(),
                Some(ttl) => key.reduce_lifetime(*ttl),
            }
        }
        assert_eq!(expected, lock.is_expired(), "{ttls:?}");
    }
}

#[test]
fn testExpiration() {
    expiration("testExpiration");
}

#[test]
fn testExpirationStoreInterface() {
    expiration("testExpirationStoreInterface");
}

#[test]
fn testAcquireReadNoBlockingWithSharedLockStoreInterface() {
    let store = Arc::new(mock(Kind::Shared).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testAcquireReadNoBlockingWithSharedLockStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire_read(false).unwrap());
    drop(lock);
    assert_eq!(1, store.count("saveRead"));
}

/// The anonymous store of the `*TwiceWithExpiration` tests: keys by
/// instance, with a 30 second initial TTL (`ExpiringStoreTrait`).
#[derive(Debug, Default)]
struct ExpiringStore {
    keys: Mutex<Vec<Key>>,
}

const INITIAL_TTL: f64 = 30.0;

impl PersistingStoreInterface for ExpiringStore {
    fn save(&self, key: &Key) -> Result<()> {
        key.reduce_lifetime(INITIAL_TTL);
        {
            let mut keys = self.keys.lock().unwrap();
            if !keys.iter().any(|k| k.same(key)) {
                keys.push(key.clone());
            }
        }
        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        self.keys.lock().unwrap().retain(|k| !k.same(key));
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        Ok(self.keys.lock().unwrap().iter().any(|k| k.same(key)))
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        key.reduce_lifetime(ttl);
        check_not_expired(self, key)
    }
}

#[test]
fn testAcquireReadTwiceWithExpiration() {
    let _clock = time_sensitive();
    let key = key("testAcquireReadTwiceWithExpiration");
    let store: Store = Arc::new(ExpiringStore::default());
    let ttl = 1;
    let lock = Lock::new(key, store, Some(1.0), true);

    assert!(lock.acquire_read(false).unwrap());
    lock.release().unwrap();
    php2rs_rustfony_lock::php::sleep(ttl + 1);
    assert!(lock.acquire_read(false).unwrap());
    lock.release().unwrap();
}

#[test]
fn testAcquireTwiceWithExpiration() {
    let _clock = time_sensitive();
    let key = key("testAcquireTwiceWithExpiration");
    let store: Store = Arc::new(ExpiringStore::default());
    let ttl = 1;
    let lock = Lock::new(key, store, Some(1.0), true);

    assert!(lock.acquire(false).unwrap());
    lock.release().unwrap();
    php2rs_rustfony_lock::php::sleep(ttl + 1);
    assert!(lock.acquire(false).unwrap());
    lock.release().unwrap();
}

#[test]
fn testAcquireReadBlockingWithBlockingSharedLockStoreInterface() {
    let store = Arc::new(mock(Kind::BlockingShared).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testAcquireReadBlockingWithBlockingSharedLockStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire_read(true).unwrap());
    drop(lock);
    assert_eq!(1, store.count("waitAndSaveRead"));
}

#[test]
fn testAcquireReadBlockingWithSharedLockStoreInterface() {
    let store = Arc::new(
        mock(Kind::Shared)
            .on("saveRead", random_conflict)
            .returns("exists", &[true, false]),
    );
    let lock = Lock::new(
        key("testAcquireReadBlockingWithSharedLockStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire_read(true).unwrap());
}

#[test]
fn testAcquireReadBlockingWithBlockingLockStoreInterface() {
    let store = Arc::new(mock(Kind::Blocking).returns("exists", &[true, false]));
    let lock = Lock::new(
        key("testAcquireReadBlockingWithBlockingLockStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire_read(true).unwrap());
    drop(lock);
    assert_eq!(1, store.count("waitAndSave"));
}

#[test]
fn testAcquireReadBlockingWithPersistingStoreInterface() {
    let store = Arc::new(
        mock(Kind::Persisting)
            .on("save", random_conflict)
            .returns("exists", &[true, false]),
    );
    let lock = Lock::new(
        key("testAcquireReadBlockingWithPersistingStoreInterface"),
        store.shared(),
        None,
        true,
    );

    assert!(lock.acquire_read(true).unwrap());
}
