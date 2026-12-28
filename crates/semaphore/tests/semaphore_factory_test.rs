//! Upstream: symfony/semaphore Tests/SemaphoreFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_semaphore::{Key, SemaphoreFactory, SemaphoreInterface as _};
use psr_log::NullLogger;
use rstest::rstest;

use crate::support::{MockStore, store};

#[rstest]
fn testCreateSemaphore(store: Arc<MockStore>) {
    let mut factory = SemaphoreFactory::new(store.shared());
    factory.set_logger(Arc::new(NullLogger));

    let semaphore1 = factory.create_semaphore("foo", 4, 1, 300.0, true).unwrap();
    let semaphore2 = factory.create_semaphore("foo", 4, 1, 300.0, true).unwrap();

    // lock1 and lock2 don't share the same state
    semaphore1.acquire().unwrap();
    semaphore2.acquire().unwrap();

    let keys = store.calls("save");
    assert_eq!(2, keys.len());
    assert!(!keys[0].key.same(&keys[1].key));
}

#[rstest]
fn testCreateSemaphoreFromKey(store: Arc<MockStore>) {
    let mut factory = SemaphoreFactory::new(store.shared());
    factory.set_logger(Arc::new(NullLogger));

    let key = Key::with_limit("foo", 4).unwrap();
    let semaphore1 = factory.create_semaphore_from_key(key.clone(), 300.0, true);
    let semaphore2 = factory.create_semaphore_from_key(key, 300.0, true);

    // lock1 and lock2 share the same state
    semaphore1.acquire().unwrap();
    semaphore2.acquire().unwrap();

    let keys = store.calls("save");
    assert_eq!(2, keys.len());
    assert!(keys[0].key.same(&keys[1].key));
}
