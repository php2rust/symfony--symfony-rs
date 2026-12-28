//! Port of Symfony\Component\Cache\Tests\DependencyInjection\CacheCollectorPassTest.php.
//!
//! Which adapters are tag-aware is what the container's class registry
//! says: the test declares `TagAwareAdapter` (and `PhpArrayAdapter`,
//! which is not).
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CacheCollectorPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_cache::adapter::AdapterObject;
use php2rs_rustfony_cache::dependency_injection::{CacheCollectorPass, register_classes};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, ResettableServicePass,
};
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::services_resetter::{self, SERVICES_RESETTER_CLASS};
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

use crate::reset_adapters::ResetPool;

const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const TAG_AWARE_ADAPTER_INTERFACE: &str =
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface";
const TRACEABLE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TraceableAdapter";
const TRACEABLE_TAG_AWARE_ADAPTER: &str =
    "Symfony\\Component\\Cache\\Adapter\\TraceableTagAwareAdapter";
const CACHE_DATA_COLLECTOR: &str = "Symfony\\Component\\Cache\\DataCollector\\CacheDataCollector";

fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(TAG_AWARE_ADAPTER_INTERFACE));
    for class in [TAG_AWARE_ADAPTER, TRACEABLE_TAG_AWARE_ADAPTER] {
        registry
            .add_class(ClassMetadata::class(class).with_interfaces(&[TAG_AWARE_ADAPTER_INTERFACE]));
    }
    for class in [
        ARRAY_ADAPTER,
        FILESYSTEM_ADAPTER,
        PHP_ARRAY_ADAPTER,
        TRACEABLE_ADAPTER,
        CACHE_DATA_COLLECTOR,
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
    Arc::new(registry)
}

/// `['addInstance', [$name, new Reference($id)]]`.
fn add_instance(name: &str, id: &str) -> Value {
    Value::Array(php_array![
        "addInstance",
        PhpArray::list([Value::from(name), Value::from(Reference::new(id))]),
    ])
}

fn factory(reference: &str) -> Value {
    Value::Array(PhpArray::list([
        Value::from(Reference::new(reference)),
        Value::from("setCallbackWrapper"),
    ]))
}

#[test]
fn testProcess() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    let callable = Definition::new(Some("callable"), PhpArray::new());
    callable.set_factory(factory("fs"));
    let wrapper = Definition::new(None, PhpArray::new());
    wrapper
        .add_argument(Value::Null)
        .add_argument(Value::Null)
        .add_argument(callable.to_value());
    container
        .register("fs", Some(FILESYSTEM_ADAPTER))
        .unwrap()
        .add_method_call(
            "setCallbackWrapper",
            PhpArray::list([wrapper.to_value()]),
            false,
        )
        .unwrap()
        .add_tag("cache.pool", PhpArray::new());
    container
        .register("tagged_fs", Some(TAG_AWARE_ADAPTER))
        .unwrap()
        .add_argument(Value::from(Reference::new("fs")))
        .add_tag("cache.pool", PhpArray::new());

    container
        .register(".php.inner", Some(PHP_ARRAY_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", php_array!["name" => "php"]);
    container
        .register("php", Some(TAG_AWARE_ADAPTER))
        .unwrap()
        .add_argument(Value::from(Reference::new(".php.inner")));

    let collector = container
        .register("data_collector.cache", Some(CACHE_DATA_COLLECTOR))
        .unwrap();
    CacheCollectorPass::new().process(&mut container).unwrap();

    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([
            add_instance("fs", "fs"),
            add_instance("tagged_fs", "tagged_fs"),
            add_instance("php", ".php.inner"),
        ])),
        &Value::Array(collector.method_calls())
    ));

    let class = |id: &str| container.find_definition(id).unwrap().class();
    assert_eq!(Some(TRACEABLE_ADAPTER.to_owned()), class("fs"));
    assert_eq!(
        Some(TRACEABLE_TAG_AWARE_ADAPTER.to_owned()),
        container.get_definition("tagged_fs").unwrap().class()
    );

    assert_eq!(Some(TRACEABLE_ADAPTER.to_owned()), class(".php.inner"));
    assert_eq!(
        Some(TAG_AWARE_ADAPTER.to_owned()),
        container.get_definition("php").unwrap().class()
    );

    assert!(
        !collector.is_public(),
        "The \"data_collector.cache\" should be private after processing"
    );

    let inner_fs = container.get_definition("fs.recorder_inner").unwrap();
    let calls = inner_fs.method_calls();
    let wrapper = calls
        .get(&Key::Int(0))
        .and_then(Value::as_array)
        .and_then(|c| c.get(&Key::Int(1)))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::Int(0)))
        .and_then(Definition::from_value)
        .unwrap();
    let callable = Definition::from_value(&wrapper.argument(2).unwrap()).unwrap();
    assert!(phpunit_equals(
        &factory("fs.recorder_inner"),
        &callable.factory()
    ));
}

#[test]
fn testTheInnerPoolKeepsItsResetTag() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    container
        .register("data_collector.cache", Some(CACHE_DATA_COLLECTOR))
        .unwrap();
    container
        .register("fs", Some(FILESYSTEM_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", PhpArray::new())
        .add_tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_shutdown" => "flag"],
        )
        .add_tag("monolog.logger", php_array!["channel" => "cache"]);

    CacheCollectorPass::new().process(&mut container).unwrap();

    let tags = container.get_definition("fs").unwrap().tags();
    assert_eq!(
        vec![
            &Key::from("cache.pool"),
            &Key::from("kernel.reset"),
            &Key::from("monolog.logger")
        ],
        tags.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        php_array!["kernel.reset" => PhpArray::list([Value::Array(
            php_array!["method" => "reset", "on_shutdown" => "flag"],
        )])],
        container
            .get_definition("fs.recorder_inner")
            .unwrap()
            .tags()
    );
}

/// `$container->get($id)`: the lock is released before the service is
/// used, as the resetter's iterator gets services from the builder.
fn get(container: &Mutex<ContainerBuilder>, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

#[test]
fn testTheInnerPoolGetsTheShutdownFlagFromTheResetter() {
    const RESETTABLE_ADAPTER: &str =
        "Symfony\\Component\\Cache\\Tests\\Fixtures\\ResettableAdapter";
    // the pool the container makes: a Rust recorder does not show its own
    let inner = ResetPool::resettable();
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    services_resetter::register_classes(&mut registry);
    let pool = inner.clone();
    registry.add_class(
        ClassMetadata::class(RESETTABLE_ADAPTER)
            .with_constructor(move |_| Ok(Value::new_object(AdapterObject::new(pool.clone())))),
    );

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register("data_collector.cache", Some(CACHE_DATA_COLLECTOR))
        .unwrap();
    container
        .register("services_resetter", Some(SERVICES_RESETTER_CLASS))
        .unwrap()
        .set_public(true);
    container
        .register("pool", Some(RESETTABLE_ADAPTER))
        .unwrap()
        .set_public(true)
        .add_tag("cache.pool", PhpArray::new())
        .add_tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_shutdown" => "flag"],
        );
    container
        .add_compiler_pass(
            Pass::new(ResettableServicePass),
            PassType::BeforeOptimization,
            -32,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(CacheCollectorPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let pool = get(&container, "pool");
    assert_eq!(TRACEABLE_ADAPTER, pool.debug_type());

    let resetter = get(&container, "services_resetter");
    call_method(&resetter, "reset", &[]).unwrap();
    let resetter = get(&container, "services_resetter");
    call_method(&resetter, "reset", &[Value::Bool(true)]).unwrap();

    assert_eq!(vec![vec![], vec![], vec![], vec![true]], inner.resets());
}

#[test]
fn testProcessCacheObjectsAreDecorated() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    let collector = container
        .register("data_collector.cache", Some(CACHE_DATA_COLLECTOR))
        .unwrap();

    container
        .register("cache.object", Some(ARRAY_ADAPTER))
        .unwrap()
        .add_tag("cache.pool", php_array!["name" => "cache.object"]);

    container
        .register(
            "something_is_decorating_cache_object",
            Some(TAG_AWARE_ADAPTER),
        )
        .unwrap()
        .set_public(true)
        .set_decorated_service(Some("cache.object"), None, 0, InvalidBehavior::Exception)
        .unwrap();

    container
        .register("some_service_using_cache_object", Some(TRACEABLE_ADAPTER))
        .unwrap()
        .set_public(true)
        .add_argument(Value::from(Reference::new("cache.object")));

    container
        .add_compiler_pass(
            Pass::new(CacheCollectorPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .unwrap();

    container.compile(false).unwrap();
    assert_eq!(1, collector.method_calls().len());
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([add_instance(
            "cache.object",
            "something_is_decorating_cache_object"
        )])),
        &Value::Array(collector.method_calls())
    ));
}
