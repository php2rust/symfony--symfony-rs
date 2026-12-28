//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\AutowiringTypesTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `AutowiringTypes` test case (`functional_app`); `AutowiredServices`
//! (`TestBundle`'s) is declared here. The classes the service receives are
//! also compared with PHP's (`data/functional/AutowiringTypes.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/AutowiringTypesTest.php Tests/Functional/Bundle/TestBundle/AutowiringTypes/AutowiredServices.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::ServiceObject;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\AutowiringTypesTest";

/// `AutowiredServices::class`.
const AUTOWIRED_SERVICES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\AutowiringTypes\\AutowiredServices";

/// `TraceableEventDispatcher::class` (http-kernel's).
const TRACEABLE_EVENT_DISPATCHER: &str =
    "Symfony\\Component\\HttpKernel\\Debug\\TraceableEventDispatcher";

/// `FilesystemAdapter::class`.
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";

/// `new AutowiredServices($dispatcher, $cachePool)`, with its two getters.
pub fn register_services(registry: &mut ClassRegistry) {
    registry.add_implementation(ClassMetadata::class(AUTOWIRED_SERVICES).with_constructor(
        |arguments: &PhpArray| {
            let argument = |index: i64, name: &str| {
                arguments
                    .get(&Key::Int(index))
                    .or_else(|| arguments.get(&Key::from(name)))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            let dispatcher = argument(0, "dispatcher");
            let cache_pool = argument(1, "cachePool");
            Ok(ServiceObject::new(AUTOWIRED_SERVICES)
                .method("getDispatcher", move |_, _| Ok(dispatcher.clone()))
                .method("getCachePool", move |_, _| Ok(cache_pool.clone()))
                .into_value())
        },
    ));
}

/// `static::bootKernel(['test_case' => 'AutowiringTypes'] + $options)`.
fn boot_kernel(case: &Case, debug: Option<bool>) {
    let mut options = php_array!["test_case" => "AutowiringTypes"];
    if let Some(debug) = debug {
        options.insert("debug", Value::Bool(debug));
    }
    case.boot_kernel(&options).expect("bootKernel");
}

/// `self::getContainer()->get('test.autowiring_types.autowired_services')
/// ->$getter()`.
fn autowired(case: &Case, getter: &str) -> Value {
    let Value::Object(container) = case.get_container().expect("getContainer") else {
        panic!("the test container is an object");
    };
    let services = container
        .call_method(
            "get",
            &[Value::from("test.autowiring_types.autowired_services")],
        )
        .expect("get()")
        .expect("the service");
    let Value::Object(services) = services else {
        panic!("AutowiredServices is an object");
    };
    services
        .call_method(getter, &[])
        .expect(getter)
        .expect("the getter's value")
}

/// `$value instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.class() == class || object.instance_of(class))
}

/// The class PHP's `AutowiredServices` received for `key` in the kernel
/// `kernel`.
fn recorded(kernel: &str, key: &str) -> String {
    data("AutowiringTypes").expect("recorded")["kernels"][kernel]["autowired_services"][key]
        .as_str()
        .expect("a class")
        .to_owned()
}

fn class_of(value: &Value) -> String {
    value
        .as_object()
        .map_or_default(|object| object.class().to_owned())
}

#[test]
fn testEventDispatcherAutowiring() {
    with_test_case(CLASS, "event_dispatcher", |case| {
        boot_kernel(case, Some(false));

        let dispatcher = autowired(case, "getDispatcher");
        assert!(
            !instance_of(&dispatcher, TRACEABLE_EVENT_DISPATCHER),
            "The event_dispatcher service should be injected if the debug is not enabled"
        );
        assert_eq!(recorded("config.yml", "dispatcher"), class_of(&dispatcher));

        boot_kernel(case, Some(true));

        let dispatcher = autowired(case, "getDispatcher");
        assert!(
            instance_of(&dispatcher, TRACEABLE_EVENT_DISPATCHER),
            "The debug.event_dispatcher service should be injected if the debug is enabled"
        );
        assert_eq!(
            recorded("config.yml debug", "dispatcher"),
            class_of(&dispatcher)
        );
    });
}

#[test]
fn testCacheAutowiring() {
    with_test_case(CLASS, "cache", |case| {
        boot_kernel(case, None);

        let cache_pool = autowired(case, "getCachePool");
        assert!(instance_of(&cache_pool, FILESYSTEM_ADAPTER));
        assert_eq!(recorded("config.yml", "cache_pool"), class_of(&cache_pool));
    });
}
