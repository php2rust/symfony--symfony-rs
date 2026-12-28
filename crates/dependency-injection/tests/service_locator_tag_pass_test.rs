//! Tests/Compiler/ServiceLocatorTagPassTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's.
//!
//! The fixture classes and the classes the test file declares are class
//! metadata whose constructors give `ServiceObject`s. A container that
//! gets a service is a shared builder, which resolves service closures.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ServiceLocatorTagPassTest.php
#![allow(non_snake_case, clippy::unwrap_used, clippy::needless_pass_by_value)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{
    BoundArgument, DEFAULTS_BINDING, IteratorArgument, ServiceLocatorArgument,
};
use php2rs_rustfony_dependency_injection::attribute::property;
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, ServiceLocatorTagPass,
};
use php2rs_rustfony_dependency_injection::service_locator::{self, SERVICE_LOCATOR_CLASS};
use php2rs_rustfony_dependency_injection::service_object::call_method;
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference, ServiceObject,
};

fn keys(array: &PhpArray) -> Vec<String> {
    array
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}

fn factory_service(container: &ContainerBuilder, id: &str) -> String {
    let factory = container.get_definition(id).unwrap().factory();
    let Value::Array(factory) = factory else {
        panic!("not a factory array");
    };
    Reference::from_value(factory.get(&Key::Int(0)).unwrap())
        .unwrap()
        .id()
        .to_string()
}

#[test]
fn testNoServices() {
    let mut container = ContainerBuilder::new();

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .add_tag("container.service_locator", PhpArray::new());

    let e = ServiceLocatorTagPass::new()
        .process(&mut container)
        .unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "Invalid definition for service \"foo\": an array of references is expected as first argument when the \"container.service_locator\" tag is set.",
        e.message()
    );
}

#[test]
fn testServiceListIsOrdered() {
    let mut container = ContainerBuilder::new();

    container.register("bar", Some("CustomDefinition")).unwrap();
    container.register("baz", Some("CustomDefinition")).unwrap();

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(PhpArray::list([
            Value::from(Reference::new("baz")),
            Value::from(Reference::new("bar")),
        ]))]))
        .add_tag("container.service_locator", PhpArray::new());

    ServiceLocatorTagPass::new()
        .process(&mut container)
        .unwrap();

    let Value::Array(argument) = container
        .get_definition("foo")
        .unwrap()
        .argument(0)
        .unwrap()
    else {
        panic!("not an array");
    };
    assert_eq!(vec!["bar", "baz"], keys(&argument));
}

#[test]
fn testBindingsAreCopied() {
    let mut container = ContainerBuilder::new();

    container
        .register("foo", None)
        .unwrap()
        .set_bindings(&php_array!["foo" => "foo"]);

    let locator = ServiceLocatorTagPass::register(
        &mut container,
        &php_array!["foo" => Value::from(Reference::new("foo"))],
        Some("foo"),
    )
    .unwrap();
    let locator = factory_service(&container, locator.id());
    let locator = container.get_definition(&locator).unwrap();

    assert_eq!(vec!["foo"], keys(&locator.bindings()));
    assert!(
        BoundArgument::from_value(locator.bindings().get(&Key::from("foo")).unwrap()).is_some()
    );
}

#[test]
fn testLocatorIdDoesNotDependOnTheFileDeclaringBindings() {
    assert_eq!(
        register_locator_with_binding(BoundArgument::new(
            Value::from("bar"),
            true,
            DEFAULTS_BINDING,
            Some("/project-a/config/services.yaml".to_string())
        )),
        register_locator_with_binding(BoundArgument::new(
            Value::from("bar"),
            true,
            DEFAULTS_BINDING,
            Some("/project-b/config/services.yaml".to_string())
        ))
    );
}

#[test]
fn testLocatorIdDoesNotDependOnPreviouslyCreatedBindings() {
    let id = register_locator_with_binding(BoundArgument::new(
        Value::from("bar"),
        true,
        DEFAULTS_BINDING,
        None,
    ));
    BoundArgument::new(Value::from("baz"), true, 0, None);

    assert_eq!(
        id,
        register_locator_with_binding(BoundArgument::new(
            Value::from("bar"),
            true,
            DEFAULTS_BINDING,
            None
        ))
    );
}

#[test]
fn testLocatorsAreSharedOnlyByServicesSharingTheSameBindings() {
    let mut container = ContainerBuilder::new();
    let bindings = php_array![
        "$bar" => BoundArgument::new(Value::from("bar"), true, DEFAULTS_BINDING, None).to_value()
    ];
    container
        .register("foo1", None)
        .unwrap()
        .set_bindings(&bindings);
    container
        .register("foo2", None)
        .unwrap()
        .set_bindings(&bindings);
    container.register("foo3", None).unwrap().set_bindings(&php_array![
        "$bar" => BoundArgument::new(Value::from("bar"), true, DEFAULTS_BINDING, None).to_value()
    ]);

    let mut locators = Vec::new();
    for id in ["foo1", "foo2", "foo3"] {
        let locator = ServiceLocatorTagPass::register(
            &mut container,
            &php_array!["baz" => Value::from(Reference::new("baz"))],
            Some(id),
        )
        .unwrap();
        locators.push(factory_service(&container, locator.id()));
    }

    assert_eq!(locators[0], locators[1]);
    assert_ne!(locators[0], locators[2]);
    assert!(
        Value::Array(container.get_definition("foo3").unwrap().bindings()).identical(
            &Value::Array(container.get_definition(&locators[2]).unwrap().bindings())
        )
    );
}

#[test]
fn testServicesKeysAreKept() {
    let mut container = ContainerBuilder::new();
    container.register("service-1", None).unwrap();
    container.register("service-2", None).unwrap();
    container.register("service-3", None).unwrap();

    let mut map = PhpArray::new();
    map.insert(0, Value::from(Reference::new("service-1")));
    map.insert("service-2", Value::from(Reference::new("service-2")));
    map.insert("foo", Value::from(Reference::new("service-3")));
    let locator = ServiceLocatorTagPass::register(&mut container, &map, None).unwrap();
    let locator = container.get_definition(locator.id()).unwrap();
    let Some(Value::Array(factories)) = locator.arguments().get(&Key::Int(0)).cloned() else {
        panic!("not an array");
    };

    assert_eq!(
        vec![Key::Int(0), Key::from("service-2"), Key::from("foo")],
        factories.keys().cloned().collect::<Vec<Key>>()
    );
}

#[test]
fn testDefinitionOrderIsTheSame() {
    let mut container = ContainerBuilder::new();
    container.register("service-1", None).unwrap();
    container.register("service-2", None).unwrap();

    let locator = ServiceLocatorTagPass::register(
        &mut container,
        &php_array![
            "service-2" => Value::from(Reference::new("service-2")),
            "service-1" => Value::from(Reference::new("service-1")),
        ],
        None,
    )
    .unwrap();
    let locator = container.get_definition(locator.id()).unwrap();
    let Some(Value::Array(factories)) = locator.arguments().get(&Key::Int(0)).cloned() else {
        panic!("not an array");
    };

    assert_eq!(vec!["service-2", "service-1"], keys(&factories));
}

#[test]
fn testBindingsAreProcessed() {
    let mut container = ContainerBuilder::new();

    let definition = container.register("foo", None).unwrap();
    definition.set_bindings(
        &php_array!["foo" => ServiceLocatorArgument::new(PhpArray::new()).to_value()],
    );

    ServiceLocatorTagPass::new()
        .process(&mut container)
        .unwrap();

    let binding =
        BoundArgument::from_value(definition.bindings().get(&Key::from("foo")).unwrap()).unwrap();
    assert!(Reference::from_value(binding.values().get(&Key::Int(0)).unwrap()).is_some());
}

fn register_locator_with_binding(binding: BoundArgument) -> String {
    let mut container = ContainerBuilder::new();
    container
        .register("foo", None)
        .unwrap()
        .set_bindings(&php_array!["$bar" => binding.to_value()]);

    ServiceLocatorTagPass::register(
        &mut container,
        &php_array!["baz" => Value::from(Reference::new("baz"))],
        Some("foo"),
    )
    .unwrap()
    .id()
    .to_string()
}

const FIXTURES: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";
const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";

/// A class whose constructor gives an object of it, with no properties.
fn plain(class: &str) -> ClassMetadata {
    let constructed = class.to_owned();
    ClassMetadata::class(class)
        .with_constructor(move |_| Ok(ServiceObject::new(&constructed).into_value()))
}

/// The fixture classes and the classes of `ServiceLocatorTagPassTest.php`:
/// `Locator` (`__construct(ServiceLocator $locator)`, `public $locator`),
/// `Service`, `DecoratedService`, `AsTaggedItemService`
/// (`#[AsTaggedItem(index: 'custom_key')]`) and its decorator.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    for short in ["CustomDefinition", "TestDefinition1", "TestDefinition2"] {
        registry.add_class(plain(&format!("{FIXTURES}{short}")));
    }
    for short in [
        "Service",
        "DecoratedService",
        "AsTaggedItemServiceDecorator",
    ] {
        registry.add_class(plain(&format!("{NS}{short}")));
    }
    let mut as_tagged_item = plain(&format!("{NS}AsTaggedItemService"));
    as_tagged_item.attributes = vec![AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\AsTaggedItem".to_owned(),
        arguments: php_array!["index" => "custom_key"],
    }];
    registry.add_class(as_tagged_item);
    let locator = format!("{NS}Locator");
    let constructed = locator.clone();
    registry.add_class(
        ClassMetadata::class(&locator)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("locator", Some(SERVICE_LOCATOR_CLASS)),
            ]))
            .with_constructor(move |arguments| {
                Ok(ServiceObject::new(&constructed)
                    .with_property(
                        "locator",
                        arguments.get(&0.into()).cloned().unwrap_or_default(),
                    )
                    .into_value())
            }),
    );
    Arc::new(registry)
}

/// `new ContainerBuilder()` with [`classes`].
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    container
}

/// The container shared, so that `get()` resolves service closures.
fn shared(container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

/// `(new ServiceLocatorTagPass())->process($container)`, then the
/// container shared.
fn processed(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    ServiceLocatorTagPass::new()
        .process(&mut container)
        .unwrap();
    shared(container)
}

/// `$container->compile()`, then the container shared.
fn compiled(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    container.compile(false).unwrap();
    shared(container)
}

/// `$container->get($id)`.
fn get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default()
}

/// `$locator($id)::class`.
fn invoked_class(locator: &Value, id: impl Into<Value>) -> String {
    let service = call_method(locator, "__invoke", &[id.into()]).unwrap();
    service.as_object().unwrap().class().to_string()
}

/// `$locator->has($id)`.
fn has(locator: &Value, id: &str) -> bool {
    call_method(locator, "has", &[Value::from(id)])
        .unwrap()
        .is_truthy()
}

/// `$value instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class().eq_ignore_ascii_case(class) || o.instance_of(class))
}

fn fixture(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

fn compiler(short: &str) -> String {
    format!("{NS}{short}")
}

#[test]
fn testScalarServices() {
    let mut container = container();

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(php_array![0 => "dummy"])]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");
    let dummy = call_method(&locator, "get", &[Value::Int(0)]).unwrap();
    assert!(Value::from("dummy").identical(&dummy));
}

#[test]
fn testProcessValue() {
    let mut container = container();

    container
        .register("bar", Some(&fixture("CustomDefinition")))
        .unwrap();
    container
        .register("baz", Some(&fixture("CustomDefinition")))
        .unwrap();

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(php_array![
            0 => Reference::new("bar"),
            1 => Reference::new("baz"),
            "some.service" => Reference::new("bar"),
            "inlines.service" => Definition::new(Some(&fixture("CustomDefinition")), PhpArray::new()).to_value(),
        ])]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");

    for id in ["bar", "baz", "some.service", "inlines.service"] {
        assert_eq!(fixture("CustomDefinition"), invoked_class(&locator, id));
    }
}

#[test]
fn testServiceWithKeyOverwritesPreviousInheritedKey() {
    let mut container = container();

    container
        .register("bar", Some(&fixture("TestDefinition1")))
        .unwrap();
    container
        .register("baz", Some(&fixture("TestDefinition2")))
        .unwrap();

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(php_array![
            0 => Reference::new("bar"),
            "bar" => Reference::new("baz"),
        ])]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");

    assert_eq!(fixture("TestDefinition2"), invoked_class(&locator, "bar"));
}

#[test]
fn testInheritedKeyOverwritesPreviousServiceWithKey() {
    let mut container = container();

    container
        .register("bar", Some(&fixture("TestDefinition1")))
        .unwrap();
    container
        .register("baz", Some(&fixture("TestDefinition2")))
        .unwrap();

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(php_array![
            "bar" => Reference::new("baz"),
            0 => Reference::new("bar"),
            16 => Reference::new("baz"),
        ])]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");

    assert_eq!(fixture("TestDefinition1"), invoked_class(&locator, "bar"));
    assert_eq!(fixture("TestDefinition2"), invoked_class(&locator, 16));
}

#[test]
fn testTaggedServices() {
    let mut container = container();

    container
        .register("bar", Some(&fixture("TestDefinition1")))
        .unwrap()
        .add_tag("test_tag", PhpArray::new());
    container
        .register("baz", Some(&fixture("TestDefinition2")))
        .unwrap()
        .add_tag("test_tag", PhpArray::new());

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([IteratorArgument::tagged(
            "test_tag",
            None,
            true,
            Vec::new(),
            true,
        )
        .to_value()]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");

    assert_eq!(fixture("TestDefinition1"), invoked_class(&locator, "bar"));
    assert_eq!(fixture("TestDefinition2"), invoked_class(&locator, "baz"));
}

#[test]
fn testTaggedServicesKeysAreKept() {
    let mut container = container();

    container
        .register("bar", Some(&fixture("TestDefinition1")))
        .unwrap()
        .add_tag("test_tag", php_array!["index" => 0]);
    container
        .register("baz", Some(&fixture("TestDefinition2")))
        .unwrap()
        .add_tag("test_tag", php_array!["index" => 1]);

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([IteratorArgument::tagged(
            "test_tag",
            Some("index"),
            true,
            Vec::new(),
            true,
        )
        .to_value()]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");

    assert_eq!(fixture("TestDefinition1"), invoked_class(&locator, 0));
    assert_eq!(fixture("TestDefinition2"), invoked_class(&locator, 1));
}

#[test]
fn testNestedServiceLocatorArgument() {
    let mut container = container();

    container
        .register("bar", Some(&fixture("TestDefinition1")))
        .unwrap()
        .add_tag("test_tag", PhpArray::new());

    container
        .register("foo", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(php_array![
            "nested" => ServiceLocatorArgument::from_tagged(IteratorArgument::tagged(
                "test_tag",
                None,
                true,
                Vec::new(),
                true,
            ))
            .to_value(),
        ])]))
        .add_tag("container.service_locator", PhpArray::new());

    let container = processed(container);

    let locator = get(&container, "foo");
    let nested = call_method(&locator, "get", &[Value::from("nested")]).unwrap();

    assert!(instance_of(&nested, SERVICE_LOCATOR_CLASS));
    let bar = call_method(&nested, "get", &[Value::from("bar")]).unwrap();
    assert_eq!(fixture("TestDefinition1"), bar.as_object().unwrap().class());
}

/// `new Definition(Locator::class)` (public) with a service locator of
/// the `test_tag` services, indexed by `$index_attribute`.
fn locator_definition(index_attribute: Option<&str>) -> Definition {
    let locator = Definition::new(Some(&compiler("Locator")), PhpArray::new());
    locator.set_public(true);
    locator.add_argument(
        ServiceLocatorArgument::from_tagged(IteratorArgument::tagged(
            "test_tag",
            index_attribute,
            true,
            Vec::new(),
            true,
        ))
        .to_value(),
    );
    locator
}

#[test]
fn testIndexedByServiceIdWithDecoration() {
    let mut container = container();

    container
        .set_definition(&compiler("Locator"), locator_definition(None))
        .unwrap();

    let service = Definition::new(Some(&compiler("Service")), PhpArray::new());
    service.set_public(true);
    service.add_tag("test_tag", PhpArray::new());

    container
        .set_definition(&compiler("Service"), service)
        .unwrap();

    let decorated = Definition::new(Some(&compiler("DecoratedService")), PhpArray::new());
    decorated.set_public(true);
    decorated
        .set_decorated_service(
            Some(&compiler("Service")),
            None,
            0,
            InvalidBehavior::Exception,
        )
        .unwrap();

    container
        .set_definition(&compiler("DecoratedService"), decorated)
        .unwrap();

    let container = compiled(container);

    let locator = property(&get(&container, &compiler("Locator")), "locator");
    assert!(has(&locator, &compiler("Service")));
    assert!(!has(&locator, &compiler("DecoratedService")));
    let service = call_method(&locator, "get", &[Value::from(compiler("Service"))]).unwrap();
    assert!(instance_of(&service, &compiler("DecoratedService")));
}

#[test]
fn testIndexedByAsTaggedItemWithDecoration() {
    let mut container = container();

    container
        .set_definition(&compiler("Locator"), locator_definition(Some("key")))
        .unwrap();

    let service = Definition::new(Some(&compiler("AsTaggedItemService")), PhpArray::new());
    service.set_public(true);
    service.set_autoconfigured(true);
    service.add_tag("test_tag", PhpArray::new());

    container
        .set_definition(&compiler("AsTaggedItemService"), service)
        .unwrap();

    let decorated = Definition::new(
        Some(&compiler("AsTaggedItemServiceDecorator")),
        PhpArray::new(),
    );
    decorated.set_public(true);
    decorated
        .set_decorated_service(
            Some(&compiler("AsTaggedItemService")),
            None,
            0,
            InvalidBehavior::Exception,
        )
        .unwrap();

    container
        .set_definition(&compiler("AsTaggedItemServiceDecorator"), decorated)
        .unwrap();

    let container = compiled(container);

    let locator = property(&get(&container, &compiler("Locator")), "locator");
    assert!(has(&locator, "custom_key"));
    let service = call_method(&locator, "get", &[Value::from("custom_key")]).unwrap();
    assert!(instance_of(
        &service,
        &compiler("AsTaggedItemServiceDecorator")
    ));
}

#[test]
fn testExcludeSelfFromTaggedServiceLocator() {
    let mut container = container();

    let locator = locator_definition(None);
    locator.add_tag("test_tag", PhpArray::new());
    container
        .set_definition(&compiler("Locator"), locator)
        .unwrap();

    let service = Definition::new(Some(&compiler("Service")), PhpArray::new());
    service.set_public(true);
    service.add_tag("test_tag", PhpArray::new());

    container
        .set_definition(&compiler("Service"), service)
        .unwrap();

    let container = compiled(container);

    let locator = property(&get(&container, &compiler("Locator")), "locator");
    assert!(
        has(&locator, &compiler("Service")),
        "Other tagged services should be in the locator"
    );
    assert!(
        !has(&locator, &compiler("Locator")),
        "The service itself should be excluded via excludeSelf"
    );
}
