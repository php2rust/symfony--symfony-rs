//! EarlyExpirationMessageTest.php at symfony/cache. The anonymous
//! computation service is a PHP object with `__invoke()` (or `compute()`
//! and the static `staticCompute()`); `$object->compute(...)`,
//! `$class::staticCompute(...)` and `var_dump(...)` are the DI crate's
//! `Closure::from_callable()` of those callables, and `static fn () =>
//! 123` an anonymous closure.
//!
//! Upstream: symfony/cache Tests/Messenger/EarlyExpirationMessageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::ArrayAdapter;
use php2rs_rustfony_cache::array_adapter::ArrayAdapterObject;
use php2rs_rustfony_cache::messenger::{EarlyExpirationMessage, MessageCallback};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::{Container, ReverseContainer, ServiceLocator};

/// `new class { ... }`: an object of the anonymous class `class`.
#[derive(Debug)]
struct ComputationService(&'static str);

impl php2rs_compatibility_tools::value::PhpObject for ComputationService {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `$computationService::class` of the second test.
const COMPUTE_CLASS: &str = "ComputeService@anonymous";

fn reverse_container(services: &[(&str, &Value)]) -> ReverseContainer {
    let container = Container::new(None);
    for (id, service) in services {
        container.set(id, Some((*service).clone())).unwrap();
    }
    ReverseContainer::new(container, Arc::new(ServiceLocator::new(Vec::new())), None)
}

/// `new ArrayAdapter()` as a service, and its item `foo` set to 234.
fn pool_and_item() -> (Value, php2rs_rustfony_cache::CacheItem) {
    let pool = ArrayAdapter::new();
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::Int(234));
    (Value::new_object(ArrayAdapterObject(pool)), item)
}

fn method(target: &Value, method: &str) -> Value {
    Value::Array(PhpArray::list([target.clone(), Value::from(method)]))
}

#[test]
fn testCreate() {
    let (pool, item) = pool_and_item();
    let computation_service = Value::new_object(ComputationService("class@anonymous"));
    let reverse_container = reverse_container(&[
        ("computation_service", &computation_service),
        ("cache_pool", &pool),
    ]);

    let msg = EarlyExpirationMessage::create(
        &reverse_container,
        &method(&computation_service, "__invoke"),
        &item,
        &pool,
    )
    .unwrap();

    assert_eq!("cache_pool", msg.get_pool());
    assert!(pool.identical(&msg.find_pool(&reverse_container).unwrap()));

    assert_eq!(b"foo", msg.get_item().get_key());
    assert!(msg.get_item().get().identical(&Value::Null));
    assert!(item.get().identical(&Value::Int(234)));

    assert_eq!(
        &MessageCallback::Method("@computation_service".to_owned(), "__invoke".to_owned()),
        msg.get_callback()
    );
    assert!(
        msg.get_callback()
            .to_value()
            .identical(&Value::Array(PhpArray::list([
                Value::from("@computation_service"),
                Value::from("__invoke"),
            ])))
    );
    assert!(
        method(&computation_service, "__invoke")
            .identical(&msg.find_callback(&reverse_container).unwrap())
    );

    let msg =
        EarlyExpirationMessage::create(&reverse_container, &computation_service, &item, &pool)
            .unwrap();

    assert_eq!(
        &MessageCallback::Function("@computation_service".to_owned()),
        msg.get_callback()
    );
    assert!(computation_service.identical(&msg.find_callback(&reverse_container).unwrap()));
}

#[test]
fn testCreateWithNonAnonymousClosureBoundToInstance() {
    let (pool, item) = pool_and_item();
    let computation_service = Value::new_object(ComputationService(COMPUTE_CLASS));
    let reverse_container = reverse_container(&[
        ("computation_service", &computation_service),
        ("cache_pool", &pool),
    ]);

    let closure = Value::new_object(Closure::from_callable(
        method(&computation_service, "compute"),
        |_| Ok(Value::Int(123)),
    ));
    let msg = EarlyExpirationMessage::create(&reverse_container, &closure, &item, &pool).unwrap();
    assert_eq!(
        &MessageCallback::Method("@computation_service".to_owned(), "compute".to_owned()),
        msg.get_callback()
    );

    let closure = Value::new_object(Closure::from_callable(
        method(&Value::from(COMPUTE_CLASS), "staticCompute"),
        |_| Ok(Value::Int(123)),
    ));
    let msg = EarlyExpirationMessage::create(&reverse_container, &closure, &item, &pool).unwrap();
    assert_eq!(
        &MessageCallback::Method(COMPUTE_CLASS.to_owned(), "staticCompute".to_owned()),
        msg.get_callback()
    );

    let closure = Value::new_object(Closure::from_callable(Value::from("var_dump"), |_| {
        Ok(Value::Null)
    }));
    let msg = EarlyExpirationMessage::create(&reverse_container, &closure, &item, &pool).unwrap();
    assert_eq!(
        &MessageCallback::Function("var_dump".to_owned()),
        msg.get_callback()
    );

    assert_eq!("cache_pool", msg.get_pool());
}

#[test]
fn testCreateWithAnonymousClosure() {
    let (pool, item) = pool_and_item();
    let reverse_container = reverse_container(&[("cache_pool", &pool)]);

    let msg = EarlyExpirationMessage::create(
        &reverse_container,
        &Closure::object(|_| Ok(Value::Int(123))),
        &item,
        &pool,
    );

    assert!(msg.is_none());
}
