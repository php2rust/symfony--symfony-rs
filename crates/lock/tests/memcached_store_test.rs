//! Upstream: symfony/lock Tests/Store/MemcachedStoreTest.php
//!
//! The `\Memcached` is symfony/cache's port of ext-memcached's client
//! (php-memcached 3.4.0, so `setUpBeforeClass()`'s version check passes).
//! The tests need a memcached server at `MEMCACHED_HOST`, port 11211, and
//! skip without one (`setUpBeforeClass()`); they run one at a time.
//! `testAbortAfterExpiration` is skipped upstream.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use php2rs_rustfony_lock::store::memcached_store::{self, MemcachedInterface, MemcachedStore};
use php2rs_rustfony_lock::{Key, php};
use symfony_cache::php_memcached::{self, Memcached, Server};

use crate::abstract_redis_store_test_case::uniqid;
use crate::support::method;
use crate::{
    abstract_store_test_case as base, expiring_store_test_trait as expiring,
    fresh_key_test_trait as fresh,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\MemcachedStoreTest";

/// `getClockDelay()`.
const CLOCK_DELAY: i32 = 1_000_000;

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\MemcachedStoreTest", name)
}

/// `new \Memcached()` with `addServer(getenv('MEMCACHED_HOST'), 11211)`.
fn memcached(host: &str) -> Memcached {
    let memcached = Memcached::new(None);
    memcached.add_servers(&[Server {
        host: host.as_bytes().to_vec(),
        port: 11211,
        weight: 0,
    }]);
    memcached
}

/// `setUpBeforeClass()`: the host, and the lock of the class's tests;
/// `None` (the tests skip) when the server does not answer.
fn setup() -> Option<(String, MutexGuard<'static, ()>)> {
    static GUARD: Mutex<()> = Mutex::new(());
    let host = std::env::var("MEMCACHED_HOST").unwrap_or_default();
    let memcached = memcached(&host);
    memcached.get(b"foo");
    let code = memcached.get_result_code();
    if host.is_empty()
        || (code != php_memcached::RES_SUCCESS && code != php_memcached::RES_NOTFOUND)
    {
        eprintln!("skipped: Unable to connect to the memcache host");
        return None;
    }
    Some((host, GUARD.lock().unwrap_or_else(PoisonError::into_inner)))
}

/// `getStore()`.
fn get_store(host: &str) -> MemcachedStore {
    MemcachedStore::with_memcached(Arc::new(memcached(host))).unwrap()
}

#[test]
fn testSave() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save(&get_store(&host), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save_with_different_resources(&get_store(&host), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save_with_different_keys_on_same_resources(&get_store(&host), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::another_key_cannot_refresh_the_lock(&get_store(&host), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save_twice(&get_store(&host), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::delete_isolated(&get_store(&host), CLASS);
}

#[test]
fn testExpiration() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    expiring::expiration(&get_store(&host), CLOCK_DELAY);
}

#[test]
fn testRefreshLock() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    expiring::refresh_lock(&get_store(&host), CLOCK_DELAY);
}

#[test]
fn testSetExpiration() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    expiring::set_expiration(&get_store(&host));
}

#[test]
fn testExpiredLockCleaned() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    expiring::expired_lock_cleaned(&get_store(&host), CLASS);
}

#[test]
fn testTtlLongerThanThirtyDays() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let memcached = Arc::new(memcached(&host));

    let store = MemcachedStore::new(
        Arc::clone(&memcached) as Arc<dyn MemcachedInterface>,
        31 * 86400,
    )
    .unwrap();
    let key = Key::new(uniqid(&test_method("testTtlLongerThanThirtyDays")));

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());

    store.put_off_expiration(&key, 45.0 * 86400.0).unwrap();
    assert!(store.exists(&key).unwrap());

    memcached.delete(key.to_string().as_bytes());
    store.put_off_expiration(&key, 45.0 * 86400.0).unwrap();
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

/// `createMock(\Memcached::class)` of `testTtlEndingAfter2038`: `add()`
/// keeps the token, `get()` gives it with CAS 1, and the expirations
/// `add()` and `cas()` are given are recorded.
#[derive(Debug, Default)]
struct MemcachedMock {
    token: Mutex<Option<Value>>,
    adds: Mutex<Vec<i64>>,
    cases: Mutex<Vec<(u64, i64)>>,
}

impl MemcachedInterface for MemcachedMock {
    fn add(&self, _key: &[u8], value: &Value, expiration: i64) -> bool {
        self.adds.lock().unwrap().push(expiration);
        *self.token.lock().unwrap() = Some(value.clone());
        true
    }

    fn cas(&self, cas_token: u64, _key: &[u8], _value: &Value, expiration: i64) -> bool {
        self.cases.lock().unwrap().push((cas_token, expiration));
        true
    }

    fn delete(&self, _key: &[u8]) -> bool {
        false
    }

    fn get(&self, _key: &[u8]) -> Option<Value> {
        self.token.lock().unwrap().clone()
    }

    fn get_extended(&self, _key: &[u8]) -> Option<(Value, u64)> {
        Some((self.token.lock().unwrap().clone().unwrap_or(Value::Null), 1))
    }

    fn get_result_code(&self) -> i64 {
        php_memcached::RES_SUCCESS
    }

    fn get_result_message(&self) -> String {
        String::new()
    }

    fn get_option(&self, _option: i64) -> Value {
        Value::Bool(false)
    }

    fn get_server_list(&self) -> Vec<Server> {
        Vec::new()
    }
}

#[test]
fn testUnavailableMemcachedDoesNotReportLockContention() {
    let store = MemcachedStore::with_memcached(Arc::new(Memcached::new(None))).unwrap();

    let e = store
        .save(&Key::new(test_method(
            "testUnavailableMemcachedDoesNotReportLockContention",
        )))
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\LockStorageException"),
        "{e:?}"
    );
}

/// `createStub(\Memcached::class)` of
/// `testFailedServerRemovedFromThePoolCanBeRetried`: one of two servers is
/// marked dead, so every call fails.
#[derive(Debug)]
struct DeadServerStub;

impl MemcachedInterface for DeadServerStub {
    fn add(&self, _key: &[u8], _value: &Value, _expiration: i64) -> bool {
        false
    }

    fn cas(&self, _cas_token: u64, _key: &[u8], _value: &Value, _expiration: i64) -> bool {
        false
    }

    fn delete(&self, _key: &[u8]) -> bool {
        false
    }

    fn get(&self, _key: &[u8]) -> Option<Value> {
        None
    }

    fn get_extended(&self, _key: &[u8]) -> Option<(Value, u64)> {
        None
    }

    fn get_result_code(&self) -> i64 {
        php_memcached::RES_SERVER_MARKED_DEAD
    }

    fn get_result_message(&self) -> String {
        String::new()
    }

    fn get_option(&self, _option: i64) -> Value {
        Value::Null
    }

    fn get_server_list(&self) -> Vec<Server> {
        ["a", "b"]
            .map(|host| Server {
                host: host.as_bytes().to_vec(),
                port: 0,
                weight: 0,
            })
            .into()
    }
}

#[test]
fn testFailedServerRemovedFromThePoolCanBeRetried() {
    let store = MemcachedStore::with_memcached(Arc::new(DeadServerStub)).unwrap();

    let e = store
        .save(&Key::new(test_method(
            "testFailedServerRemovedFromThePoolCanBeRetried",
        )))
        .unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");
}

#[test]
fn testTtlEndingAfter2038() {
    let memcached = Arc::new(MemcachedMock::default());

    let store = MemcachedStore::new(
        Arc::clone(&memcached) as Arc<dyn MemcachedInterface>,
        100 * 365 * 86400,
    )
    .unwrap();
    let key = Key::new(test_method("testTtlEndingAfter2038"));

    store.save(&key).unwrap();
    store
        .put_off_expiration(&key, 100.0 * 365.0 * 86400.0)
        .unwrap();

    assert_eq!(vec![2_147_483_647], *memcached.adds.lock().unwrap());
    assert_eq!(vec![(1, 2_147_483_647)], *memcached.cases.lock().unwrap());
}

#[test]
fn testInvalidTtl() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store = get_store(&host);
    let e = store
        .put_off_expiration(&Key::new("toto"), 0.1)
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidTtlException"),
        "{e:?}"
    );
}

/// `$key->getState(MemcachedStore::class)`.
fn token(key: &Key) -> Option<Value> {
    key.get_state(memcached_store::CLASS)
}

#[test]
fn testKeysRejectedByMemcachedAreHashed() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let memcached = Arc::new(memcached(&host));
    memcached
        .set_option(php_memcached::OPT_PREFIX_KEY, &Value::from("lock_"))
        .unwrap();
    let store =
        MemcachedStore::with_memcached(Arc::clone(&memcached) as Arc<dyn MemcachedInterface>)
            .unwrap();

    for resource in ["", "a b", "a\nb", &"a".repeat(246)] {
        let key = Key::new(resource);

        store.save(&key).unwrap();
        assert!(store.exists(&key).unwrap(), "{resource:?}");
        assert_eq!(
            token(&key),
            memcached.get(php::sha256_hex(resource.as_bytes()).as_bytes()),
            "{resource:?}"
        );

        store.put_off_expiration(&key, 300.0).unwrap();
        assert!(store.exists(&key).unwrap(), "{resource:?}");

        store.delete(&key).unwrap();
        assert!(!store.exists(&key).unwrap(), "{resource:?}");
    }
}

#[test]
fn testKeysAcceptedByMemcachedAreNotHashed() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let memcached = Arc::new(memcached(&host));
    memcached
        .set_option(php_memcached::OPT_BINARY_PROTOCOL, &Value::Bool(true))
        .unwrap();
    memcached
        .set_option(php_memcached::OPT_PREFIX_KEY, &Value::from("lock_"))
        .unwrap();
    let store =
        MemcachedStore::with_memcached(Arc::clone(&memcached) as Arc<dyn MemcachedInterface>)
            .unwrap();

    for resource in ["a b", &"a".repeat(245)] {
        let key = Key::new(resource);

        store.save(&key).unwrap();
        assert_eq!(
            token(&key),
            memcached.get(resource.as_bytes()),
            "{resource:?}"
        );

        store.delete(&key).unwrap();
    }
}

#[test]
fn testExistsOnFreshKeyDoesNotCreateState() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    fresh::exists_on_fresh_key_does_not_create_state(&get_store(&host));
}

#[test]
fn testDeleteOnFreshKeyDoesNotCreateState() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    fresh::delete_on_fresh_key_does_not_create_state(&get_store(&host));
}

#[test]
fn testPutOffExpirationOnFreshKeyThrows() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    expiring::put_off_expiration_on_fresh_key_throws(&get_store(&host), CLASS);
}
