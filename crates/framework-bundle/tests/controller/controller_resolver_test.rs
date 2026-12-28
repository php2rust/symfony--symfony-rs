//! Port of Symfony\Bundle\FrameworkBundle\Tests\Controller\ControllerResolverTest.php.
//! `TestAbstractController` and `DummyController` are objects of classes
//! that extend `AbstractController`: their `setContainer()` keeps the
//! container and returns the previous one, as `AbstractController`'s
//! does (`DummyController::getContainer()` returns it). Their classes
//! are declared in the thread's program with `fooAction()`.
//!
//! Upstream: symfony/framework-bundle Tests/Controller/ControllerResolverTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_framework_bundle::controller::controller_resolver;
use symfony_dependency_injection::container::Container;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::{Controller, ControllerResolverInterface, ControllerResult};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::services::{ControllerResolverObject, arc_of};

const ABSTRACT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController";
const TEST_ABSTRACT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Controller\\TestAbstractController";
const DUMMY_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Controller\\DummyController";

/// An object of a class that extends `AbstractController`, with its
/// `$container`.
#[derive(Debug)]
struct ControllerObject {
    class: &'static str,
    container: Mutex<Value>,
}

impl ControllerObject {
    fn value(class: &'static str) -> Value {
        Value::new_object(Self {
            class,
            container: Mutex::new(Value::Null),
        })
    }
}

impl PhpObject for ControllerObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.class, ABSTRACT_CONTROLLER]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut container = self.container.lock().unwrap();
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            // `$previous = $this->container ?? null; $this->container =
            // $container; return $previous;`
            "setcontainer" => std::mem::replace(
                &mut *container,
                arguments.first().cloned().unwrap_or_default(),
            ),
            "getcontainer" => container.clone(),
            "fooaction" => Value::Null,
            _ => return None,
        }))
    }
}

/// `$controller->setContainer($container)`.
fn set_container(controller: &Value, container: &Value) -> Value {
    controller
        .as_object()
        .unwrap()
        .call_method("setContainer", std::slice::from_ref(container))
        .unwrap()
        .unwrap()
}

/// `DummyController::getContainer()`.
fn get_container(controller: &Value) -> Value {
    controller
        .as_object()
        .unwrap()
        .call_method("getContainer", &[])
        .unwrap()
        .unwrap()
}

/// The classes of the test, declared in the thread's program.
fn declare_program() {
    let mut classes = ClassRegistry::new();
    for class in [TEST_ABSTRACT_CONTROLLER, DUMMY_CONTROLLER] {
        let body = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
            .with_name(format!("{class}::fooAction"));
        classes
            .declare_class(
                Class::new(class).with_method(
                    Method::new("fooAction", body)
                        .with_this(|_, _| Ok(ControllerResult::Value(Value::Null))),
                ),
            )
            .unwrap();
    }
    program::declare(Program::new(classes, Registry::default()));
}

/// `new Container()` as a value, and the container.
fn new_container() -> (Arc<Container>, Value) {
    let container = Container::new(None);
    let value = Value::Object(Arc::clone(&container) as php2rs_compatibility_tools::value::Object);
    (container, value)
}

/// `createControllerResolver(null, $container)`.
fn create_controller_resolver(container: &Value) -> Arc<ControllerResolverObject> {
    declare_program();
    let resolver = controller_resolver::constructor(&php_array![container.clone()]).unwrap();
    arc_of::<ControllerResolverObject>(&resolver).unwrap()
}

/// `Request::create('/')` with `_controller` set to `$class::fooAction`.
fn request(class: &str) -> RequestHandle {
    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_controller", Value::string(format!("{class}::fooAction")));
    });
    request
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// `assertSame([$controller, 'fooAction'], $resolver->getController($request))`.
fn assert_controller(
    resolver: &ControllerResolverObject,
    request: &RequestHandle,
    controller: &Value,
) {
    let found = resolver.get_controller(request).unwrap().unwrap();
    let Some(Value::Array(callable)) = found.callable() else {
        panic!("an array callable");
    };
    let values: Vec<&Value> = callable.values().collect();
    assert!(same(controller, values[0]));
    assert_eq!(&Value::string("fooAction"), values[1]);
}

/// The `LogicException` of a controller without a container.
fn assert_no_container_set(
    resolver: &ControllerResolverObject,
    request: &RequestHandle,
    class: &str,
) {
    let error = resolver.get_controller(request).expect_err("an exception");
    let message = error.to_string();
    assert!(
        symfony_http_kernel::exception::instance_of(error.as_ref(), "LogicException"),
        "{message}"
    );
    assert_eq!(
        format!(
            "\"{class}\" has no container set, did you forget to define it as a service subscriber?"
        ),
        message
    );
}

#[test]
fn testAbstractControllerGetsContainerWhenNotSet() {
    // new TestAbstractController(false)
    let controller = ControllerObject::value(TEST_ABSTRACT_CONTROLLER);

    let (container, container_value) = new_container();
    container
        .set(TEST_ABSTRACT_CONTROLLER, Some(controller))
        .unwrap();

    let resolver = create_controller_resolver(&container_value);

    let request = request(TEST_ABSTRACT_CONTROLLER);

    assert_no_container_set(&resolver, &request, TEST_ABSTRACT_CONTROLLER);
}

#[test]
fn testAbstractControllerServiceWithFqcnIdGetsContainerWhenNotSet() {
    let controller = ControllerObject::value(DUMMY_CONTROLLER);

    let (container, container_value) = new_container();
    container.set(DUMMY_CONTROLLER, Some(controller)).unwrap();

    let resolver = create_controller_resolver(&container_value);

    let request = request(DUMMY_CONTROLLER);

    assert_no_container_set(&resolver, &request, DUMMY_CONTROLLER);
}

#[test]
fn testAbstractControllerGetsNoContainerWhenSet() {
    let controller = ControllerObject::value(TEST_ABSTRACT_CONTROLLER);
    let (_, controller_container) = new_container();
    set_container(&controller, &controller_container);

    let (container, container_value) = new_container();
    container
        .set(TEST_ABSTRACT_CONTROLLER, Some(controller.clone()))
        .unwrap();

    let resolver = create_controller_resolver(&container_value);

    let request = request(TEST_ABSTRACT_CONTROLLER);

    assert_controller(&resolver, &request, &controller);
    assert!(same(
        &controller_container,
        &set_container(&controller, &container_value)
    ));
}

#[test]
fn testAbstractControllerServiceWithFcqnIdGetsNoContainerWhenSet() {
    let controller = ControllerObject::value(DUMMY_CONTROLLER);
    let (_, controller_container) = new_container();
    set_container(&controller, &controller_container);

    let (container, container_value) = new_container();
    container
        .set(DUMMY_CONTROLLER, Some(controller.clone()))
        .unwrap();

    let resolver = create_controller_resolver(&container_value);

    let request = request(DUMMY_CONTROLLER);

    assert_controller(&resolver, &request, &controller);
    assert!(same(&controller_container, &get_container(&controller)));
}
