//! Port of SemaphoreBundleTest.php. The shutdown test skips without a
//! server at `REDIS_HOST`, as upstream's.
//!
//! Upstream: symfony/semaphore Tests/SemaphoreBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_semaphore::SemaphoreInterface as _;
use php2rs_rustfony_semaphore::bundle::SemaphoreBundle;
use php2rs_rustfony_semaphore::bundle::services::{
    SEMAPHORE_FACTORY, register_classes, semaphore_factory_of,
};
use php2rs_rustfony_semaphore::store::redis_store::RedisStore;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_cache::redis_trait::RedisConnection;
use symfony_dependency_injection::bundle_support::service::{Service, add_class, argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_dependency_injection::loader::configurator::{inline_service, service};
use symfony_lock::dependency_injection::LOCK_FACTORY;
use symfony_lock::store::in_memory_store;

use crate::store::abstract_redis_store_test_case as redis;

const HOLDER: &str = "Symfony\\Component\\Semaphore\\Tests\\SelfReferencingFactoryHolder";

/// `class SelfReferencingFactoryHolder`: a service that holds the
/// factory. Rust has no garbage collector: the test holds the store.
fn register_holder(registry: &mut ClassRegistry) {
    add_class(registry, HOLDER, &[], |arguments| {
        Ok(Service::new(HOLDER, argument(arguments, 0, "factory")).into_value())
    });
}

#[test]
fn testSemaphoreFactoriesAreRegistered() {
    let kernel = TestKernel::new(
        "Symfony\\Component\\Semaphore\\Tests\\TestSemaphoreKernel",
        &registry(|registry| {
            register_classes(registry);
            symfony_lock::dependency_injection::register_classes(registry);
        }),
        || [Arc::new(SemaphoreBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        container.extension("semaphore", php_array!["default" => "lock://"], false)?;
        container
            .services()?
            .set(Some("lock.default.factory"), Some(LOCK_FACTORY))?
            .args(php_array![inline_service(Some(in_memory_store::CLASS))])?;
        public_aliases(
            container,
            &[("test.semaphore.factory", "semaphore.factory")],
        )
    })
    .boot();

    let factory = get(&kernel, "test.semaphore.factory");
    assert_instance_of(SEMAPHORE_FACTORY, &factory);
    let semaphore = semaphore_factory_of(&factory)
        .unwrap()
        .create_semaphore("resource", 2, 1, 300.0, true)
        .unwrap();
    assert!(semaphore.acquire().unwrap());
    semaphore.release().unwrap();
}

#[test]
fn testShutdownClosesTheConnectionsOfStoresInAReferenceCycle() {
    if !redis::redis_available() {
        return;
    }
    let dsn = format!("redis://{}", redis::redis_host());
    let kernel = TestKernel::new(
        "Symfony\\Component\\Semaphore\\Tests\\ShutdownSemaphoreKernel",
        &registry(|registry| {
            register_classes(registry);
            register_holder(registry);
        }),
        || [Arc::new(SemaphoreBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        container.extension("semaphore", php_array!["default" => dsn.as_str()], false)?;
        let _ = container
            .services()?
            .set(Some("test.factory_holder"), Some(HOLDER))?
            .args(php_array![service("semaphore.factory")])?
            .public();
        Ok(())
    })
    .boot();

    let holder = get(&kernel, "test.factory_holder");
    let factory = semaphore_factory_of(Service::of(&holder).unwrap()).unwrap();
    let semaphore = factory
        .create_semaphore("resource", 2, 1, 300.0, true)
        .unwrap();
    assert!(semaphore.acquire().unwrap());
    semaphore.release().unwrap();

    let store = factory
        .store()
        .as_any()
        .unwrap()
        .downcast_ref::<RedisStore>()
        .unwrap();
    let RedisConnection::Redis(redis) = store.connection() else {
        panic!("a RedisProxy is expected");
    };

    get(&kernel, "services_resetter")
        .as_object()
        .unwrap()
        .call_method("reset", &[])
        .unwrap()
        .unwrap();
    assert!(redis.is_lazy_object_initialized());

    kernel.shutdown().unwrap();

    assert!(!redis.is_lazy_object_initialized());
}
