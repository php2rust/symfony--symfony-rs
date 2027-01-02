//! ServiceValueResolverTest.php at symfony/http-kernel v8.2.3.
//! `DummyService` is a generic object of that class.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/ServiceValueResolverTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::dependency_injection::RegisterControllerArgumentLocatorsPass;
use php2rs_rustfony_http_kernel::service_value_resolver::ServiceValueResolver;
use php2rs_rustfony_http_kernel::services::ValueResolverObject;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

const DUMMY_SERVICE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\DummyService";
const DUMMY_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\DummyController";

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

/// `DummyController`, with `index(DummyService $dummy)`, and
/// `DummyService`; the class registry has the http-kernel constructors
/// (`ServiceValueResolver`, `ServiceLocator`).
fn error_registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_http_kernel::services::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    registry.add_class(ClassMetadata::class(DUMMY_SERVICE));
    registry.add_class(
        ClassMetadata::class(DUMMY_CONTROLLER).with_method(
            MethodMetadata::public("index")
                .with_parameters(vec![ParameterMetadata::new("dummy", Some(DUMMY_SERVICE))]),
        ),
    );
    Arc::new(registry)
}

#[test]
fn testErrorIsTruncated() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(error_registry());
    container
        .add_compiler_pass(
            Pass::new(RegisterControllerArgumentLocatorsPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .register(
            "argument_resolver.service",
            Some(ServiceValueResolver::CLASS),
        )
        .unwrap()
        .add_argument(Value::Null)
        .set_public(true);
    container
        .register(DUMMY_CONTROLLER, None)
        .unwrap()
        .add_tag("controller.service_arguments", PhpArray::new())
        .set_public(true);

    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let request = request_with_attributes(vec![(
        "_controller",
        Value::Array(PhpArray::list([
            Value::string(DUMMY_CONTROLLER),
            Value::string("index"),
        ])),
    )]);
    let argument =
        ArgumentMetadata::simple("dummy", Some(DUMMY_SERVICE), false, false, Value::Null);
    let resolver = container
        .get("argument_resolver.service", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let resolver = ValueResolverObject::of(&resolver).expect("a value resolver");
    let e = resolver.resolve(&request, &argument).unwrap_err();
    let thrown = php2rs_rustfony_http_kernel::exception::to_thrown(&*e);

    assert_eq!(
        (
            thrown.class.as_str(),
            thrown.message.to_string_lossy().into_owned()
        ),
        (
            "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException",
            format!(
                "Cannot autowire argument $dummy required by \"{DUMMY_CONTROLLER}::index()\": it references class \"{DUMMY_SERVICE}\" but no such service exists."
            )
        )
    );
}
