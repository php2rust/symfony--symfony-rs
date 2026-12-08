//! Port of Symfony\Component\Cache\Tests\DependencyInjection\CacheCollectorPassTest.php.
//!
//! Which adapters are tag-aware is what the container's class registry
//! says: the test declares `TagAwareAdapter` (and `PhpArrayAdapter`,
//! which is not).
//!
//! Upstream: symfony/cache Tests/DependencyInjection/CacheCollectorPassTest.php

use std::sync::Arc;

use php_value::vectors::phpunit_equals;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_cache::dependency_injection::CacheCollectorPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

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
