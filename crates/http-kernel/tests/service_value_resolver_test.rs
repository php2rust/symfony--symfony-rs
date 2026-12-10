//! ServiceValueResolverTest.php at symfony/http-kernel v8.1.11.
//! `DummyService` is a generic object of that class.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/ServiceValueResolverTest.php

use std::sync::Arc;

use php_value::object::GenericObject;
use php_value::{Handle, PhpArray, Value};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::service_value_resolver::ServiceValueResolver;

const DUMMY_SERVICE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\DummyService";

/// `new DummyService()`.
fn dummy_service() -> Value {
    Value::new_object(GenericObject::new(DUMMY_SERVICE, PhpArray::new()))
}

/// `new ServiceLocator(['App\Controller\Mine::method' => fn () => new
/// ServiceLocator(['dummy' => fn () => new DummyService()])])`.
fn mine_locator() -> ServiceLocator {
    ServiceLocator::new(vec![(
        "App\\Controller\\Mine::method".to_owned(),
        LocatorEntry::new(|_| {
            Ok(ServiceLocator::new(vec![(
                "dummy".to_owned(),
                LocatorEntry::new(|_| Ok(dummy_service())),
            )])
            .into_value())
        }),
    )])
}

fn request_with_attributes(attributes: Vec<(&str, Value)>) -> RequestHandle {
    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|r| {
        for (name, value) in attributes {
            r.attributes_mut().set(name, value);
        }
    });
    request
}

fn argument() -> ArgumentMetadata {
    ArgumentMetadata::simple("dummy", Some(DUMMY_SERVICE), false, false, Value::Null)
}

/// `assertEquals([new DummyService()], $resolved)`.
fn assert_dummy(resolved: &[Value]) {
    assert_eq!(1, resolved.len());
    let Value::Object(object) = &resolved[0] else {
        panic!("an object");
    };
    assert_eq!(DUMMY_SERVICE, object.class());
    assert!(object.properties().is_empty());
}

#[test]
fn testDoNotSupportWhenControllerDoNotExists() {
    let resolver = ServiceValueResolver::new(Arc::new(ServiceLocator::new(Vec::new())));
    let request = request_with_attributes(vec![("_controller", Value::string("my_controller"))]);

    assert_eq!(0, resolver.resolve(&request, &argument()).unwrap().len());
}

#[test]
fn testExistingController() {
    let resolver = ServiceValueResolver::new(Arc::new(mine_locator()));

    let request = request_with_attributes(vec![(
        "_controller",
        Value::string("App\\Controller\\Mine::method"),
    )]);

    assert_dummy(&resolver.resolve(&request, &argument()).unwrap());
}

#[test]
fn testExistingControllerWithATrailingBackSlash() {
    let resolver = ServiceValueResolver::new(Arc::new(mine_locator()));

    let request = request_with_attributes(vec![(
        "_controller",
        Value::string("\\App\\Controller\\Mine::method"),
    )]);

    assert_dummy(&resolver.resolve(&request, &argument()).unwrap());
}

#[test]
fn testExistingControllerWithMethodNameStartUppercase() {
    let resolver = ServiceValueResolver::new(Arc::new(mine_locator()));
    let request = request_with_attributes(vec![(
        "_controller",
        Value::string("App\\Controller\\Mine::Method"),
    )]);

    assert_dummy(&resolver.resolve(&request, &argument()).unwrap());
}

#[test]
fn testControllerNameIsAnArray() {
    let resolver = ServiceValueResolver::new(Arc::new(mine_locator()));

    let mut controller = PhpArray::new();
    controller
        .push(Value::string("App\\Controller\\Mine"))
        .unwrap();
    controller.push(Value::string("method")).unwrap();
    let request = request_with_attributes(vec![("_controller", Value::Array(controller))]);

    assert_dummy(&resolver.resolve(&request, &argument()).unwrap());
}
