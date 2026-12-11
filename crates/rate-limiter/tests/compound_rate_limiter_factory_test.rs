//! Upstream: symfony/rate-limiter Tests/CompoundRateLimiterFactoryTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use symfony_rate_limiter::policy::no_limiter::NoLimiter;
use symfony_rate_limiter::{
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
