//! Upstream: symfony/rate-limiter Tests/LimiterTest.php

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use symfony_rate_limiter::policy::token_bucket_limiter::TokenBucketLimiter;
use symfony_rate_limiter::storage::storage_interface::StorageInterface;
use symfony_rate_limiter::{Error, RateLimiterFactory, RateLimiterFactoryInterface, State};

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

/// `createFactory($options)`. symfony/lock is not ported: the factory
/// takes no `LockFactory`.
fn create_factory(options: PhpArray) -> Result<RateLimiterFactory, Error> {
    RateLimiterFactory::new(&options, Arc::new(StorageStub))
}

#[test]
fn testTokenBucket() {
    let rate: PhpArray = [("interval", Value::from("1 second"))]
        .into_iter()
        .collect();
    let factory = create_factory(
        [
            ("id", Value::from("test")),
            ("policy", Value::from("token_bucket")),
            ("limit", Value::from(10)),
            ("rate", Value::from(rate)),
        ]
        .into_iter()
        .collect(),
    )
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
    let factory = create_factory(
        [
            ("id", Value::from("test")),
            ("policy", Value::from("fixed_window")),
            ("limit", Value::from(10)),
            ("interval", Value::from("1 minute")),
        ]
        .into_iter()
        .collect(),
    )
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
        create_factory(
            [
                ("id", Value::from("test")),
                ("policy", Value::from("fixed_window")),
                ("limit", Value::from(10)),
                ("interval", Value::from("1 minut")),
            ]
            .into_iter()
            .collect(),
        ),
        "LogicException",
        "Cannot parse interval \"1 minut\", please use a valid unit as described on https://php.net/datetime.formats#datetime.formats.relative",
    );
}
