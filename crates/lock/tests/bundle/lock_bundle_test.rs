//! Port of LockBundleTest.php.
//!
//! Upstream: symfony/lock Tests/LockBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_lock::LockInterface as _;
use php2rs_rustfony_lock::bundle::LockBundle;
use php2rs_rustfony_lock::dependency_injection::{LOCK_FACTORY, lock_factory_of, register_classes};
use php2rs_rustfony_lock::store::pdo_store::PdoStore;
use symfony_bundle_test::{TestKernel, VarDir, assert_instance_of, get, public_aliases, registry};
use symfony_dependency_injection::bundle_support::service::{Service, add_class, argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_dependency_injection::loader::configurator::service;

const HOLDER: &str = "Symfony\\Component\\Lock\\Tests\\SelfReferencingFactoryHolder";

/// `class SelfReferencingFactoryHolder`: a service that holds the
/// factory. Rust has no garbage collector: the test holds the store.
fn register_holder(registry: &mut ClassRegistry) {
    add_class(registry, HOLDER, &[], |arguments| {
        Ok(Service::new(HOLDER, argument(arguments, 0, "factory")).into_value())
    });
}

#[test]
fn testLockFactoriesAreRegistered() {
    let kernel = TestKernel::new(
        "Symfony\\Component\\Lock\\Tests\\TestLockKernel",
        &registry(register_classes),
        || [Arc::new(LockBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        container.extension(
            "lock",
            php_array!["default" => "in-memory", "named" => "in-memory"],
            false,
        )?;
        public_aliases(
            container,
            &[
                ("test.lock.factory", "lock.factory"),
                ("test.named.lock.factory", "lock.named.factory"),
            ],
        )
    })
    .boot();

    let factory = get(&kernel, "test.lock.factory");
    assert_instance_of(LOCK_FACTORY, &factory);
    let lock = lock_factory_of(&factory)
        .unwrap()
        .create_lock("resource", Some(300.0), true);
    assert!(lock.acquire(false).unwrap());
    lock.release().unwrap();

    assert_instance_of(LOCK_FACTORY, &get(&kernel, "test.named.lock.factory"));
}

#[test]
fn testShutdownClosesTheConnectionsOfStoresInAReferenceCycle() {
    let var_dir = Arc::new(VarDir::new());
    std::fs::create_dir_all(var_dir.path()).unwrap();
    let dsn = format!("sqlite:{}/lock.db", var_dir.path());
    let kernel = TestKernel::new(
        "Symfony\\Component\\Lock\\Tests\\ShutdownLockKernel",
        &registry(|registry| {
            register_classes(registry);
            register_holder(registry);
        }),
        || [Arc::new(LockBundle::bundle()) as _],
    )
    .in_dir(&var_dir)
    .with_configuration(move |container| {
        container.extension("lock", php_array!["default" => dsn.as_str()], false)?;
        let _ = container
            .services()?
            .set(Some("test.factory_holder"), Some(HOLDER))?
            .args(php_array![service("lock.factory")])?
            .public();
        Ok(())
    })
    .boot();

    let holder = get(&kernel, "test.factory_holder");
    let factory = lock_factory_of(Service::of(&holder).unwrap()).unwrap();
    let lock = factory.create_lock("resource", Some(300.0), true);
    assert!(lock.acquire(false).unwrap());
    lock.release().unwrap();

    let store = factory
        .store()
        .as_any()
        .unwrap()
        .downcast_ref::<PdoStore>()
        .unwrap();

    get(&kernel, "services_resetter")
        .as_object()
        .unwrap()
        .call_method("reset", &[])
        .unwrap()
        .unwrap();
    assert!(store.is_connected());

    kernel.shutdown().unwrap();

    assert!(!store.is_connected());
}
