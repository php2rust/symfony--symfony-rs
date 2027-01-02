//! NotTaggedControllerValueResolverTest.php at symfony/http-kernel
//! v8.2.3, on `NotTaggedControllerValueResolver`. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/NotTaggedControllerValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::not_tagged_controller_value_resolver::NotTaggedControllerValueResolver;
use symfony_dependency_injection::exception::Error as DiError;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

const RUNTIME_EXCEPTION: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException";

/// `new ArgumentMetadata('dummy', \stdClass::class, false, false, null)`.
fn argument() -> ArgumentMetadata {
    ArgumentMetadata::simple("dummy", Some("stdClass"), false, false, Value::Null)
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

/// `new NotTaggedControllerValueResolver(new ServiceLocator([]))`.
fn empty_resolver() -> NotTaggedControllerValueResolver {
    NotTaggedControllerValueResolver::new(Arc::new(ServiceLocator::new(Vec::new())))
}

#[test]
fn testDoNotSupportWhenControllerExists() {
    let resolver = NotTaggedControllerValueResolver::new(Arc::new(ServiceLocator::new(vec![(
        "App\\Controller\\Mine::method".to_owned(),
        LocatorEntry::new(|_| {
            Ok(ServiceLocator::new(vec![(
                "dummy".to_owned(),
                LocatorEntry::new(|_| {
                    Ok(Value::new_object(GenericObject::new(
                        "stdClass",
                        PhpArray::new(),
                    )))
                }),
            )])
            .into_value())
        }),
    )])));
    let request = request_with_attributes(vec![(
        "_controller",
        Value::string("App\\Controller\\Mine::method"),
    )]);
    assert_eq!(
        Vec::<Value>::new(),
        resolver.resolve(&request, &argument()).unwrap()
    );
}

#[test]
fn testDoNotSupportEmptyController() {
    let request = request_with_attributes(vec![("_controller", Value::string(""))]);
    assert_eq!(
        Vec::<Value>::new(),
        empty_resolver().resolve(&request, &argument()).unwrap()
    );
}

/// The `RuntimeException` and its message.
fn runtime_exception(controller: Value) -> (bool, String) {
    let request = request_with_attributes(vec![("_controller", controller)]);
    let e = empty_resolver().resolve(&request, &argument()).unwrap_err();
    let e = e.downcast_ref::<DiError>().unwrap();
    (e.instance_of(RUNTIME_EXCEPTION), e.message())
}

/// The `RuntimeException` the tests expect, for the controller's method.
fn expected(method: &str) -> (bool, String) {
    (
        true,
        format!(
            "Could not resolve argument $dummy of \"App\\Controller\\Mine::{method}()\", maybe you forgot to register the controller as a service or missed tagging it with the \"controller.service_arguments\"?"
        ),
    )
}

#[test]
fn testController() {
    assert_eq!(
        runtime_exception(Value::string("App\\Controller\\Mine::method")),
        expected("method")
    );
}

#[test]
fn testControllerWithATrailingBackSlash() {
    assert_eq!(
        runtime_exception(Value::string("\\App\\Controller\\Mine::method")),
        expected("method")
    );
}

#[test]
fn testControllerWithMethodNameStartUppercase() {
    assert_eq!(
        runtime_exception(Value::string("App\\Controller\\Mine::Method")),
        expected("method")
    );
}

#[test]
fn testControllerNameIsAnArray() {
    assert_eq!(
        runtime_exception(Value::Array(PhpArray::list([
            Value::string("App\\Controller\\Mine"),
            Value::string("method"),
        ]))),
        expected("method")
    );
}

#[test]
fn testInvokableController() {
    assert_eq!(
        runtime_exception(Value::string("App\\Controller\\Mine")),
        expected("__invoke")
    );
}
