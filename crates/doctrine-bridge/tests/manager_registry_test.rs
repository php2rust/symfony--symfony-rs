//! Port of Symfony\Bridge\Doctrine\Tests\ManagerRegistryTest.php, on the
//! containers the DI emitter compiles (`fixtures/doctrine-bridge-containers`)
//! in place of the ones `PhpDumper` writes. The emitter has no `as_files`
//! layout: the provider's `...AsFiles` cases are the same container.
//! `LazyObjectInterface` methods are the DI crate's lazy object functions.
//!
//! Upstream: symfony/doctrine-bridge Tests/ManagerRegistryTest.php

use std::any::Any;
use std::sync::Arc;

use doctrine_bridge_containers_fixture::classes::{DUMMY_MANAGER, OBJECT_MANAGER, registry};
use doctrine_bridge_containers_fixture::{lazy_service, native_lazy_service, non_lazy_service};
use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::manager_registry::{
    ManagerContainer, ManagerRegistry, reset_container_service,
};
use php2rust_doctrine_persistence::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rust_doctrine_persistence::{
    ManagerRegistry as _, ManagerRegistryState, ObjectManager, ObjectRepository, Service,
};
use rstest::rstest;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_object::{
    ServiceObject, initialize_lazy_object, is_lazy_object, is_uninitialized_lazy_object,
};
use symfony_dependency_injection::{Container, InvalidBehavior};

/// A manager service as the registry gives it: the container's object.
struct DummyManagerHandle(Value);

impl ObjectManager for DummyManagerHandle {
    fn find(&self, _: &str, _: &Value) -> Result<Option<Object>, Thrown> {
        panic!("find() is not expected")
    }

    fn persist(&self, _: &Object) -> Result<(), Thrown> {
        panic!("persist() is not expected")
    }

    fn remove(&self, _: &Object) -> Result<(), Thrown> {
        panic!("remove() is not expected")
    }

    fn clear(&self) -> Result<(), Thrown> {
        panic!("clear() is not expected")
    }

    fn detach(&self, _: &Object) -> Result<(), Thrown> {
        panic!("detach() is not expected")
    }

    fn refresh(&self, _: &Object) -> Result<(), Thrown> {
        panic!("refresh() is not expected")
    }

    fn flush(&self) -> Result<(), Thrown> {
        panic!("flush() is not expected")
    }

    fn get_repository(&self, _: &str) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        panic!("getRepository() is not expected")
    }

    fn get_class_metadata(&self, _: &str) -> Result<Arc<dyn ClassMetadata>, Thrown> {
        panic!("getClassMetadata() is not expected")
    }

    fn get_metadata_factory(&self) -> Arc<dyn ClassMetadataFactory> {
        panic!("getMetadataFactory() is not expected")
    }

    fn initialize_object(&self, _: &Object) -> Result<(), Thrown> {
        panic!("initializeObject() is not expected")
    }

    fn is_uninitialized_object(&self, _: &Value) -> bool {
        panic!("isUninitializedObject() is not expected")
    }

    fn contains(&self, _: &Object) -> bool {
        panic!("contains() is not expected")
    }

    fn into_any(self: Arc<Self>) -> Option<Box<dyn Any + Send + Sync>> {
        Some(Box::new(self.0.clone()))
    }
}

/// `setTestContainer($container)`.
struct TestContainer(Arc<Container>);

impl ManagerContainer for TestContainer {
    fn get(&self, id: &str) -> Result<Service, Thrown> {
        Ok(Service::Manager(Arc::new(DummyManagerHandle(get(
            &self.0, id,
        )))))
    }

    fn initialized(&self, id: &str) -> bool {
        self.0.initialized(id)
    }

    fn reset(&self, id: &str) -> Result<(), Thrown> {
        reset_container_service(&self.0, id)
    }
}

/// `new TestManagerRegistry('name', [], ['defaultManager' => 'foo'], ...)`
/// with `setTestContainer($container)`.
fn test_registry(container: &Arc<Container>) -> ManagerRegistry {
    ManagerRegistry::new(
        ManagerRegistryState::new(
            "name",
            Vec::new(),
            vec![("defaultManager".to_owned(), "foo".to_owned())],
            "defaultConnection",
            "defaultManager",
            Some("proxyInterfaceName".to_owned()),
        ),
        Arc::new(TestContainer(Arc::clone(container))),
    )
}

/// `$container->get($id)`.
fn get(container: &Container, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `$registry->resetManager()`: the container's object.
fn reset_manager(registry: &ManagerRegistry) -> Value {
    let manager = registry.reset_manager(None).unwrap();
    *manager.into_any().unwrap().downcast::<Value>().unwrap()
}

fn object(value: &Value) -> &ServiceObject {
    downcast::<ServiceObject>(value).unwrap()
}

/// `assertSame($a, $b)` of two objects.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
        _ => false,
    }
}

/// `$object->bar`.
fn bar(value: &Value) -> Option<Value> {
    object(value).read_property("bar").unwrap()
}

/// `isset($object->bar)`.
fn isset_bar(value: &Value) -> bool {
    bar(value).is_some_and(|v| !matches!(v, Value::Null))
}

/// `$object->bar = $value`.
fn set_bar(value: &Value, bar: i64) {
    object(value)
        .write_property("bar", Value::Int(bar))
        .unwrap();
}

/// `$r->initializeLazyObject($object)`.
fn initialize(value: &Value) -> Value {
    initialize_lazy_object(value).unwrap()
}

#[test]
fn testResetService() {
    let container = lazy_service::container(registry()).unwrap();

    let registry = test_registry(&container);

    let foo = get(&container, "foo");
    set_bar(&foo, 123);
    assert!(isset_bar(&foo));

    reset_manager(&registry);

    assert!(same(&foo, &get(&container, "foo")));
    assert!(object(&foo).instance_of(OBJECT_MANAGER));
    assert!(!isset_bar(&foo));
}

#[rstest]
#[case::non_lazy_service_doctrine_bridge_container(non_lazy_service::container)]
fn testResetNonLazyService(
    #[case] class: fn(
        Arc<symfony_dependency_injection::ClassRegistry>,
    ) -> symfony_dependency_injection::Result<Arc<Container>>,
) {
    let container = class(registry()).unwrap();

    let registry = test_registry(&container);

    let foo = get(&container, "foo");
    set_bar(&foo, 123);

    assert!(same(&foo, &reset_manager(&registry)));
    assert!(same(&foo, &get(&container, "foo")));
    assert_eq!(object(&foo).class(), DUMMY_MANAGER);
    assert_eq!(bar(&foo), Some(Value::Null));

    set_bar(&foo, 456);
    let first_instance = initialize(&foo);
    assert!(!same(&foo, &first_instance));
    assert_eq!(bar(&first_instance), Some(Value::Int(456)));

    reset_manager(&registry);

    assert!(same(&foo, &get(&container, "foo")));
    assert_eq!(bar(&foo), Some(Value::Null));

    let second_instance = initialize(&foo);
    assert!(!same(&first_instance, &second_instance));
    assert!(same(&second_instance, &initialize(&second_instance)));
}

#[rstest]
#[case::native_lazy_service_doctrine_bridge_container(native_lazy_service::container)]
fn testResetServiceWithNativeLazyObjects(
    #[case] class: fn(
        Arc<symfony_dependency_injection::ClassRegistry>,
    ) -> symfony_dependency_injection::Result<Arc<Container>>,
) {
    let container = class(registry()).unwrap();

    let registry = test_registry(&container);

    let foo = get(&container, "foo");
    assert_eq!(object(&foo).class(), DUMMY_MANAGER);

    set_bar(&foo, 123);
    assert!(isset_bar(&foo));

    reset_manager(&registry);

    assert!(same(&foo, &get(&container, "foo")));
    assert_eq!(object(&foo).class(), DUMMY_MANAGER);
    assert!(!isset_bar(&foo));
}

/// When performing an entity manager lazy service reset, the reset
/// operations may reuse the container to create a "fresh" service: when
/// doing so, it can happen that the "fresh" service is itself a proxy.
///
/// Because of that, the proxy will be populated with a wrapped value that
/// is itself a proxy: repeating the reset operation keeps increasing this
/// nesting until the application eventually runs into stack overflow or
/// memory overflow operations, which can happen for long-running
/// processes that rely on services that are reset very often.
#[test]
fn testResetServiceWillNotNestFurtherLazyServicesWithinEachOther() {
    let container = lazy_service::container(registry()).unwrap();

    let registry = test_registry(&container);

    let service = get(&container, "foo");

    assert!(object(&service).instance_of(OBJECT_MANAGER));
    assert!(is_lazy_object(&service));
    assert!(is_uninitialized_lazy_object(&service));

    initialize(&service);

    assert!(container.initialized("foo"));
    assert!(!is_uninitialized_lazy_object(&service));

    reset_manager(&registry);
    initialize(&service);

    let wrapped_value = initialize(&service);
    assert!(object(&wrapped_value).instance_of(DUMMY_MANAGER));
    assert!(!is_lazy_object(&wrapped_value));
}
