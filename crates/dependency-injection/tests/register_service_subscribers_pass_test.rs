//! Tests/Compiler/RegisterServiceSubscribersPassTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's. The fixture subscribers are class metadata whose
//! `getSubscribedServices()` gives its result.
//!
//! `assertEquals()` on the locator's factories is PHPUnit's array
//! comparison: the same keys, in any order, with equal values.
//! testExtraServiceSubscriber's `compile()` is `support::compile()`: the
//! error comes from this pass, before the pending autowire passes would
//! run on the subscriber.
//!
//! The trait tests that expect a `LogicException` call
//! `service_methods_subscriber::subscribed_services()`, the port of
//! `ServiceMethodsSubscriberTrait::getSubscribedServices()`. The fixtures
//! that use the trait in the other tests are metadata whose
//! `getSubscribedServices()` gives what the trait returns, except
//! `TestServiceSubscriberUnionWithTrait`, which the trait's port reads.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/RegisterServiceSubscribersPassTest.php
#![allow(
    non_snake_case,
    clippy::unwrap_used,
    clippy::too_many_lines,
    clippy::disallowed_names
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::InvalidBehavior::{Exception, Ignore};
use php2rs_rustfony_dependency_injection::argument::ServiceClosureArgument;
use php2rs_rustfony_dependency_injection::attribute::{
    AUTOWIRE, AUTOWIRE_DECORATED, TARGET, new_instance,
};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
    Visibility,
};
use php2rs_rustfony_dependency_injection::compiler::{
    AutowirePass, CompilerPassInterface, RegisterServiceSubscribersPass, ResolveBindingsPass,
    ResolveServiceSubscribersPass, SUBSCRIBED_SERVICE,
};
use php2rs_rustfony_dependency_injection::service_methods_subscriber::{
    SERVICE_METHODS_SUBSCRIBER_TRAIT, subscribed_services,
};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference, Result, ServiceObject,
};

use crate::support;

const FIXTURES: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";
const SUBSCRIBER: &str = "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";
const PSR_CONTAINER: &str = "Psr\\Container\\ContainerInterface";
const SERVICE_PROVIDER: &str = "Symfony\\Contracts\\Service\\ServiceProviderInterface";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

fn f(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

fn subscriber(class: &str, services: PhpArray) -> ClassMetadata {
    ClassMetadata::class(class)
        .with_interfaces(&[SUBSCRIBER])
        .with_method(
            MethodMetadata::public("getSubscribedServices")
                .with_static(true)
                .with_return_type("array")
                .with_returns(Value::Array(services)),
        )
}

fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(SUBSCRIBER));
    registry.add_class(ClassMetadata::class(&f("CustomDefinition")));
    registry.add_class(ClassMetadata::class("stdClass"));
    let custom = f("CustomDefinition");
    let mut services = PhpArray::list([
        Value::from(f("TestServiceSubscriber")),
        Value::from(format!("?{custom}")),
    ]);
    services.insert("bar", Value::from(custom.as_str()));
    services.insert("baz", Value::from(format!("?{custom}")));
    services.insert("late_alias", Value::from(f("TestDefinition1")));
    registry.add_class(
        subscriber(&f("TestServiceSubscriber"), services).with_method(
            MethodMetadata::public("setServiceProvider").with_parameters(vec![
                ParameterMetadata::new("container", Some(SERVICE_PROVIDER)),
            ]),
        ),
    );
    let (def1, def2, def3) = (
        f("TestDefinition1"),
        f("TestDefinition2"),
        f("TestDefinition3"),
    );
    let mut services = PhpArray::list([Value::from(format!("string|{def2}|{def1}"))]);
    services.insert("bar", Value::from(format!("{def1}|{def2}")));
    services.insert("baz", Value::from(format!("?{def1}|{def2}")));
    registry.add_class(subscriber(&f("TestServiceSubscriberUnion"), services));
    let mut services = PhpArray::list([Value::from(format!("{def1}&{def2}"))]);
    services.insert("bar", Value::from(format!("{def1}&{def2}")));
    services.insert("baz", Value::from(format!("?{def1}&{def2}")));
    registry.add_class(subscriber(
        &f("TestServiceSubscriberIntersection"),
        services,
    ));
    // ServiceMethodsSubscriberTrait::getSubscribedServices() of the fixtures.
    let (parent, child) = (
        f("TestServiceSubscriberParent"),
        f("TestServiceSubscriberChild"),
    );
    let mut parent_services = PhpArray::new();
    parent_services.insert(
        format!("{parent}::testDefinition1").as_str(),
        Value::from(def1.as_str()),
    );
    registry.add_class(subscriber(&parent, parent_services.clone()));
    let mut services = parent_services;
    services.insert(
        format!("{child}::testDefinition2").as_str(),
        Value::from(format!("?{def2}")),
    );
    services.insert("custom_name", Value::from(def3.as_str()));
    services.insert(
        format!("{child}::invalidDefinition").as_str(),
        Value::from(f("InvalidDefinition")),
    );
    services.insert(
        format!("{child}::testDefinition4").as_str(),
        Value::from(def3.as_str()),
    );
    registry.add_class(
        ClassMetadata::class(&child)
            .with_parent(&parent)
            .with_method(
                MethodMetadata::public("getSubscribedServices")
                    .with_static(true)
                    .with_return_type("array")
                    .with_returns(Value::Array(services)),
            ),
    );
    // This one is the trait's port, from the methods' metadata.
    let mut union_trait = ClassMetadata::class(&f("TestServiceSubscriberUnionWithTrait"))
        .with_interfaces(&[SUBSCRIBER]);
    union_trait
        .traits
        .push(SERVICE_METHODS_SUBSCRIBER_TRAIT.to_owned());
    for (name, type_) in [
        ("method1", format!("{def1}|{def2}|null")),
        ("method2", format!("{def1}|{def2}")),
    ] {
        let mut method = MethodMetadata::public(name)
            .with_visibility(Visibility::Private)
            .with_return_type(&type_);
        method.attributes.push(AttributeMetadata {
            class: SUBSCRIBED_SERVICE.to_owned(),
            arguments: PhpArray::new(),
        });
        union_trait = union_trait.with_method(method);
    }
    registry.add_class(union_trait);
    registry.add_class(ClassMetadata {
        kind: ClassKind::Trait,
        ..ClassMetadata::class(SERVICE_METHODS_SUBSCRIBER_TRAIT)
    });
    let intersection_trait = f("TestServiceSubscriberIntersectionWithTrait");
    let mut services = PhpArray::new();
    services.insert(
        format!("{intersection_trait}::method1").as_str(),
        Value::from(format!("{def1}&{def2}")),
    );
    registry.add_class(subscriber(&intersection_trait, services));
    registry.add_class(subscriber(
        "SemanticIdSubscriber",
        php_array![
            "some.service" => "stdClass",
            "some_service" => "stdClass",
            "another_service" => "stdClass",
        ],
    ));
    registry.add_class(ClassMetadata::class(SUBSCRIBED_SERVICE));
    registry.add_class(subscriber(
        "AttributesSubscriber",
        PhpArray::list([
            subscribed_service(
                "autowired",
                "stdClass",
                false,
                attribute(AUTOWIRE, php_array!["service" => "service.id"]),
            ),
            subscribed_service(
                "autowired.nullable",
                "stdClass",
                true,
                attribute(AUTOWIRE, php_array!["service" => "service.id"]),
            ),
            subscribed_service(
                "autowired.parameter",
                "string",
                false,
                attribute(AUTOWIRE, php_array![0 => "%parameter.1%"]),
            ),
            subscribed_service(
                "autowire.decorated",
                "stdClass",
                false,
                attribute(AUTOWIRE_DECORATED, PhpArray::new()),
            ),
            subscribed_service(
                "target",
                "stdClass",
                false,
                attribute(TARGET, php_array![0 => "someTarget"]),
            ),
        ]),
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// `new $class(...$arguments)` of an attribute class.
fn attribute(class: &str, arguments: PhpArray) -> Value {
    new_instance(&AttributeMetadata {
        class: class.to_owned(),
        arguments,
    })
    .unwrap()
}

/// `new SubscribedService($key, $type, $nullable, attributes: $attribute)`:
/// the constructor puts one attribute in a list.
fn subscribed_service(key: &str, type_: &str, nullable: bool, attribute: Value) -> Value {
    ServiceObject::new(SUBSCRIBED_SERVICE)
        .with_property("key", Value::from(key))
        .with_property("type", Value::from(type_))
        .with_property("nullable", Value::Bool(nullable))
        .with_property("attributes", Value::Array(PhpArray::list([attribute])))
        .into_value()
}

/// PHPUnit's `assertEquals()`: `SebastianBergmann`'s `ScalarComparator` also
/// compares a string with an object that has `__toString()`, by its string
/// value.
fn equals(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len()
                && e.iter()
                    .all(|(k, v)| a.get(k).is_some_and(|w| equals(v, w)))
        }
        (Value::Object(e), Value::Object(a)) => {
            e.class() == a.class()
                && equals(&Value::Array(e.properties()), &Value::Array(a.properties()))
        }
        (Value::Object(_), Value::String(_)) | (Value::String(_), Value::Object(_)) => {
            match (
                expected.to_php_string_or_stringable(),
                actual.to_php_string_or_stringable(),
            ) {
                (Some(e), Some(a)) => e == a,
                _ => false,
            }
        }
        _ => phpunit_equals(expected, actual),
    }
}

/// `assertEquals()` of the locator's `ServiceClosureArgument`s.
#[track_caller]
fn assert_closures(expected: &[(&str, Value)], actual: &PhpArray) {
    assert_eq!(expected.len(), actual.len(), "{actual:?}");
    for (key, value) in expected {
        let closure = actual.get(&Key::from(*key)).unwrap();
        let closure = ServiceClosureArgument::from_value(closure).unwrap();
        let actual = closure.value();
        match (Reference::from_value(value), Reference::from_value(&actual)) {
            (Some(e), Some(a)) => {
                assert_eq!(
                    (e.id(), e.invalid_behavior(), e.type_(), e.name()),
                    (a.id(), a.invalid_behavior(), a.type_(), a.name()),
                    "{key}"
                );
                let empty = PhpArray::new();
                assert!(
                    equals(
                        &Value::Array(e.attributes().unwrap_or(&empty).clone()),
                        &Value::Array(a.attributes().unwrap_or(&empty).clone())
                    ),
                    "{key}: {:?} != {:?}",
                    e.attributes(),
                    a.attributes()
                );
            }
            _ => assert!(equals(value, &actual), "{key}: {value:?} != {actual:?}"),
        }
    }
}

/// Both passes, as most tests run them.
fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterServiceSubscribersPass::new().process(container)?;
    ResolveServiceSubscribersPass::new().process(container)
}

/// `$container->getDefinition((string) $value)`.
fn definition_of(container: &ContainerBuilder, value: &Value) -> Definition {
    let id = value.to_php_string_or_stringable().unwrap();
    container.get_definition(&id.to_string_lossy()).unwrap()
}

/// `$foo->getMethodCalls()[0][1][0]`.
fn first_call_argument(foo: &Definition) -> Value {
    let calls = foo.method_calls();
    let Some(Value::Array(call)) = calls.get(&Key::Int(0)) else {
        panic!("no method call");
    };
    let Some(Value::Array(arguments)) = call.get(&Key::Int(1)) else {
        panic!("no arguments");
    };
    arguments.get(&Key::Int(0)).unwrap().clone()
}

/// `$container->getDefinition((string) $locator->getFactory()[0])->getArgument(0)`.
fn factories(container: &ContainerBuilder, locator: &Definition) -> PhpArray {
    let Value::Array(factory) = locator.factory() else {
        panic!("no factory");
    };
    match definition_of(container, factory.get(&Key::Int(0)).unwrap())
        .argument(0)
        .unwrap()
    {
        Value::Array(a) => a,
        _ => panic!("not an array"),
    }
}

fn assert_locator(locator: &Definition) {
    assert!(!locator.is_public());
    assert_eq!(Some(SERVICE_LOCATOR.to_string()), locator.class());
}

/// `assertEquals()` of `ServiceClosureArgument`s of typed references.
#[track_caller]
fn assert_factories(expected: &[(&str, Reference)], actual: &PhpArray) {
    let mut keys: Vec<String> = actual
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect();
    keys.sort();
    let mut expected_keys: Vec<&str> = expected.iter().map(|(k, _)| *k).collect();
    expected_keys.sort_unstable();
    assert_eq!(expected_keys, keys);
    for (key, reference) in expected {
        let closure = actual.get(&Key::from(*key)).unwrap();
        let closure = ServiceClosureArgument::from_value(closure).unwrap();
        assert_eq!(
            Some(reference),
            Reference::from_value(&closure.value()),
            "{key}"
        );
    }
}

fn typed(id: &str, type_: &str, behavior: InvalidBehavior, name: Option<&str>) -> Reference {
    Reference::typed(id, type_, behavior, name.map(String::from), PhpArray::new())
}

#[test]
fn testInvalidClass() {
    let mut container = container();

    container
        .register("foo", Some(&f("CustomDefinition")))
        .unwrap()
        .add_tag("container.service_subscriber", PhpArray::new());

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "Service \"foo\" must implement interface \"Symfony\\Contracts\\Service\\ServiceSubscriberInterface\".",
        e.message()
    );
}

#[test]
fn testInvalidAttributes() {
    let mut container = container();

    container
        .register("foo", Some(&f("TestServiceSubscriber")))
        .unwrap()
        .add_tag("container.service_subscriber", php_array!["bar" => "123"]);

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "The \"container.service_subscriber\" tag accepts only the \"key\" and \"id\" attributes, \"bar\" given for service \"foo\".",
        e.message()
    );
}

/// The factories of testNoAttributes and testBinding.
fn test_service_subscriber_factories(bar: &str) -> Vec<(String, Reference)> {
    let (subscriber, custom, def1) = (
        f("TestServiceSubscriber"),
        f("CustomDefinition"),
        f("TestDefinition1"),
    );
    vec![
        (
            subscriber.clone(),
            typed(&subscriber, &subscriber, Exception, None),
        ),
        (custom.clone(), typed(&custom, &custom, Ignore, None)),
        ("bar".into(), typed(bar, &custom, Exception, Some("bar"))),
        ("baz".into(), typed(&custom, &custom, Ignore, Some("baz"))),
        (
            "late_alias".into(),
            typed(&def1, &def1, Exception, Some("late_alias")),
        ),
    ]
}

fn borrowed(expected: &[(String, Reference)]) -> Vec<(&str, Reference)> {
    expected
        .iter()
        .map(|(k, r)| (k.as_str(), r.clone()))
        .collect()
}

#[test]
fn testNoAttributes() {
    let mut container = container();

    container
        .register("foo", Some(&f("TestServiceSubscriber")))
        .unwrap()
        .add_argument(Reference::new(PSR_CONTAINER))
        .add_tag("container.service_subscriber", PhpArray::new());

    process(&mut container).unwrap();

    let foo = container.get_definition("foo").unwrap();
    let locator = definition_of(&container, &foo.argument(0).unwrap());

    assert_locator(&locator);

    let expected = test_service_subscriber_factories(&f("CustomDefinition"));
    assert_factories(&borrowed(&expected), &factories(&container, &locator));
}

#[test]
fn testWithAttributes() {
    let mut container = container();

    container
        .register("foo", Some(&f("TestServiceSubscriber")))
        .unwrap()
        .set_autowired(true)
        .add_argument(Reference::new(PSR_CONTAINER))
        .add_tag(
            "container.service_subscriber",
            php_array!["key" => "bar", "id" => "bar"],
        )
        // should be ignored: the first wins
        .add_tag(
            "container.service_subscriber",
            php_array!["key" => "bar", "id" => "baz"],
        );

    process(&mut container).unwrap();

    let foo = container.get_definition("foo").unwrap();
    let locator = definition_of(&container, &foo.argument(0).unwrap());

    assert_locator(&locator);

    let expected = test_service_subscriber_factories("bar");
    assert_factories(&borrowed(&expected), &factories(&container, &locator));
}

#[test]
fn testUnionServices() {
    let mut container = container();

    container.register("bar", Some("stdClass")).unwrap();
    container.set_alias(&f("TestDefinition1"), "bar").unwrap();
    container.set_alias(&f("TestDefinition2"), "bar").unwrap();
    container
        .register("foo", Some(&f("TestServiceSubscriberUnion")))
        .unwrap()
        .add_argument(Reference::new(PSR_CONTAINER))
        .add_tag("container.service_subscriber", PhpArray::new());

    process(&mut container).unwrap();

    let foo = container.get_definition("foo").unwrap();
    let locator = definition_of(&container, &foo.argument(0).unwrap());

    assert_locator(&locator);

    let (def1, def2) = (f("TestDefinition1"), f("TestDefinition2"));
    let first = format!("string|{def2}|{def1}");
    let union = format!("{def1}|{def2}");
    assert_factories(
        &[
            (&first, typed(&first, &first, Exception, None)),
            ("bar", typed(&union, &union, Exception, Some("bar"))),
            ("baz", typed(&union, &union, Ignore, Some("baz"))),
        ],
        &factories(&container, &locator),
    );

    AutowirePass::default().process(&mut container).unwrap();

    assert_factories(
        &[
            (&first, typed("bar", &union, Exception, None)),
            ("bar", typed("bar", &union, Exception, Some("bar"))),
            ("baz", typed("bar", &union, Ignore, Some("baz"))),
        ],
        &factories(&container, &locator),
    );
}

#[test]
fn testIntersectionServices() {
    let mut container = container();

    container
        .register("foo", Some(&f("TestServiceSubscriberIntersection")))
        .unwrap()
        .add_argument(Reference::new(PSR_CONTAINER))
        .add_tag("container.service_subscriber", PhpArray::new());

    process(&mut container).unwrap();

    let foo = container.get_definition("foo").unwrap();
    let locator = definition_of(&container, &foo.argument(0).unwrap());

    assert_locator(&locator);

    let intersection = format!("{}&{}", f("TestDefinition1"), f("TestDefinition2"));
    assert_factories(
        &[
            (
                &intersection,
                typed(&intersection, &intersection, Exception, None),
            ),
            (
                "bar",
                typed(&intersection, &intersection, Exception, Some("bar")),
            ),
            (
                "baz",
                typed(&intersection, &intersection, Ignore, Some("baz")),
            ),
        ],
        &factories(&container, &locator),
    );
}

#[test]
fn testExtraServiceSubscriber() {
    let mut container = container();
    container
        .register("foo_service", Some(&f("TestServiceSubscriber")))
        .unwrap()
        .set_autowired(true)
        .add_argument(Reference::new(PSR_CONTAINER))
        .add_tag(
            "container.service_subscriber",
            php_array!["key" => "test", "id" => f("TestServiceSubscriber")],
        );
    container
        .register(
            &f("TestServiceSubscriber"),
            Some(&f("TestServiceSubscriber")),
        )
        .unwrap();

    let e = support::compile(&mut container, false).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert!(
        e.message().contains("Service key \"test\" does not exist in the map returned by \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\TestServiceSubscriber::getSubscribedServices()\" for service \"foo_service\"."),
        "{}",
        e.message()
    );
}

/// A subscriber whose `setContainer()` gets the container.
fn method_subscriber(container: &mut ContainerBuilder, class: &str) -> Definition {
    container
        .register("foo", Some(class))
        .unwrap()
        .add_method_call(
            "setContainer",
            PhpArray::list([Reference::new(PSR_CONTAINER).into()]),
            false,
        )
        .unwrap()
        .add_tag("container.service_subscriber", PhpArray::new());

    process(container).unwrap();

    let foo = container.get_definition("foo").unwrap();
    definition_of(container, &first_call_argument(&foo))
}

#[test]
fn testServiceMethodsSubscriberTraitWithSubscribedServiceAttribute() {
    let mut container = container();
    let (child, parent) = (
        f("TestServiceSubscriberChild"),
        f("TestServiceSubscriberParent"),
    );
    let locator = method_subscriber(&mut container, &child);

    let (def1, def2, def3, invalid) = (
        f("TestDefinition1"),
        f("TestDefinition2"),
        f("TestDefinition3"),
        f("InvalidDefinition"),
    );
    assert_factories(
        &[
            (
                &format!("{child}::invalidDefinition"),
                typed(&invalid, &invalid, Exception, None),
            ),
            (
                &format!("{child}::testDefinition2"),
                typed(&def2, &def2, Ignore, None),
            ),
            (
                &format!("{child}::testDefinition4"),
                typed(&def3, &def3, Exception, None),
            ),
            (
                &format!("{parent}::testDefinition1"),
                typed(&def1, &def1, Exception, None),
            ),
            (
                "custom_name",
                typed(&def3, &def3, Exception, Some("custom_name")),
            ),
        ],
        &factories(&container, &locator),
    );
}

#[test]
fn testServiceMethodsSubscriberTraitWithUnionReturnType() {
    let mut container = container();
    let class = f("TestServiceSubscriberUnionWithTrait");
    let locator = method_subscriber(&mut container, &class);

    let (def1, def2) = (f("TestDefinition1"), f("TestDefinition2"));
    let nullable = format!("{def1}|{def2}|null");
    let union = format!("{def1}|{def2}");
    assert_factories(
        &[
            (
                &format!("{class}::method1"),
                typed(&nullable, &nullable, Ignore, None),
            ),
            (
                &format!("{class}::method2"),
                typed(&union, &union, Exception, None),
            ),
        ],
        &factories(&container, &locator),
    );
}

#[test]
fn testServiceMethodsSubscriberTraitWithIntersectionReturnType() {
    let mut container = container();
    let class = f("TestServiceSubscriberIntersectionWithTrait");
    let locator = method_subscriber(&mut container, &class);

    let intersection = format!("{}&{}", f("TestDefinition1"), f("TestDefinition2"));
    assert_factories(
        &[(
            &format!("{class}::method1"),
            typed(&intersection, &intersection, Exception, None),
        )],
        &factories(&container, &locator),
    );
}

#[test]
fn testServiceSubscriberWithSemanticId() {
    let mut container = container();

    container
        .register("some.service", Some("stdClass"))
        .unwrap();
    container
        .set_alias("stdClass $someService", "some.service")
        .unwrap();
    container
        .set_alias("stdClass $some_service", "some.service")
        .unwrap();
    container
        .set_alias("stdClass $anotherService", "some.service")
        .unwrap();
    let locator = method_subscriber(&mut container, "SemanticIdSubscriber");

    assert_factories(
        &[
            (
                "some.service",
                typed("stdClass", "stdClass", Exception, Some("some.service")),
            ),
            (
                "some_service",
                typed("stdClass", "stdClass", Exception, Some("some_service")),
            ),
            (
                "another_service",
                typed("stdClass", "stdClass", Exception, Some("anotherService")),
            ),
        ],
        &factories(&container, &locator),
    );

    AutowirePass::default().process(&mut container).unwrap();

    assert_factories(
        &[
            (
                "some.service",
                typed("stdClass $someService", "stdClass", Exception, None),
            ),
            (
                "some_service",
                typed("stdClass $some_service", "stdClass", Exception, None),
            ),
            (
                "another_service",
                typed("stdClass $anotherService", "stdClass", Exception, None),
            ),
        ],
        &factories(&container, &locator),
    );
}

/// An anonymous class that uses `ServiceMethodsSubscriberTrait`, with
/// `#[SubscribedService]` on its one method.
fn trait_subscriber(method: MethodMetadata) -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    let mut class = ClassMetadata::class("class@anonymous").with_interfaces(&[SUBSCRIBER]);
    class
        .traits
        .push(SERVICE_METHODS_SUBSCRIBER_TRAIT.to_owned());
    registry.add_class(ClassMetadata {
        kind: ClassKind::Trait,
        ..ClassMetadata::class(SERVICE_METHODS_SUBSCRIBER_TRAIT)
    });
    let mut method = method;
    method.attributes.push(AttributeMetadata {
        class: SUBSCRIBED_SERVICE.to_owned(),
        arguments: PhpArray::new(),
    });
    registry.add_class(class.with_method(method));
    registry
}

/// `$this->expectException(\LogicException::class); $subscriber::getSubscribedServices();`
#[track_caller]
fn assert_logic_exception(registry: &ClassRegistry) {
    let e = subscribed_services(registry, "class@anonymous")
        .unwrap()
        .unwrap_err();
    assert!(e.is(&ErrorKind::Logic), "{e}");
}

#[test]
fn testServiceMethodsSubscriberTraitWithSubscribedServiceAttributeOnStaticMethod() {
    assert_logic_exception(&trait_subscriber(
        MethodMetadata::public("method")
            .with_static(true)
            .with_return_type(&f("TestDefinition1")),
    ));
}

#[test]
fn testServiceMethodsSubscriberTraitWithSubscribedServiceAttributeOnMethodWithRequiredParameters() {
    let param2 = ParameterMetadata::new("param2", None).with_default(Value::Null);
    assert_logic_exception(&trait_subscriber(
        MethodMetadata::public("method")
            .with_parameters(vec![ParameterMetadata::new("param1", None), param2])
            .with_return_type(&f("TestDefinition1")),
    ));
}

#[test]
fn testServiceMethodsSubscriberTraitWithSubscribedServiceAttributeOnMethodMissingReturnType() {
    assert_logic_exception(&trait_subscriber(MethodMetadata::public("method")));
}

#[test]
fn testSubscribedServiceWithAttributes() {
    let mut container = container();

    container.set_parameter("parameter.1", "foobar").unwrap();
    let locator = method_subscriber(&mut container, "AttributesSubscriber");

    let with = |id: &str, type_: &str, behavior, name: &str, attribute: Value| {
        Value::from(Reference::typed(
            id,
            type_,
            behavior,
            Some(name.to_owned()),
            PhpArray::list([attribute]),
        ))
    };
    let service = || attribute(AUTOWIRE, php_array!["service" => "service.id"]);
    assert_closures(
        &[
            (
                "autowired",
                with("stdClass", "stdClass", Exception, "autowired", service()),
            ),
            (
                "autowired.nullable",
                with(
                    "stdClass",
                    "stdClass",
                    Ignore,
                    "autowired.nullable",
                    service(),
                ),
            ),
            (
                "autowired.parameter",
                with(
                    "string",
                    "string",
                    Exception,
                    "autowired.parameter",
                    attribute(AUTOWIRE, php_array!["service" => "%parameter.1%"]),
                ),
            ),
            (
                "autowire.decorated",
                with(
                    "stdClass",
                    "stdClass",
                    Exception,
                    "autowire.decorated",
                    attribute(AUTOWIRE_DECORATED, PhpArray::new()),
                ),
            ),
            (
                "target",
                with(
                    "stdClass",
                    "stdClass",
                    Exception,
                    "target",
                    attribute(TARGET, php_array![0 => "someTarget"]),
                ),
            ),
        ],
        &factories(&container, &locator),
    );

    AutowirePass::default().process(&mut container).unwrap();

    assert_closures(
        &[
            (
                "autowired",
                with("service.id", "stdClass", Exception, "autowired", service()),
            ),
            (
                "autowired.nullable",
                with(
                    "service.id",
                    "stdClass",
                    Ignore,
                    "autowired.nullable",
                    service(),
                ),
            ),
            ("autowired.parameter", Value::from("foobar")),
            (
                "autowire.decorated",
                Value::from(Reference::with_behavior(
                    ".service_locator.Di.wrC8.inner",
                    InvalidBehavior::Null,
                )),
            ),
            (
                "target",
                with(
                    "stdClass",
                    "stdClass",
                    Exception,
                    "target",
                    attribute(TARGET, php_array![0 => "someTarget"]),
                ),
            ),
        ],
        &factories(&container, &locator),
    );
}

#[test]
fn testBinding() {
    let mut container = container();

    container
        .register("foo", Some(&f("TestServiceSubscriber")))
        .unwrap()
        .add_method_call("setServiceProvider", PhpArray::new(), false)
        .unwrap()
        .add_tag("container.service_subscriber", PhpArray::new());

    RegisterServiceSubscribersPass::new()
        .process(&mut container)
        .unwrap();
    ResolveBindingsPass::new().process(&mut container).unwrap();

    let foo = container.get_definition("foo").unwrap();
    let locator = definition_of(&container, &first_call_argument(&foo));

    assert_locator(&locator);

    let expected = test_service_subscriber_factories(&f("CustomDefinition"));
    assert_factories(&borrowed(&expected), &factories(&container, &locator));
}
