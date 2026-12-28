//! Tests/Compiler/AttributeAutoconfigurationPassTest.php at
//! symfony/dependency-injection v8.2.2. Names and assertions are
//! PHPUnit's.
//!
//! A configurator's third parameter, which upstream reflects, is given at
//! registration (`register_attribute_for_autoconfiguration_with_reflector`).
//! `TestServiceWithAttributes` and `stdClass` are given as class metadata.
//! The extras after the upstream tests check the method, property and
//! parameter dispatch, which upstream tests elsewhere.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/AttributeAutoconfigurationPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
    PropertyMetadata, Reflector,
};
use php2rs_rustfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface,
};
use php2rs_rustfony_dependency_injection::container_builder::{
    AttributeConfigurator, AttributeConfiguratorReflector,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind};

const AS_TAGGED_ITEM: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AsTaggedItem";
const TEST_SERVICE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\TestServiceWithAttributes";

fn test_class(short: &str) -> String {
    format!("Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\{short}")
}

fn as_tagged_item() -> AttributeMetadata {
    AttributeMetadata {
        class: AS_TAGGED_ITEM.to_string(),
        arguments: PhpArray::new(),
    }
}

fn fixtures() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    r.add_class(ClassMetadata::class("stdClass"));
    let mut service = ClassMetadata::class(TEST_SERVICE);
    service.attributes = vec![as_tagged_item()];
    r.add_class(service);
    r.add_class(ClassMetadata::class(AS_TAGGED_ITEM));
    r.add_class_alias(AS_TAGGED_ITEM, &test_class("AliasedAsTaggedItem"));
    r.add_class(ClassMetadata::class(&test_class("TestAttribute")));
    for (class, attribute) in [
        (
            "TestServiceWithAliasedAttribute",
            test_class("AliasedAsTaggedItem"),
        ),
        (
            "TestServiceWithLowercaseAttribute",
            test_class("testattribute"),
        ),
    ] {
        let mut service = ClassMetadata::class(&test_class(class));
        service.attributes = vec![AttributeMetadata {
            class: attribute,
            arguments: PhpArray::new(),
        }];
        r.add_class(service);
    }
    Arc::new(r)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(fixtures());
    container
}

fn typed(types: &[&str]) -> AttributeConfiguratorReflector {
    AttributeConfiguratorReflector::Typed(types.iter().map(|t| (*t).to_string()).collect())
}

#[test]
fn testProcessAddsNoEmptyInstanceofConditionals() {
    let mut container = container();
    container.register_attribute_for_autoconfiguration(
        AS_TAGGED_ITEM,
        Arc::new(|_: &Definition, _: &AttributeMetadata, _: &Reflector| Ok(())),
    );
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_autoconfigured(true);

    AttributeAutoconfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert!(
        container
            .get_definition("foo")
            .unwrap()
            .instanceof_conditionals()
            .is_empty()
    );
}

#[test]
fn testAttributeConfiguratorCallableMissingType() {
    let mut container = container();
    container.register_attribute_for_autoconfiguration_with_reflector(
        AS_TAGGED_ITEM,
        Arc::new(|_: &Definition, _: &AttributeMetadata, _: &Reflector| Ok(())),
        AttributeConfiguratorReflector::Untyped {
            name: "reflector".to_string(),
            file: "AttributeAutoconfigurationPassTest.php".to_string(),
            line: 41,
        },
    );
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_autoconfigured(true);

    let error = AttributeAutoconfigurationPass::new()
        .process(&mut container)
        .unwrap_err();
    assert_eq!(&ErrorKind::Logic, error.kind());
    assert!(error.message().contains("Argument \"$reflector\" of attribute autoconfigurator should have a type, use one or more of \"\\ReflectionClass|\\ReflectionMethod|\\ReflectionProperty|\\ReflectionParameter|\\Reflector\" in "));
}

#[test]
fn testProcessesAbstractServicesWithContainerExcludedTag() {
    let mut container = container();
    container.register_attribute_for_autoconfiguration_with_reflector(
        AS_TAGGED_ITEM,
        Arc::new(
            |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                definition.add_tag("processed.tag", PhpArray::new());
                Ok(())
            },
        ),
        typed(&["ReflectionClass"]),
    );

    // Create an abstract service with container.excluded tag and attributes
    let abstract_service = container
        .register("abstract_service", Some(TEST_SERVICE))
        .unwrap();
    let mut source = PhpArray::new();
    source.insert("source", Value::from("test"));
    abstract_service
        .set_autoconfigured(true)
        .set_abstract(true)
        .add_tag("container.excluded", source);

    AttributeAutoconfigurationPass::new()
        .process(&mut container)
        .unwrap();

    // Abstract service with container.excluded tag should be processed
    let expected_conditional = Definition::child("");
    expected_conditional.add_tag("processed.tag", PhpArray::new());
    let mut expected = PhpArray::new();
    expected.insert(TEST_SERVICE, expected_conditional.to_value());
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(abstract_service.instanceof_conditionals())
    ));
}

fn recording(calls: &Arc<Mutex<Vec<String>>>) -> AttributeConfigurator {
    let calls = Arc::clone(calls);
    Arc::new(
        move |_: &Definition, _: &AttributeMetadata, reflector: &Reflector| {
            let name = match reflector {
                Reflector::Class(class) => format!("class {}", class.name),
                Reflector::Method { method, .. } => format!("method {}", method.name),
                Reflector::Property { property, .. } => format!("property {}", property.name),
                Reflector::Parameter { parameter, .. } => format!("parameter ${}", parameter.name),
            };
            calls.lock().unwrap().push(name);
            Ok(())
        },
    )
}

#[test]
fn configurators_are_called_for_the_reflectors_their_type_names() {
    let mut registry = ClassRegistry::new();
    let mut class = ClassMetadata::class("Service");
    class.attributes = vec![as_tagged_item()];
    let mut parameter = ParameterMetadata::new("a", Some("int"));
    parameter.attributes = vec![as_tagged_item()];
    let mut method = MethodMetadata::public("run").with_parameters(vec![parameter.clone()]);
    method.attributes = vec![as_tagged_item()];
    let mut private = MethodMetadata::public("hidden")
        .with_visibility(php2rs_rustfony_dependency_injection::class_metadata::Visibility::Private);
    private.attributes = vec![as_tagged_item()];
    let constructor = MethodMetadata::public("__construct").with_parameters(vec![parameter]);
    class = class
        .with_method(constructor)
        .with_method(method)
        .with_method(private);
    class.properties.push(PropertyMetadata {
        name: "p".to_string(),
        attributes: vec![as_tagged_item()],
        ..PropertyMetadata::default()
    });
    registry.add_class(class);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    let calls = Arc::new(Mutex::new(Vec::new()));
    container.register_attribute_for_autoconfiguration_with_reflector(
        AS_TAGGED_ITEM,
        recording(&calls),
        typed(&["ReflectionMethod", "ReflectionProperty"]),
    );
    container.register_attribute_for_autoconfiguration_with_reflector(
        AS_TAGGED_ITEM,
        recording(&calls),
        typed(&["\\Reflector"]),
    );
    container
        .register("s", Some("Service"))
        .unwrap()
        .set_autoconfigured(true);

    AttributeAutoconfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        vec![
            "class Service",
            "parameter $a",
            "method run",
            "method run",
            "parameter $a",
            "property p",
            "property p",
        ],
        *calls.lock().unwrap()
    );
}

/// A configurator reflects classes through the container's registry, as
/// PHP's `new \ReflectionClass($class)` in a configurator sees every
/// class (a bundle's configurator reads the attributed class's parent).
#[test]
fn configurators_see_the_container_classes_as_the_current_registry() {
    use php2rs_rustfony_dependency_injection::class_metadata::current_class_registry;

    assert!(current_class_registry().is_none());
    let mut container = container();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    container.register_attribute_for_autoconfiguration(
        AS_TAGGED_ITEM,
        Arc::new(
            move |_: &Definition, _: &AttributeMetadata, reflector: &Reflector| {
                let Reflector::Class(class) = reflector else {
                    return Ok(());
                };
                let classes = current_class_registry().expect("the container's classes");
                record
                    .lock()
                    .unwrap()
                    .push((class.name.clone(), classes.class("stdClass").is_some()));
                Ok(())
            },
        ),
    );
    container
        .register("s", Some(TEST_SERVICE))
        .unwrap()
        .set_autoconfigured(true);

    AttributeAutoconfigurationPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        vec![(TEST_SERVICE.to_string(), true)],
        *seen.lock().unwrap()
    );
    assert!(current_class_registry().is_none());
}

/// The configurator of `attribute` runs for `service`, whose attribute has
/// another spelling of that name.
fn assert_configurator_runs(attribute: &str, service: &str) {
    let mut container = container();
    container.register_attribute_for_autoconfiguration(
        attribute,
        Arc::new(
            |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                definition.add_tag("processed.tag", PhpArray::new());
                Ok(())
            },
        ),
    );
    let definition = container.register("foo", Some(service)).unwrap();
    definition.set_autoconfigured(true);

    AttributeAutoconfigurationPass::new()
        .process(&mut container)
        .unwrap();

    let conditional = Definition::child("");
    conditional.add_tag("processed.tag", PhpArray::new());
    let mut expected = PhpArray::new();
    expected.insert(service, conditional.to_value());
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(definition.instanceof_conditionals())
    ));
}

#[test]
fn testConfiguratorRunsForAttributeWrittenWithAnAliasedName() {
    assert_configurator_runs(
        AS_TAGGED_ITEM,
        &test_class("TestServiceWithAliasedAttribute"),
    );
}

#[test]
fn testConfiguratorRunsForAttributeWrittenInAnotherLetterCase() {
    assert_configurator_runs(
        &test_class("TestAttribute"),
        &test_class("TestServiceWithLowercaseAttribute"),
    );
}

/// The container owns a service object: it is gone (upstream's
/// `\WeakReference`) with the container, while the pass lives on.
#[test]
fn testProcessDoesNotKeepTheContainer() {
    let mut container = container();
    container.register_attribute_for_autoconfiguration(
        AS_TAGGED_ITEM,
        Arc::new(|_: &Definition, _: &AttributeMetadata, _: &Reflector| Ok(())),
    );
    container
        .register("foo", Some(TEST_SERVICE))
        .unwrap()
        .set_autoconfigured(true);
    let tracked = StdClass::object(PhpArray::new());
    let Value::Object(object) = &tracked else {
        unreachable!()
    };
    let reference = Arc::downgrade(object);
    container.set("tracked", Some(tracked)).unwrap();

    let mut pass = AttributeAutoconfigurationPass::new();
    pass.process(&mut container).unwrap();
    assert!(reference.upgrade().is_some());

    drop(container);

    assert!(reference.upgrade().is_none());
    drop(pass);
}
