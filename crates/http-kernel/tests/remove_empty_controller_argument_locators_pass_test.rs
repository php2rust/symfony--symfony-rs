//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\RemoveEmptyControllerArgumentLocatorsPassTest.php.
//! The fixture controllers are class metadata.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/RemoveEmptyControllerArgumentLocatorsPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_kernel::dependency_injection::{
    RegisterControllerArgumentLocatorsPass, RemoveEmptyControllerArgumentLocatorsPass,
};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ResolveInvalidReferencesPass};
use symfony_dependency_injection::{ContainerBuilder, Reference};

const NS: &str = "Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\";
const TEST_CASE: &str = "PHPUnit\\Framework\\TestCase";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

fn method(name: &str, parameters: Vec<ParameterMetadata>) -> MethodMetadata {
    MethodMetadata::public(name).with_parameters(parameters)
}

fn container() -> ContainerBuilder {
    let not_in_container = format!("?{}", c("ClassNotInContainer"));
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::class(TEST_CASE));
    registry.add_class(ClassMetadata::class(&c("ClassNotInContainer")));
    registry.add_class(
        ClassMetadata::class(&c("RemoveTestController1")).with_method(method(
            "fooAction",
            vec![
                ParameterMetadata::new("bar", Some("stdClass")),
                ParameterMetadata::new("baz", Some(&not_in_container)).with_default(Value::Null),
            ],
        )),
    );
    registry.add_class(
        ClassMetadata::class(&c("RemoveTestController2"))
            .with_method(method(
                "setTestCase",
                vec![ParameterMetadata::new("test", Some(TEST_CASE))],
            ))
            .with_method(method(
                "fooAction",
                vec![
                    ParameterMetadata::new("bar", Some(&not_in_container))
                        .with_default(Value::Null),
                ],
            )),
    );
    registry.add_class(
        ClassMetadata::class(&c("InvokableRegisterTestController")).with_method(method(
            "__invoke",
            vec![ParameterMetadata::new("bar", Some("stdClass"))],
        )),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register("argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()));
    container
}

fn id(value: &Value) -> String {
    Reference::from_value(value).unwrap().to_string()
}

fn controllers(container: &ContainerBuilder) -> PhpArray {
    let resolver = container
        .get_definition("argument_resolver.service")
        .unwrap();
    let locator = container
        .get_definition(&id(&resolver.argument(0).unwrap()))
        .unwrap();
    locator.argument(0).unwrap().as_array().unwrap().clone()
}

/// `$getLocator($controllers, $k)`.
fn get_locator(container: &ContainerBuilder, controllers: &PhpArray, k: &str) -> PhpArray {
    let closure =
        ServiceClosureArgument::from_value(controllers.get(&Key::from(k)).unwrap()).unwrap();
    let locator = container
        .get_definition(&id(closure.values().get(&Key::Int(0)).unwrap()))
        .unwrap();
    let factory = locator.factory();
    let first = factory
        .as_array()
        .unwrap()
        .get(&Key::Int(0))
        .unwrap()
        .clone();
    container
        .get_definition(&id(&first))
        .unwrap()
        .argument(0)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn keys(array: &PhpArray) -> Vec<String> {
    array
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}

#[test]
fn testProcess() {
    let mut container = container();

    container.register("stdClass", Some("stdClass")).unwrap();
    container.register(TEST_CASE, Some("stdClass")).unwrap();
    container
        .register("c1", Some(&c("RemoveTestController1")))
        .unwrap()
        .add_tag("controller.service_arguments", PhpArray::new());
    container
        .register("c2", Some(&c("RemoveTestController2")))
        .unwrap()
        .add_tag("controller.service_arguments", PhpArray::new())
        .add_method_call(
            "setTestCase",
            PhpArray::list([Value::from(Reference::new("c1"))]),
            false,
        )
        .unwrap();

    RegisterControllerArgumentLocatorsPass::new()
        .process(&mut container)
        .unwrap();

    let controllers = controllers(&container);

    assert_eq!(
        2,
        get_locator(&container, &controllers, "c1::fooAction").len()
    );
    assert_eq!(
        1,
        get_locator(&container, &controllers, "c2::setTestCase").len()
    );
    assert_eq!(
        1,
        get_locator(&container, &controllers, "c2::fooAction").len()
    );

    ResolveInvalidReferencesPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        1,
        get_locator(&container, &controllers, "c2::setTestCase").len()
    );
    assert!(get_locator(&container, &controllers, "c2::fooAction").is_empty());

    RemoveEmptyControllerArgumentLocatorsPass::new()
        .process(&mut container)
        .unwrap();

    let controllers = self::controllers(&container);

    assert_eq!(vec!["c1::fooAction", "c1:fooAction"], keys(&controllers));
    assert_eq!(
        vec!["bar"],
        keys(&get_locator(&container, &controllers, "c1::fooAction"))
    );

    let mut expected_log = vec![
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\RemoveEmptyControllerArgumentLocatorsPass: Removing service-argument resolver for controller \"c2::fooAction\": no corresponding services exist for the referenced types.".to_string(),
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\RemoveEmptyControllerArgumentLocatorsPass: Removing method \"setTestCase\" of service \"c2\" from controller candidates: the method is called at instantiation, thus cannot be an action.".to_string(),
    ];
    let mut log = container.get_compiler().get_log().to_vec();
    expected_log.sort();
    log.sort();
    assert_eq!(expected_log, log);
}

#[test]
fn testInvoke() {
    let mut container = container();

    container
        .register("invokable", Some(&c("InvokableRegisterTestController")))
        .unwrap()
        .add_tag("controller.service_arguments", PhpArray::new());

    RegisterControllerArgumentLocatorsPass::new()
        .process(&mut container)
        .unwrap();
    RemoveEmptyControllerArgumentLocatorsPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        vec!["invokable::__invoke", "invokable:__invoke", "invokable"],
        keys(&controllers(&container))
    );
}
