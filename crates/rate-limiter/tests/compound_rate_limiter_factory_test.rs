//! Upstream: symfony/rate-limiter Tests/CompoundRateLimiterFactoryTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_rate_limiter::policy::no_limiter::NoLimiter;
use php2rs_rustfony_rate_limiter::{
    CompoundLimiter, CompoundRateLimiterFactory, Error, LimiterInterface,
    RateLimiterFactoryInterface,
};

/// `createMock(RateLimiterFactoryInterface::class)` expecting one
/// `create('foo')`.
#[derive(Default)]
struct FactoryMock {
    calls: Mutex<Vec<Option<String>>>,
}

impl RateLimiterFactoryInterface for FactoryMock {
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error> {
        self.calls.lock().unwrap().push(key.map(str::to_owned));
        Ok(Arc::new(NoLimiter))
    }
}

#[test]
fn testCreate() {
    let factory1 = Arc::new(FactoryMock::default());
    let factory2 = Arc::new(FactoryMock::default());

    let compound_factory = CompoundRateLimiterFactory::new(vec![
        Arc::clone(&factory1) as Arc<dyn RateLimiterFactoryInterface>,
        Arc::clone(&factory2) as Arc<dyn RateLimiterFactoryInterface>,
    ]);

    let limiter = compound_factory.create(Some("foo")).unwrap();
    assert!(
        (&*limiter as &dyn Any)
            .downcast_ref::<CompoundLimiter>()
            .is_some()
    );
    assert_eq!(
        vec![Some("foo".to_owned())],
        *factory1.calls.lock().unwrap()
    );
    assert_eq!(
        vec![Some("foo".to_owned())],
        *factory2.calls.lock().unwrap()
    );
}

/// A mock as the factory a name stands for.
fn named(name: &str, factory: &Arc<FactoryMock>) -> (Key, Arc<dyn RateLimiterFactoryInterface>) {
    (
        Key::from(name),
        Arc::clone(factory) as Arc<dyn RateLimiterFactoryInterface>,
    )
}

#[test]
fn testCreateWithKeys() {
    let per_user = Arc::new(FactoryMock::default());
    let global_quota = Arc::new(FactoryMock::default());

    let compound_factory = CompoundRateLimiterFactory::with_keys(
        vec![
            named("per_user", &per_user),
            named("global_quota", &global_quota),
        ],
        vec![(Key::from("global_quota"), "global".to_owned())],
    );

    let limiter = compound_factory.create(Some("foo")).unwrap();
    assert!(
        (&*limiter as &dyn Any)
            .downcast_ref::<CompoundLimiter>()
            .is_some()
    );
    assert_eq!(
        vec![Some("foo".to_owned())],
        *per_user.calls.lock().unwrap()
    );
    assert_eq!(
        vec![Some("global".to_owned())],
        *global_quota.calls.lock().unwrap()
    );
}

#[test]
fn testCreateThrowsOnUnknownFactoryInKeys() {
    let factory1 = Arc::new(FactoryMock::default());
    let factory2 = Arc::new(FactoryMock::default());

    let compound_factory = CompoundRateLimiterFactory::with_keys(
        vec![named("first", &factory1), named("second", &factory2)],
        vec![(Key::from("unknown"), "global".to_owned())],
    );

    let error = compound_factory.create(Some("foo")).err().unwrap();
    assert!(error.is_a("LogicException"));
    assert_eq!(
        "Unknown rate limiter(s) \"unknown\" in the \"$keys\" argument of \"Symfony\\Component\\RateLimiter\\CompoundRateLimiterFactory\".",
        error.message()
    );
    for factory in [factory1, factory2] {
        assert_eq!(vec![Some("foo".to_owned())], *factory.calls.lock().unwrap());
    }
}
