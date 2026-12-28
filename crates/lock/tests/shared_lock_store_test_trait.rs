//! `SharedLockStoreTestTrait`: the read-lock tests of a
//! `SharedLockStoreInterface` store.
//!
//! Upstream: symfony/lock Tests/Store/SharedLockStoreTestTrait.php

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::SharedLockStoreInterface;

const METHOD: &str = "Symfony\\Component\\Lock\\Tests\\Store\\SharedLockStoreTestTrait::";

/// `__METHOD__` (`$static` true: `static::class.__METHOD__`).
fn resource(class: &str, test: &str, with_class: bool) -> String {
    if with_class {
        format!("{class}{METHOD}{test}")
    } else {
        format!("{METHOD}{test}")
    }
}

fn exists(store: &dyn SharedLockStoreInterface, key: &Key) -> bool {
    store.exists(key).unwrap()
}

fn conflicts(result: php2rs_rustfony_lock::exception::Result<()>) {
    let e = result.expect_err("The store shouldn't save the second key");
    assert!(e.is_conflicted(), "{e:?}");
}

/// `testSharedLockReadFirst`.
pub fn shared_lock_read_first(store: &dyn SharedLockStoreInterface, class: &str) {
    let resource = resource(class, "testSharedLockReadFirst", false);
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);
    let key3 = Key::new(&resource);

    store.save_read(&key1).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));
    assert!(!exists(store, &key3));

    // Assert we can store multiple keys in read mode.
    store.save_read(&key2).unwrap();
    assert!(exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(!exists(store, &key3));

    conflicts(store.save(&key3));

    // The failure of previous attempt should not impact the state of current locks.
    assert!(exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(!exists(store, &key3));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));
    assert!(!exists(store, &key3));

    store.delete(&key2).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
    assert!(!exists(store, &key3));

    store.save(&key3).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
    assert!(exists(store, &key3));

    store.delete(&key3).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
    assert!(!exists(store, &key3));
}

/// `testSharedLockWriteFirst`.
pub fn shared_lock_write_first(store: &dyn SharedLockStoreInterface, class: &str) {
    let resource = resource(class, "testSharedLockWriteFirst", false);
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save(&key1).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    conflicts(store.save_read(&key2));

    // The failure of previous attempt should not impact the state of current locks.
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));

    store.save(&key2).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));

    store.delete(&key2).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
}

/// `uniqid($prefix, true)`: the prefix, 13 hex digits of the time and a
/// random fraction.
fn uniqid(prefix: &str) -> String {
    let now = php2rs_compatibility_tools::value::clock::microtime();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "PHP's uniqid() takes the seconds and microseconds of the time"
    )]
    let (seconds, micros) = (now as u64, ((now.fract()) * 1_000_000.0) as u64);
    let random = php2rs_rustfony_lock::php::random_int(0, 99_999_999);
    format!("{prefix}{seconds:08x}{micros:05x}.{random:08}")
}

/// `testSharedLockReleaseReadLockFirstWriteSecondReadThird`.
pub fn shared_lock_release_read_lock_first_write_second_read_third(
    store: &dyn SharedLockStoreInterface,
    class: &str,
) {
    let resource = uniqid(&resource(
        class,
        "testSharedLockReleaseReadLockFirstWriteSecondReadThird",
        false,
    ));
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save_read(&key1).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));

    store.save(&key1).unwrap();
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    conflicts(store.save_read(&key2));

    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    store.delete(&key1).unwrap();
    assert!(!exists(store, &key1));
    assert!(!exists(store, &key2));
}

/// `testSharedLockPromote`.
pub fn shared_lock_promote(store: &dyn SharedLockStoreInterface, class: &str) {
    let resource = resource(class, "testSharedLockPromote", false);
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save_read(&key1).unwrap();
    store.save_read(&key2).unwrap();
    assert!(exists(store, &key1));
    assert!(exists(store, &key2));

    conflicts(store.save(&key1));

    store.delete(&key1).unwrap();
    store.delete(&key2).unwrap();
}

/// `testSharedLockPromoteAllowed`.
pub fn shared_lock_promote_allowed(store: &dyn SharedLockStoreInterface, class: &str) {
    let resource = resource(class, "testSharedLockPromoteAllowed", true);
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save_read(&key1).unwrap();
    store.save(&key1).unwrap();

    conflicts(store.save_read(&key2));
    assert!(exists(store, &key1));
    assert!(!exists(store, &key2));

    store.delete(&key1).unwrap();
    store.save_read(&key2).unwrap();
    assert!(!exists(store, &key1));
    assert!(exists(store, &key2));

    store.delete(&key2).unwrap();
}

/// `testSharedLockDemote`.
pub fn shared_lock_demote(store: &dyn SharedLockStoreInterface, class: &str) {
    let resource = resource(class, "testSharedLockDemote", true);
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save(&key1).unwrap();
    store.save_read(&key1).unwrap();
    store.save_read(&key2).unwrap();

    assert!(exists(store, &key1));
    assert!(exists(store, &key2));

    store.delete(&key1).unwrap();
    store.delete(&key2).unwrap();
}
