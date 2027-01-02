//! Upstream: symfony/semaphore Tests/SemaphoreTest.php

use std::sync::Arc;

use php2rs_rustfony_semaphore::{Exception, Key, Semaphore, SemaphoreInterface as _, php};
use rstest::rstest;

use crate::support::{MockStore, store, time_sensitive};

/// `new Key('key', 1)`.
fn key() -> Key {
    Key::with_limit("key", 1).unwrap()
}

/// `->expects($this->once())->method($method)->with($key, $ttl)`.
fn assert_called_once(store: &MockStore, method: &str, key: &Key, ttl: f64) {
    let calls = store.calls(method);
    assert_eq!(1, calls.len(), "{method}: {calls:?}");
    assert!(calls[0].key.same(key));
    assert!((calls[0].ttl - ttl).abs() < f64::EPSILON, "{calls:?}");
}

#[rstest]
fn testAcquireReturnsTrue(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());

    assert!(semaphore.acquire().unwrap());
    assert!(key.get_remaining_lifetime().unwrap() >= 299.0);
    assert_called_once(&store, "save", &key, 300.0);
}

#[rstest]
fn testAcquireReturnsFalse(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());
    store.throws("save", Exception::acquiring(&key, "message"));

    assert!(!semaphore.acquire().unwrap());
    assert_eq!(None, key.get_remaining_lifetime());
    assert_called_once(&store, "save", &key, 300.0);
}

#[rstest]
fn testAcquireThrowException(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());
    store.throws("save", Exception::runtime(""));

    let e = semaphore.acquire().unwrap_err();
    assert!(e.is_a("RuntimeException"), "{e:?}");
    assert_eq!("Failed to acquire the \"key\" semaphore.", e.message());
    assert_called_once(&store, "save", &key, 300.0);
}

#[rstest]
fn testRefresh(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::new(key.clone(), store.shared(), 10.0, true);

    semaphore.refresh(None).unwrap();
    assert!(key.get_remaining_lifetime().unwrap() >= 9.0);
    assert_called_once(&store, "putOffExpiration", &key, 10.0);
}

#[rstest]
fn testRefreshWithCustomTtl(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::new(key.clone(), store.shared(), 10.0, true);

    semaphore.refresh(Some(40.0)).unwrap();
    assert!(key.get_remaining_lifetime().unwrap() >= 39.0);
    assert_called_once(&store, "putOffExpiration", &key, 40.0);
}

#[rstest]
fn testRefreshWhenItFails(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());
    store.throws(
        "putOffExpiration",
        Exception::expired(&key, "message", None),
    );

    let e = semaphore.refresh(None).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreExpiredException"),
        "{e:?}"
    );
    assert_eq!("The semaphore \"key\" has expired: message.", e.message());
    assert_called_once(&store, "putOffExpiration", &key, 300.0);
}

#[rstest]
fn testRefreshWhenItFailsHard(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());
    store.throws("putOffExpiration", Exception::runtime(""));

    let e = semaphore.refresh(None).unwrap_err();
    assert!(e.is_a("RuntimeException"), "{e:?}");
    assert_eq!(
        "Failed to define an expiration for the \"key\" semaphore.",
        e.message()
    );
    assert_called_once(&store, "putOffExpiration", &key, 300.0);
}

#[rstest]
fn testRelease(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());

    semaphore.release().unwrap();
    assert_called_once(&store, "delete", &key, 0.0);
}

#[rstest]
fn testReleaseWhenItFails(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());
    store.throws("delete", Exception::releasing(&key, "message"));

    let e = semaphore.release().unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreReleasingException"),
        "{e:?}"
    );
    assert_eq!(
        "The semaphore \"key\" could not be released: message.",
        e.message()
    );
    assert_called_once(&store, "delete", &key, 0.0);
}

#[rstest]
fn testReleaseWhenItFailsHard(store: Arc<MockStore>) {
    let key = key();
    let semaphore = Semaphore::with_defaults(key.clone(), store.shared());
    store.throws("delete", Exception::runtime(""));

    let e = semaphore.release().unwrap_err();
    assert!(e.is_a("RuntimeException"), "{e:?}");
    assert_eq!("Failed to release the \"key\" semaphore.", e.message());
    assert_called_once(&store, "delete", &key, 0.0);
}

#[rstest]
fn testReleaseOnDestruction(store: Arc<MockStore>) {
    let semaphore = Semaphore::with_defaults(key(), store.shared());
    store.exists_returns(true);

    semaphore.acquire().unwrap();
    drop(semaphore);

    assert_eq!(1, store.calls("delete").len());
}

#[rstest]
fn testNoAutoReleaseWhenNotConfigured(store: Arc<MockStore>) {
    let semaphore = Semaphore::new(key(), store.shared(), 10.0, false);
    store.exists_returns(true);

    semaphore.acquire().unwrap();
    drop(semaphore);

    assert!(store.calls("delete").is_empty());
}

#[rstest]
fn testExpiration(store: Arc<MockStore>) {
    let semaphore = Semaphore::with_defaults(key(), store.shared());
    assert!(!semaphore.is_expired());

    let key = key();
    key.reduce_lifetime(0.0);
    let semaphore = Semaphore::with_defaults(key, store.shared());
    assert!(semaphore.is_expired());
}

#[rstest]
fn testExpirationResetAfter(store: Arc<MockStore>) {
    let _clock = time_sensitive();
    let semaphore = Semaphore::new(key(), store.shared(), 1.0, true);

    semaphore.acquire().unwrap();
    assert!(!semaphore.is_expired());
    semaphore.release().unwrap();

    php::sleep(2);

    semaphore.acquire().unwrap();
    assert!(!semaphore.is_expired());
}

#[rstest]
fn testExpiredPermitStaysExpiredAfterFailedRefresh(store: Arc<MockStore>) {
    let key = key();
    store.throws(
        "putOffExpiration",
        Exception::expired(&key, "expired", None),
    );
    let semaphore = Semaphore::with_defaults(key, store.shared());
    assert!(semaphore.acquire().unwrap());

    let e = semaphore.refresh(None).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\SemaphoreExpiredException"),
        "{e:?}"
    );
    assert!(semaphore.is_expired());
}

#[rstest]
fn testStoreErrorDoesNotChangeTheExpiration(store: Arc<MockStore>) {
    store.throws("putOffExpiration", Exception::runtime("Store unavailable"));
    let semaphore = Semaphore::new(key(), store.shared(), 10.0, true);
    assert!(semaphore.acquire().unwrap());

    let e = semaphore.refresh(Some(300.0)).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\RuntimeException"),
        "{e:?}"
    );
    let remaining = semaphore.get_remaining_lifetime().unwrap();
    assert!((remaining - 10.0).abs() <= 1.0, "{remaining}");
}

#[rstest]
fn testStoreLatencyCountsTowardsExpiration(store: Arc<MockStore>) {
    let _clock = time_sensitive();
    store.sleeps(2);

    let semaphore = Semaphore::new(key(), store.shared(), 1.0, true);
    assert!(semaphore.acquire().unwrap());
    assert!(semaphore.is_expired());

    let other = Key::with_limit("other", 1).unwrap();
    let semaphore = Semaphore::new(other, store.shared(), 30.0, true);
    assert!(semaphore.acquire().unwrap());
    assert!(!semaphore.is_expired());
    semaphore.refresh(Some(1.0)).unwrap();
    assert!(semaphore.is_expired());
}
