//! Port of RateLimiterBundleTest.php.
//!
//! Upstream: symfony/rate-limiter Tests/RateLimiterBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_rate_limiter_dependency_injection::{RateLimiterBundle, services};
use symfony_bundle_test::{TestKernel, assert_instance_of, get, load, public_aliases, registry};
use symfony_cache::ArrayAdapter;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, RemoveMissingDependenciesPass,
};
use symfony_dependency_injection::kernel::AbstractKernel;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_lock::dependency_injection::LOCK_FACTORY;
use symfony_lock::store::in_memory_store;
use symfony_rate_limiter::service_object::{RATE_LIMITER_FACTORY, RateLimiterFactoryObject};
use symfony_rate_limiter::{CompoundRateLimiterFactory, LimiterInterface, RateLimiterBuilder};

/// A booted `TestRateLimiterKernel`.
fn boot(with_lock: bool) -> Arc<AbstractKernel<TestKernel>> {
    TestKernel::new(
        "Symfony\\Component\\RateLimiter\\Tests\\TestRateLimiterKernel",
        &registry(|registry| {
            services::register_classes(registry);
            symfony_cache::dependency_injection::register_classes(registry);
            symfony_lock::dependency_injection::register_classes(registry);
        }),
        || [Arc::new(RateLimiterBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        let window = |policy: &str, limit: i64| {
            php_array!["policy" => policy, "limit" => limit, "interval" => "1 hour"]
        };
        container.extension(
            "rate_limiter",
            php_array!["limiters" => php_array![
                "main" => window("fixed_window", 3),
                "secondary" => window("sliding_window", 5),
                "both" => php_array!["policy" => "compound", "limiters" => php_array!["main", "secondary"]],
            ]],
            false,
        )?;

        let services = container.services()?;
        services.set(Some("cache.app"), Some(ArrayAdapter::CLASS))?;
        if with_lock {
            services.set(Some("lock.in_memory_store"), Some(in_memory_store::CLASS))?;
            services
                .set(Some("lock.default.factory"), Some(LOCK_FACTORY))?
                .args(php_array![Reference::new("lock.in_memory_store")])?;
            services.alias("lock.factory", "lock.default.factory")?;
        }
        public_aliases(
            container,
            &[
                ("test.limiter", "limiter.main"),
                ("test.compound_limiter", "limiter.both"),
                ("test.builder", "limiter_builder"),
                ("test.cache", "cache.rate_limiter"),
            ],
        )
    })
    .boot()
}

/// `$factory->create('key')`.
fn create(factory: &Value) -> Arc<dyn LimiterInterface> {
    let factory = RateLimiterFactoryObject::of(factory).unwrap();
    factory.create(Some("key")).unwrap()
}

#[test]
fn testLimitersAreRegistered() {
    let kernel = boot(false);

    let factory = get(&kernel, "test.limiter");
    assert_instance_of(RATE_LIMITER_FACTORY, &factory);
    let limiter = create(&factory);
    assert!(limiter.consume(1).unwrap().is_accepted());
    assert!(!limiter.consume(3).unwrap().is_accepted());

    assert_instance_of(
        CompoundRateLimiterFactory::CLASS,
        &get(&kernel, "test.compound_limiter"),
    );
    assert_instance_of(RateLimiterBuilder::CLASS, &get(&kernel, "test.builder"));
    assert_instance_of(ArrayAdapter::CLASS, &get(&kernel, "test.cache"));
}

#[test]
fn testTheDefaultLockFactoryIsWiredWhenItExists() {
    let kernel = boot(true);

    let limiter = create(&get(&kernel, "test.limiter"));

    assert!(limiter.consume(1).unwrap().is_accepted());
    assert_instance_of(RateLimiterBuilder::CLASS, &get(&kernel, "test.builder"));
}

#[test]
fn testTheCachePoolGoesWithTheAppPool() {
    for has_app_pool in [false, true] {
        let mut container = ContainerBuilder::new();
        if has_app_pool {
            container.register("cache.app", None).unwrap();
        }
        let configs = [Value::Array(PhpArray::new())];
        let mut container = load(&RateLimiterBundle::bundle(), &configs, container).unwrap();
        RemoveMissingDependenciesPass
            .process(&mut container)
            .unwrap();

        assert_eq!(has_app_pool, container.has_definition("cache.rate_limiter"));
    }
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let configs = [Value::Array(php_array!["enabled" => false])];
    let container = load(
        &RateLimiterBundle::bundle(),
        &configs,
        ContainerBuilder::new(),
    )
    .unwrap();

    for id in ["limiter", "limiter_builder", "cache.rate_limiter"] {
        assert!(!container.has_definition(id), "{id}");
    }
}
