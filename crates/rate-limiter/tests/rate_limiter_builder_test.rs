//! Upstream: symfony/rate-limiter Tests/RateLimiterBuilderTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::no_limiter::NoLimiter;
use php2rs_rustfony_rate_limiter::policy::sliding_window_limiter::SlidingWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::token_bucket_limiter::TokenBucketLimiter;
use php2rs_rustfony_rate_limiter::{
    AnchorAt, CompoundLimiter, LimiterInterface, RateLimiterBuilder, RateLimiterFactoryInterface,
};
use symfony_lock::LockFactory;
use symfony_lock::store::InMemoryStore;

use crate::support::{date, interval, shared, storage};

fn builder() -> RateLimiterBuilder {
    RateLimiterBuilder::new(shared(&storage()), None)
}

/// `assertInstanceOf(T::class, $factory->create())`.
#[track_caller]
fn assert_creates<T: LimiterInterface>(factory: &dyn RateLimiterFactoryInterface) {
    let limiter = factory.create(None).unwrap();
    assert!((&*limiter as &dyn Any).downcast_ref::<T>().is_some());
}

/// The types tell the interfaces: each method makes a factory.
#[test]
fn testCreateMethodsReturnFactories() {
    let builder = builder();

    assert!(builder.sliding_window("foo", 5, "1 minute").is_ok());
    assert!(builder.fixed_window("foo", 5, "1 minute", None).is_ok());
    assert!(builder.token_bucket("foo", 5, "1 hour", 2).is_ok());
    let noop = builder.noop().unwrap();
    let _: php2rs_rustfony_rate_limiter::CompoundRateLimiterFactory =
        builder.compound(vec![Arc::new(noop)]);
}

#[test]
fn testFactoriesCreateExpectedLimiters() {
    let builder = builder();

    assert_creates::<SlidingWindowLimiter>(&builder.sliding_window("foo", 5, "1 minute").unwrap());
    assert_creates::<FixedWindowLimiter>(
        &builder.fixed_window("foo", 5, "1 minute", None).unwrap(),
    );
    assert_creates::<TokenBucketLimiter>(&builder.token_bucket("foo", 5, "1 hour", 2).unwrap());
    assert_creates::<NoLimiter>(&builder.noop().unwrap());
    assert_creates::<CompoundLimiter>(&builder.compound(vec![Arc::new(builder.noop().unwrap())]));
}

#[test]
fn testAcceptsDateInterval() {
    let builder = builder();
    let interval = interval("PT1M");

    assert_creates::<SlidingWindowLimiter>(&builder.sliding_window("foo", 5, interval).unwrap());
    assert_creates::<FixedWindowLimiter>(&builder.fixed_window("foo", 5, interval, None).unwrap());
    assert_creates::<TokenBucketLimiter>(&builder.token_bucket("foo", 5, interval, 1).unwrap());
}

#[test]
fn testFixedWindowCanBeAnchoredToACalendar() {
    // anchorProvider()
    let anchors: [(&str, AnchorAt); 2] = [
        ("string", "2024-01-01 00:00:00".into()),
        ("DateTimeImmutable", date("2024-01-01 00:00:00").into()),
    ];
    for (name, anchor_at) in anchors {
        let limiter = builder()
            .fixed_window("foo", 2, "1 month", Some(anchor_at))
            .unwrap()
            .create(Some("key"))
            .unwrap();
        limiter.consume(2).unwrap();

        // the window resets on the calendar boundary, not one month after the first hit
        assert_eq!(
            "01 00:00:00",
            limiter
                .consume(1)
                .unwrap()
                .get_retry_after()
                .format("d H:i:s"),
            "{name}"
        );
    }
}

#[test]
fn testLockIsCreatedPerKey() {
    let lock_factory = LockFactory::new(Arc::new(InMemoryStore::new()));
    let builder = RateLimiterBuilder::new(shared(&storage()), Some(Arc::new(lock_factory)));
    let factory = builder.sliding_window("foo", 5, "1 minute").unwrap();

    let first = factory.create(Some("a")).unwrap();
    first.consume(1).unwrap();

    // a second key must not contend with the first one's lock
    factory.create(Some("b")).unwrap().consume(1).unwrap();

    assert!(
        (&*first as &dyn Any)
            .downcast_ref::<SlidingWindowLimiter>()
            .is_some()
    );
}
