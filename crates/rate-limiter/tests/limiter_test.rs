//! Upstream: symfony/rate-limiter Tests/LimiterTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::token_bucket_limiter::TokenBucketLimiter;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::{Error, RateLimiterFactory, RateLimiterFactoryInterface, State};
use symfony_lock::LockFactory;
use symfony_lock::store::InMemoryStore;

use crate::support::assert_error;

/// `createStub(StorageInterface::class)`.
struct StorageStub;

impl StorageInterface for StorageStub {
    fn save(&self, _limiter_state: &State) -> Result<(), Error> {
        Ok(())
    }

    fn fetch(&self, _limiter_state_id: &str) -> Result<Option<State>, Error> {
        Ok(None)
    }

    fn delete(&self, _limiter_state_id: &str) -> Result<(), Error> {
        Ok(())
    }
}

/// `createFactory($options)`.
fn create_factory(options: &[(&str, Value)]) -> Result<RateLimiterFactory, Error> {
    let options: PhpArray = options.iter().cloned().collect();
    let lock_factory = LockFactory::new(Arc::new(InMemoryStore::new()));
    Ok(RateLimiterFactory::new(&options, Arc::new(StorageStub))?
        .with_lock_factory(Some(Arc::new(lock_factory))))
}

#[test]
fn testTokenBucket() {
    let mut rate = PhpArray::new();
    rate.insert("interval", Value::from("1 second"));
    let factory = create_factory(&[
        ("id", Value::from("test")),
        ("policy", Value::from("token_bucket")),
        ("limit", Value::from(10)),
        ("rate", Value::from(rate)),
    ])
    .unwrap();
    let limiter = factory.create(Some("127.0.0.1")).unwrap();

    assert!(
        (&*limiter as &dyn Any)
            .downcast_ref::<TokenBucketLimiter>()
            .is_some()
    );
}

#[test]
fn testFixedWindow() {
    let factory = create_factory(&[
        ("id", Value::from("test")),
        ("policy", Value::from("fixed_window")),
        ("limit", Value::from(10)),
        ("interval", Value::from("1 minute")),
    ])
    .unwrap();
    let limiter = factory.create(None).unwrap();

    assert!(
        (&*limiter as &dyn Any)
            .downcast_ref::<FixedWindowLimiter>()
            .is_some()
    );
}

#[test]
fn testWrongInterval() {
    assert_error(
        create_factory(&[
            ("id", Value::from("test")),
            ("policy", Value::from("fixed_window")),
            ("limit", Value::from(10)),
            ("interval", Value::from("1 minut")),
        ]),
        "LogicException",
        "Cannot parse interval \"1 minut\", please use a valid unit as described on https://php.net/datetime.formats#datetime.formats.relative",
    );
}
