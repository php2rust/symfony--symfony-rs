//! Tests/Compiler/IntegrationTest.php: compiler passes working together,
//! on a `ContainerBuilder` compiled with every default pass.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/IntegrationTest.php

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::{
    BoundArgument, IteratorArgument, RewindableGenerator, ServiceLocatorArgument,
};
use symfony_dependency_injection::attribute::{new_instance, property};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::SUBSCRIBED_SERVICE;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_locator::{self, SERVICE_LOCATOR_CLASS};
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, InvalidBehavior, Reference, ServiceObject,
};

/// `Tests\Compiler\*` classes declared in `IntegrationTest.php`.
const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";

/// A builder without resource tracking (`setResourceTracking(false)`).
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container
}

/// `$definition->getArguments()[$i]` as a definition.
fn argument_definition(definition: &Definition, i: i64) -> Option<Definition> {
    definition
        .arguments()
        .get(&i.into())
        .and_then(Definition::from_value)
}

/// This tests that dependencies are correctly processed.
///
/// We're checking that:
///
/// * A is public, B/C are private
/// * A -> C
/// * B -> C
#[test]
fn testProcessRemovesAndInlinesRecursively() {
    let mut container = container();

    let a = container.register("a", Some("\\stdClass")).unwrap();
    a.add_argument(Value::from(Reference::new("c")))
        .set_public(true);

    container
        .register("b", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("c")));

    let c = container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(argument_definition(&a, 0).is_some_and(|argument| argument.ptr_eq(&c)));
    assert!(!container.has_definition("b"));
    assert!(!container.has_definition("c"));
}

#[test]
fn testProcessInlinesReferencesToAliases() {
    let mut container = container();

    let a = container.register("a", Some("\\stdClass")).unwrap();
    a.add_argument(Value::from(Reference::new("b")))
        .set_public(true);

    container.set_alias("b", Alias::new("c", false)).unwrap();

    let c = container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(argument_definition(&a, 0).is_some_and(|argument| argument.ptr_eq(&c)));
    assert!(!container.has_alias("b"));
    assert!(!container.has_definition("c"));
}

#[test]
fn testProcessInlinesWhenThereAreMultipleReferencesButFromTheSameDefinition() {
    let mut container = container();

    container
        .register("a", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("b")))
        .add_method_call(
            "setC",
            PhpArray::list([Value::from(Reference::new("c"))]),
            false,
        )
        .unwrap()
        .set_public(true);

    container
        .register("b", Some("\\stdClass"))
        .unwrap()
        .add_argument(Value::from(Reference::new("c")));

    container.register("c", Some("\\stdClass")).unwrap();

    container.compile(false).unwrap();

    assert!(container.has_definition("a"));
    assert!(!container.has_definition("b"));
    assert!(!container.has_definition("c"), "Service C was not inlined.");
}

/// `$container->get($id)`.
fn get(container: &mut ContainerBuilder, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default()
}

/// `$value instanceof $class`: its own class, or one it declares.
fn instance_of(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class().eq_ignore_ascii_case(class) || o.instance_of(class))
}

/// `DecoratedServiceLocator` (`implements ServiceProviderInterface`,
/// `__construct(ServiceLocator $locator)`, delegating `get()`, `has()`
/// and `getProvidedServices()`), with `ServiceLocator` itself.
fn decorated_service_locator_classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    registry
        .add_class(ClassMetadata::interface(
            "Psr\\Container\\ContainerInterface",
        ))
        .add_class(
            ClassMetadata::interface("Symfony\\Contracts\\Service\\ServiceProviderInterface")
                .with_interfaces(&["Psr\\Container\\ContainerInterface"]),
        );
    let class = format!("{NS}DecoratedServiceLocator");
    let constructed = class.clone();
    registry.add_class(
        ClassMetadata::class(&class)
            .with_interfaces(&["Symfony\\Contracts\\Service\\ServiceProviderInterface"])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("locator", Some(SERVICE_LOCATOR_CLASS)),
            ]))
            .with_constructor(move |arguments| {
                let locator = arguments.get(&0.into()).cloned().unwrap_or_default();
                let delegate = |name: &'static str| {
                    let locator = locator.clone();
                    move |_: &ServiceObject, args: &[Value]| call_method(&locator, name, args)
                };
                Ok(ServiceObject::new(&constructed)
                    .method("get", delegate("get"))
                    .method("has", delegate("has"))
                    .method("getProvidedServices", delegate("getProvidedServices"))
                    .into_value())
            }),
    );
    Arc::new(registry)
}

#[test]
fn testAliasDecoratedService() {
    let decorated_service_locator = format!("{NS}DecoratedServiceLocator");
    let mut container = ContainerBuilder::new();
    container.set_class_registry(decorated_service_locator_classes());

    container
        .register("service", Some(SERVICE_LOCATOR_CLASS))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Array(PhpArray::new())]));
    container
        .register("decorator", Some(&decorated_service_locator))
        .unwrap()
        .set_decorated_service(Some("service"), None, 0, InvalidBehavior::Exception)
        .unwrap()
        .set_autowired(true)
        .set_public(true);
    container
        .set_alias(SERVICE_LOCATOR_CLASS, "decorator.inner")
        .unwrap()
        .set_public(true);
    container
        .register("user_service", Some(&decorated_service_locator))
        .unwrap()
        .set_autowired(true);

    container.compile(false).unwrap();

    assert!(instance_of(
        &get(&mut container, "service"),
        &decorated_service_locator
    ));
    assert!(instance_of(
        &get(&mut container, SERVICE_LOCATOR_CLASS),
        SERVICE_LOCATOR_CLASS
    ));
    let service = get(&mut container, "service");
    assert!(service.identical(&get(&mut container, "decorator")));
}

/// `Tests\Fixtures\*` classes.
const FIXTURES: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";

fn fixture(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

fn static_method(name: &str, returns: Value) -> MethodMetadata {
    MethodMetadata::public(name)
        .with_static(true)
        .with_returns(returns)
}

/// `BarTagClass`, `FooTagClass` (their static `getDefaultFooName()`,
/// `getFooBar()` and `getPriority()`), `FooBarTaggedClass` and
/// `FooBarTaggedForDefaultPriorityClass` (`__construct($param = [])`,
/// `getParam()`).
fn tag_classes() -> Arc<ClassRegistry> {
    Arc::new(tag_registry())
}

/// The classes of [`tag_classes`], to add others to.
fn tag_registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    registry
        .add_class(
            ClassMetadata::class(&fixture("BarTagClass"))
                .with_method(static_method(
                    "getDefaultFooName",
                    Value::from("bar_tag_class"),
                ))
                .with_method(static_method(
                    "getFooBar",
                    Value::from("bar_tab_class_with_defaultmethod"),
                ))
                .with_method(static_method("getPriority", Value::Int(0)).with_return_type("int")),
        )
        .add_class(
            ClassMetadata::class(&fixture("FooTagClass"))
                .with_method(static_method(
                    "getDefaultFooName",
                    Value::from("foo_tag_class"),
                ))
                .with_method(static_method("getPriority", Value::Int(20)).with_return_type("int")),
        );
    for short in ["FooBarTaggedClass", "FooBarTaggedForDefaultPriorityClass"] {
        let class = fixture(short);
        let constructed = class.clone();
        registry.add_class(
            ClassMetadata::class(&class)
                .with_method(MethodMetadata::public("getParam"))
                .with_constructor(move |arguments| {
                    let param = arguments
                        .get(&0.into())
                        .cloned()
                        .unwrap_or(Value::Array(PhpArray::new()));
                    Ok(ServiceObject::new(&constructed)
                        .method("getParam", move |_, _| Ok(param.clone()))
                        .into_value())
                }),
        );
    }
    registry
}

/// A builder with the tag classes, shared as a kernel holds it: lazy
/// arguments resolve through it.
fn tag_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(tag_classes());
    container
}

/// `$container`, compiled and shared.
fn compiled_shared(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    container.compile(false).unwrap();
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

/// `$container->get($id)` on a shared builder.
fn shared_get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    let mut container = container.lock().unwrap();
    get(&mut container, id)
}

/// `$s->getParam()`.
fn param(service: &Value) -> Value {
    call_method(service, "getParam", &[]).unwrap()
}

/// `iterator_to_array($s->getParam()->getIterator())`, as key/value
/// pairs.
fn iterated(service: &Value) -> Vec<(Value, Value)> {
    let param = param(service);
    let generator = downcast::<RewindableGenerator>(&param).unwrap();
    generator.get_iterator().map(Result::unwrap).collect()
}

/// `assertSame($expected, $actual)` of two arrays of objects.
#[track_caller]
fn assert_same_pairs(expected: &[(Value, Value)], actual: &[(Value, Value)]) {
    assert_eq!(expected.len(), actual.len(), "{actual:?}");
    for ((ek, ev), (ak, av)) in expected.iter().zip(actual) {
        assert!(ek.identical(ak), "{ek:?} !== {ak:?}");
        assert!(ev.identical(av), "{ek:?}: not the same object");
    }
}

/// `$serviceLocator->get($id)`, with `$s->getParam() instanceof
/// ServiceLocator` checked first.
fn located(service: &Value, ids: &[&str]) -> Vec<(Value, Value)> {
    let locator = param(service);
    assert!(
        instance_of(&locator, SERVICE_LOCATOR_CLASS),
        "Wrong instance, should be an instance of ServiceLocator, {} given",
        locator.debug_type()
    );
    ids.iter()
        .map(|id| {
            (
                Value::from(*id),
                call_method(&locator, "get", &[Value::from(*id)]).unwrap(),
            )
        })
        .collect()
}

#[test]
fn testTaggedServiceWithIndexAttribute() {
    let (bar, foo, tagged) = (
        fixture("BarTagClass"),
        fixture("FooTagClass"),
        fixture("FooBarTaggedClass"),
    );
    let mut container = tag_container();
    container
        .register(&bar, None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["foo" => "bar"]);
    container
        .register(&foo, None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", PhpArray::new());
    container
        .register(&tagged, None)
        .unwrap()
        .add_argument(
            IteratorArgument::tagged("foo_bar", Some("foo"), false, Vec::new(), true).to_value(),
        )
        .set_public(true);

    let container = compiled_shared(container);

    let s = shared_get(&container, &tagged);

    let param = iterated(&s);
    assert_same_pairs(
        &[
            (Value::from("bar"), shared_get(&container, &bar)),
            (Value::from("foo_tag_class"), shared_get(&container, &foo)),
        ],
        &param,
    );
}

/// The legacy `$defaultIndexMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedServiceWithIndexAttributeAndDefaultMethod() {
    let (bar, foo, tagged) = (
        fixture("BarTagClass"),
        fixture("FooTagClass"),
        fixture("FooBarTaggedClass"),
    );
    let mut container = tag_container();
    container
        .register(&bar, None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", PhpArray::new());
    container
        .register(&foo, None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["foo" => "foo"]);
    container
        .register(&tagged, None)
        .unwrap()
        .add_argument(
            IteratorArgument::tagged_legacy(
                "foo_bar",
                Some("foo"),
                Some("getFooBar"),
                false,
                None,
                Vec::new(),
                true,
            )
            .to_value(),
        )
        .set_public(true);

    let container = compiled_shared(container);

    let s = shared_get(&container, &tagged);

    let param = iterated(&s);
    assert_same_pairs(
        &[
            (
                Value::from("bar_tab_class_with_defaultmethod"),
                shared_get(&container, &bar),
            ),
            (Value::from("foo"), shared_get(&container, &foo)),
        ],
        &param,
    );
}

/// The legacy `$defaultPriorityMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedServiceWithDefaultPriorityMethod() {
    let (bar, foo, tagged) = (
        fixture("BarTagClass"),
        fixture("FooTagClass"),
        fixture("FooBarTaggedForDefaultPriorityClass"),
    );
    let mut container = tag_container();
    container
        .register(&bar, None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", PhpArray::new());
    container
        .register(&foo, None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["foo" => "foo"]);
    container
        .register(&tagged, None)
        .unwrap()
        .add_argument(
            IteratorArgument::tagged_legacy(
                "foo_bar",
                None,
                None,
                false,
                Some("getPriority"),
                Vec::new(),
                true,
            )
            .to_value(),
        )
        .set_public(true);

    let container = compiled_shared(container);

    let s = shared_get(&container, &tagged);

    let param = iterated(&s);
    assert_same_pairs(
        &[
            (Value::Int(0), shared_get(&container, &foo)),
            (Value::Int(1), shared_get(&container, &bar)),
        ],
        &param,
    );
}

/// The `bar_tag` and `foo_tag` services tagged `foo_bar` with
/// `$bar_tags` and `$foo_tags` (tag attributes, each tag once or more), and `foo_bar_tagged`
/// getting `$argument`.
fn locator_container(
    bar_tags: &[PhpArray],
    foo_tags: &[PhpArray],
    argument: IteratorArgument,
) -> Arc<Mutex<ContainerBuilder>> {
    let mut container = tag_container();
    let definition = container
        .register("bar_tag", Some(&fixture("BarTagClass")))
        .unwrap();
    definition.set_public(true);
    for attributes in bar_tags {
        definition.add_tag("foo_bar", attributes.clone());
    }
    if !foo_tags.is_empty() {
        let definition = container
            .register("foo_tag", Some(&fixture("FooTagClass")))
            .unwrap();
        definition.set_public(true);
        for attributes in foo_tags {
            definition.add_tag("foo_bar", attributes.clone());
        }
    }
    container
        .register("foo_bar_tagged", Some(&fixture("FooBarTaggedClass")))
        .unwrap()
        .add_argument(ServiceLocatorArgument::from_tagged(argument).to_value())
        .set_public(true);
    compiled_shared(container)
}

#[test]
fn testTaggedServiceLocatorWithIndexAttribute() {
    let container = locator_container(
        &[php_array!["foo" => "bar"]],
        &[PhpArray::new()],
        IteratorArgument::tagged("foo_bar", Some("foo"), true, Vec::new(), true),
    );

    let s = shared_get(&container, "foo_bar_tagged");

    let same = located(&s, &["bar", "foo_tag_class"]);
    assert_same_pairs(
        &[
            (Value::from("bar"), shared_get(&container, "bar_tag")),
            (
                Value::from("foo_tag_class"),
                shared_get(&container, "foo_tag"),
            ),
        ],
        &same,
    );
}

/// The legacy `$defaultIndexMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedServiceLocatorWithIndexAttributeAndDefaultMethod() {
    let container = locator_container(
        &[PhpArray::new()],
        &[php_array!["foo" => "foo"]],
        IteratorArgument::tagged_legacy(
            "foo_bar",
            Some("foo"),
            Some("getFooBar"),
            true,
            None,
            Vec::new(),
            true,
        ),
    );

    let s = shared_get(&container, "foo_bar_tagged");

    let same = located(&s, &["bar_tab_class_with_defaultmethod", "foo"]);
    assert_same_pairs(
        &[
            (
                Value::from("bar_tab_class_with_defaultmethod"),
                shared_get(&container, "bar_tag"),
            ),
            (Value::from("foo"), shared_get(&container, "foo_tag")),
        ],
        &same,
    );
}

#[test]
fn testTaggedServiceLocatorWithMultipleIndexAttribute() {
    let container = locator_container(
        &[
            php_array!["foo" => "bar"],
            php_array!["foo" => "bar_duplicate"],
        ],
        &[PhpArray::new(), PhpArray::new()],
        IteratorArgument::tagged("foo_bar", Some("foo"), true, Vec::new(), true),
    );

    let s = shared_get(&container, "foo_bar_tagged");

    let same = located(&s, &["bar", "bar_duplicate", "foo_tag_class"]);
    assert_same_pairs(
        &[
            (Value::from("bar"), shared_get(&container, "bar_tag")),
            (
                Value::from("bar_duplicate"),
                shared_get(&container, "bar_tag"),
            ),
            (
                Value::from("foo_tag_class"),
                shared_get(&container, "foo_tag"),
            ),
        ],
        &same,
    );
}

#[test]
fn testTaggedServiceLocatorWithFallback() {
    let container = locator_container(
        &[PhpArray::new()],
        &[],
        IteratorArgument::tagged("foo_bar", None, true, Vec::new(), true),
    );

    let s = shared_get(&container, "foo_bar_tagged");

    let expected = [(Value::from("bar_tag"), shared_get(&container, "bar_tag"))];
    assert_same_pairs(&expected, &located(&s, &["bar_tag"]));
}

#[test]
fn testTaggedServiceLocatorWithDefaultIndex() {
    let mut container = tag_container();
    container
        .register("bar_tag", Some(&fixture("BarTagClass")))
        .unwrap()
        .set_public(true)
        .add_tag("app.foo_bar", php_array!["foo_bar" => "baz"]);
    container
        .register("foo_bar_tagged", Some(&fixture("FooBarTaggedClass")))
        .unwrap()
        .add_argument(
            ServiceLocatorArgument::from_tagged(IteratorArgument::tagged(
                "app.foo_bar",
                None,
                true,
                Vec::new(),
                true,
            ))
            .to_value(),
        )
        .set_public(true);
    let container = compiled_shared(container);

    let s = shared_get(&container, "foo_bar_tagged");

    let expected = [(Value::from("baz"), shared_get(&container, "bar_tag"))];
    assert_same_pairs(&expected, &located(&s, &["baz"]));
}

const AUTOWIRE_ITERATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireIterator";
const AUTOWIRE_LOCATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireLocator";

/// A `Tests\Fixtures` consumer class: `__construct(#[$attribute(...$arguments)]
/// $type $param)`, with `$getter()` returning it.
fn consumer(
    short: &str,
    attribute: &str,
    arguments: PhpArray,
    type_: &str,
    getter: &str,
) -> ClassMetadata {
    let class = fixture(short);
    let constructed = class.clone();
    let getter_name = getter.to_owned();
    let mut parameter = ParameterMetadata::new("param", Some(type_));
    parameter.attributes.push(AttributeMetadata {
        class: attribute.to_owned(),
        arguments,
    });
    ClassMetadata::class(&class)
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![parameter]))
        .with_method(MethodMetadata::public(getter))
        .with_constructor(move |arguments| {
            let param = arguments.get(&0.into()).cloned().unwrap_or_default();
            Ok(ServiceObject::new(&constructed)
                .method(&getter_name, move |_, _| Ok(param.clone()))
                .into_value())
        })
}

/// `BarTagClass` and `FooTagClass` (registered by class name, tagged
/// `foo_bar` with `$bar_tag` and `$foo_tag`) and the autowired `$consumer`,
/// compiled and shared.
fn consumer_container(
    consumer_class: ClassMetadata,
    bar_tag: PhpArray,
    foo_tag: PhpArray,
) -> Arc<Mutex<ContainerBuilder>> {
    let consumer_name = consumer_class.name.clone();
    let mut registry = tag_registry();
    registry.add_class(consumer_class);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register(&fixture("BarTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", bar_tag);
    container
        .register(&fixture("FooTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", foo_tag);
    container
        .register(&consumer_name, None)
        .unwrap()
        .set_autowired(true)
        .set_public(true);
    compiled_shared(container)
}

/// The tagged iterator of a `TaggedIteratorConsumer*` built with
/// `#[AutowireIterator('foo_bar', ...$arguments)]`.
fn iterator_consumer(
    short: &str,
    arguments: &PhpArray,
    bar_tag: PhpArray,
    foo_tag: PhpArray,
) -> (Arc<Mutex<ContainerBuilder>>, Vec<(Value, Value)>) {
    let mut all = php_array![0 => "foo_bar"];
    for (k, v) in arguments.iter() {
        all.insert(k.clone(), v.clone());
    }
    let container = consumer_container(
        consumer(short, AUTOWIRE_ITERATOR, all, "iterable", "getParam"),
        bar_tag,
        foo_tag,
    );
    let s = shared_get(&container, &fixture(short));
    let param = iterated(&s);
    (container, param)
}

/// The locator of a `TaggedLocatorConsumer*` built with
/// `#[AutowireLocator('foo_bar', ...$arguments)]`.
fn locator_consumer(
    short: &str,
    arguments: &PhpArray,
    bar_tag: PhpArray,
    foo_tag: PhpArray,
) -> (Arc<Mutex<ContainerBuilder>>, Value) {
    let mut all = php_array![0 => "foo_bar"];
    for (k, v) in arguments.iter() {
        all.insert(k.clone(), v.clone());
    }
    let container = consumer_container(
        consumer(
            short,
            AUTOWIRE_LOCATOR,
            all,
            "Psr\\Container\\ContainerInterface",
            "getLocator",
        ),
        bar_tag,
        foo_tag,
    );
    let s = shared_get(&container, &fixture(short));
    let locator = call_method(&s, "getLocator", &[]).unwrap();
    (container, locator)
}

/// `$locator->get($id)`.
fn locator_get(locator: &Value, id: &str) -> Value {
    call_method(locator, "get", &[Value::from(id)]).unwrap()
}

/// `array_keys($factories)` of a locator (the order of its provided
/// services).
fn factory_ids(locator: &Value) -> Vec<String> {
    let provided = call_method(locator, "getProvidedServices", &[]).unwrap();
    provided.as_array().map_or_default(|a| {
        a.keys()
            .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
            .collect()
    })
}

/// The legacy `$defaultIndexMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedIteratorWithDefaultIndexMethodConfiguredViaAttribute() {
    let (container, param) = iterator_consumer(
        "TaggedIteratorConsumerWithDefaultIndexMethod",
        &php_array!["defaultIndexMethod" => "getDefaultFooName"],
        PhpArray::new(),
        PhpArray::new(),
    );
    assert_same_pairs(
        &[
            (
                Value::from("bar_tag_class"),
                shared_get(&container, &fixture("BarTagClass")),
            ),
            (
                Value::from("foo_tag_class"),
                shared_get(&container, &fixture("FooTagClass")),
            ),
        ],
        &param,
    );
}

/// The legacy `$defaultPriorityMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedIteratorWithDefaultPriorityMethodConfiguredViaAttribute() {
    let (container, param) = iterator_consumer(
        "TaggedIteratorConsumerWithDefaultPriorityMethod",
        &php_array!["defaultPriorityMethod" => "getPriority"],
        PhpArray::new(),
        PhpArray::new(),
    );
    assert_same_pairs(
        &[
            (
                Value::Int(0),
                shared_get(&container, &fixture("FooTagClass")),
            ),
            (
                Value::Int(1),
                shared_get(&container, &fixture("BarTagClass")),
            ),
        ],
        &param,
    );
}

/// The legacy default methods (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedIteratorWithDefaultIndexMethodAndWithDefaultPriorityMethodConfiguredViaAttribute() {
    let (container, param) = iterator_consumer(
        "TaggedIteratorConsumerWithDefaultIndexMethodAndWithDefaultPriorityMethod",
        &php_array![
            "defaultIndexMethod" => "getDefaultFooName",
            "defaultPriorityMethod" => "getPriority",
        ],
        PhpArray::new(),
        PhpArray::new(),
    );
    assert_same_pairs(
        &[
            (
                Value::from("foo_tag_class"),
                shared_get(&container, &fixture("FooTagClass")),
            ),
            (
                Value::from("bar_tag_class"),
                shared_get(&container, &fixture("BarTagClass")),
            ),
        ],
        &param,
    );
}

#[test]
fn testTaggedServiceWithIndexAttributeAndDefaultMethodConfiguredViaAttribute() {
    let (container, param) = iterator_consumer(
        "TaggedIteratorConsumer",
        &php_array!["indexAttribute" => "foo"],
        php_array!["foo" => "bar_tab_class_with_defaultmethod"],
        php_array!["foo" => "foo"],
    );
    assert_same_pairs(
        &[
            (
                Value::from("bar_tab_class_with_defaultmethod"),
                shared_get(&container, &fixture("BarTagClass")),
            ),
            (
                Value::from("foo"),
                shared_get(&container, &fixture("FooTagClass")),
            ),
        ],
        &param,
    );
}

#[test]
fn testTaggedLocatorConfiguredViaAttribute() {
    let (container, locator) = locator_consumer(
        "TaggedLocatorConsumer",
        &php_array!["indexAttribute" => "foo"],
        php_array!["foo" => "bar_tab_class_with_defaultmethod"],
        php_array!["foo" => "foo"],
    );
    assert!(
        shared_get(&container, &fixture("BarTagClass"))
            .identical(&locator_get(&locator, "bar_tab_class_with_defaultmethod"))
    );
    assert!(
        shared_get(&container, &fixture("FooTagClass")).identical(&locator_get(&locator, "foo"))
    );
}

#[test]
fn testTaggedLocatorConfiguredViaAttributeWithoutIndex() {
    let (container, locator) = locator_consumer(
        "TaggedLocatorConsumerWithoutIndex",
        &PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
    );
    let (bar, foo) = (fixture("BarTagClass"), fixture("FooTagClass"));
    assert!(shared_get(&container, &bar).identical(&locator_get(&locator, &bar)));
    assert!(shared_get(&container, &foo).identical(&locator_get(&locator, &foo)));
}

/// The legacy `$defaultIndexMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedLocatorWithDefaultIndexMethodConfiguredViaAttribute() {
    let (container, locator) = locator_consumer(
        "TaggedLocatorConsumerWithDefaultIndexMethod",
        &php_array!["defaultIndexMethod" => "getDefaultFooName"],
        PhpArray::new(),
        PhpArray::new(),
    );
    assert!(
        shared_get(&container, &fixture("BarTagClass"))
            .identical(&locator_get(&locator, "bar_tag_class"))
    );
    assert!(
        shared_get(&container, &fixture("FooTagClass"))
            .identical(&locator_get(&locator, "foo_tag_class"))
    );
}

/// The legacy `$defaultPriorityMethod` (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedLocatorWithDefaultPriorityMethodConfiguredViaAttribute() {
    let (_container, locator) = locator_consumer(
        "TaggedLocatorConsumerWithDefaultPriorityMethod",
        &php_array!["defaultPriorityMethod" => "getPriority"],
        PhpArray::new(),
        PhpArray::new(),
    );
    // We need to check priority of instances in the factories
    assert_eq!(
        vec![fixture("FooTagClass"), fixture("BarTagClass")],
        factory_ids(&locator)
    );
}

/// The legacy default methods (`#[IgnoreDeprecations]`).
#[test]
fn testTaggedLocatorWithDefaultIndexMethodAndWithDefaultPriorityMethodConfiguredViaAttribute() {
    let (container, locator) = locator_consumer(
        "TaggedLocatorConsumerWithDefaultIndexMethodAndWithDefaultPriorityMethod",
        &php_array![
            "defaultIndexMethod" => "getDefaultFooName",
            "defaultPriorityMethod" => "getPriority",
        ],
        PhpArray::new(),
        PhpArray::new(),
    );
    // We need to check priority of instances in the factories
    assert_eq!(
        vec!["foo_tag_class", "bar_tag_class"],
        factory_ids(&locator)
    );
    assert!(
        shared_get(&container, &fixture("BarTagClass"))
            .identical(&locator_get(&locator, "bar_tag_class"))
    );
    assert!(
        shared_get(&container, &fixture("FooTagClass"))
            .identical(&locator_get(&locator, "foo_tag_class"))
    );
}

const AUTOWIRE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire";
const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";

/// `new $class(...$arguments)` of an attribute class.
fn attribute(class: &str, arguments: PhpArray) -> Value {
    new_instance(&AttributeMetadata {
        class: class.to_owned(),
        arguments,
    })
    .unwrap()
}

/// `new SubscribedService(type: $type, attributes: $attribute)`.
fn subscribed_service(type_: &str, attribute: Value) -> Value {
    keyed_subscribed_service(None, type_, attribute)
}

/// `new SubscribedService($key, $type, attributes: $attribute)`.
fn keyed_subscribed_service(key: Option<&str>, type_: &str, attribute: Value) -> Value {
    ServiceObject::new(SUBSCRIBED_SERVICE)
        .with_property("key", key.map_or(Value::Null, Value::from))
        .with_property("type", Value::from(type_))
        .with_property("nullable", Value::Bool(false))
        .with_property("attributes", Value::Array(php_array![0 => attribute]))
        .into_value()
}

/// A `Tests\Fixtures` class whose constructor promotes each
/// `#[$attribute] $type $name` parameter to a public property.
fn property_consumer(
    short: &str,
    parameters: Vec<(&str, &str, AttributeMetadata)>,
) -> ClassMetadata {
    let class = fixture(short);
    let constructed = class.clone();
    let names: Vec<String> = parameters.iter().map(|(n, ..)| (*n).to_owned()).collect();
    let parameters = parameters
        .into_iter()
        .map(|(name, type_, attribute)| {
            let mut parameter = ParameterMetadata::new(name, Some(type_));
            parameter.attributes.push(attribute);
            parameter
        })
        .collect();
    ClassMetadata::class(&class)
        .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
        .with_constructor(move |arguments| {
            let mut object = ServiceObject::new(&constructed);
            for (i, name) in (0_i64..).zip(&names) {
                let value = arguments.get(&i.into()).cloned().unwrap_or_default();
                object = object.with_property(name, value);
            }
            Ok(object.into_value())
        })
}

/// `BarTagClass` and `FooTagClass` (public, tagged `foo_bar` with
/// `$bar_tag` and `$foo_tag` when given) and the autowired `$consumer`,
/// compiled and shared.
fn property_consumer_container(
    consumer_class: ClassMetadata,
    parameters: &[(&str, &str)],
    tags: Option<(PhpArray, PhpArray)>,
) -> Arc<Mutex<ContainerBuilder>> {
    let consumer_name = consumer_class.name.clone();
    let mut registry = tag_registry();
    registry.add_class(consumer_class);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    for (name, value) in parameters {
        container.set_parameter(name, *value).unwrap();
    }
    let (bar_tag, foo_tag) = tags.unzip();
    let bar_class = container.register(&fixture("BarTagClass"), None).unwrap();
    bar_class.set_public(true);
    if let Some(tag) = bar_tag {
        bar_class.add_tag("foo_bar", tag);
    }
    let foo_class = container.register(&fixture("FooTagClass"), None).unwrap();
    foo_class.set_public(true);
    if let Some(tag) = foo_tag {
        foo_class.add_tag("foo_bar", tag);
    }
    container
        .register(&consumer_name, None)
        .unwrap()
        .set_autowired(true)
        .set_public(true);
    compiled_shared(container)
}

#[test]
fn testLocatorConfiguredViaAttribute() {
    let parameter = attribute(AUTOWIRE, php_array![0 => "%some.parameter%"]);
    let services = php_array![
        0 => fixture("BarTagClass"),
        "with_key" => fixture("FooTagClass"),
        "nullable" => "?invalid",
        "subscribed" => subscribed_service("string", parameter.clone()),
        "subscribed1" => parameter,
    ];
    let consumer_class = property_consumer(
        "AutowireLocatorConsumer",
        vec![(
            "locator",
            CONTAINER_INTERFACE,
            AttributeMetadata {
                class: AUTOWIRE_LOCATOR.to_owned(),
                arguments: php_array![0 => services],
            },
        )],
    );
    let container = property_consumer_container(consumer_class, &[("some.parameter", "foo")], None);

    let s = shared_get(&container, &fixture("AutowireLocatorConsumer"));
    let locator = property(&s, "locator");

    assert!(
        shared_get(&container, &fixture("BarTagClass"))
            .identical(&locator_get(&locator, &fixture("BarTagClass")))
    );
    assert!(
        shared_get(&container, &fixture("FooTagClass"))
            .identical(&locator_get(&locator, "with_key"))
    );
    assert!(
        !call_method(&locator, "has", &[Value::from("nullable")])
            .unwrap()
            .is_truthy()
    );
    assert!(Value::from("foo").identical(&locator_get(&locator, "subscribed")));
    assert!(Value::from("foo").identical(&locator_get(&locator, "subscribed1")));
}

#[test]
fn testNestedLocatorConfiguredViaAttribute() {
    let services = php_array![
        "nested_locator" => subscribed_service(
            CONTAINER_INTERFACE,
            attribute(AUTOWIRE_LOCATOR, php_array![0 => "foo_bar", "indexAttribute" => "key"]),
        ),
        "nested_iterator" => subscribed_service(
            "iterable",
            attribute(AUTOWIRE_ITERATOR, php_array![0 => "foo_bar"]),
        ),
    ];
    let consumer_class = property_consumer(
        "NestedAutowireLocatorConsumer",
        vec![(
            "locator",
            CONTAINER_INTERFACE,
            AttributeMetadata {
                class: AUTOWIRE_LOCATOR.to_owned(),
                arguments: php_array![0 => services],
            },
        )],
    );
    let container = property_consumer_container(
        consumer_class,
        &[],
        Some((php_array!["key" => "bar"], php_array!["key" => "foo"])),
    );

    let s = shared_get(&container, &fixture("NestedAutowireLocatorConsumer"));
    let locator = property(&s, "locator");

    let nested_locator = locator_get(&locator, "nested_locator");
    assert_eq!(vec!["bar", "foo"], factory_ids(&nested_locator));
    assert!(
        shared_get(&container, &fixture("BarTagClass"))
            .identical(&locator_get(&nested_locator, "bar"))
    );
    assert!(
        shared_get(&container, &fixture("FooTagClass"))
            .identical(&locator_get(&nested_locator, "foo"))
    );

    let nested_iterator = locator_get(&locator, "nested_iterator");
    let generator = downcast::<RewindableGenerator>(&nested_iterator).unwrap();
    let items: Vec<(Value, Value)> = generator.get_iterator().map(Result::unwrap).collect();
    assert_same_pairs(
        &[
            (
                Value::Int(0),
                shared_get(&container, &fixture("BarTagClass")),
            ),
            (
                Value::Int(1),
                shared_get(&container, &fixture("FooTagClass")),
            ),
        ],
        &items,
    );
}

#[test]
fn testTaggedIteratorAndLocatorWithExclude() {
    let interface = fixture("AutoconfiguredInterface2");
    let consumer_name = fixture("TaggedConsumerWithExclude");
    let mut registry = tag_registry();
    registry.add_class(ClassMetadata::interface(&interface));
    for short in ["AutoconfiguredService1", "AutoconfiguredService2"] {
        registry.add_class(
            ClassMetadata::class(&fixture(short)).with_interfaces(&[interface.as_str()]),
        );
    }
    let tagged = |attribute: &str| AttributeMetadata {
        class: attribute.to_owned(),
        arguments: php_array![0 => interface.as_str(), "exclude" => consumer_name.as_str()],
    };
    registry.add_class(
        property_consumer(
            "TaggedConsumerWithExclude",
            vec![
                ("items", "iterable", tagged(AUTOWIRE_ITERATOR)),
                ("locator", CONTAINER_INTERFACE, tagged(AUTOWIRE_LOCATOR)),
            ],
        )
        .with_interfaces(&[interface.as_str()]),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    for short in ["AutoconfiguredService1", "AutoconfiguredService2"] {
        container
            .register(&fixture(short), None)
            .unwrap()
            .add_tag(&interface, PhpArray::new())
            .set_public(true);
    }
    container
        .register(&consumer_name, None)
        .unwrap()
        .add_tag(&interface, PhpArray::new())
        .set_autoconfigured(true)
        .set_autowired(true)
        .set_public(true);
    let container = compiled_shared(container);

    for short in [
        "AutoconfiguredService1",
        "AutoconfiguredService2",
        "TaggedConsumerWithExclude",
    ] {
        let definition = container
            .lock()
            .unwrap()
            .get_definition(&fixture(short))
            .unwrap();
        assert!(definition.has_tag(&interface));
    }

    let s = shared_get(&container, &consumer_name);

    let items = property(&s, "items");
    let generator = downcast::<RewindableGenerator>(&items).unwrap();
    let items: Vec<(Value, Value)> = generator.get_iterator().map(Result::unwrap).collect();
    assert_eq!(2, items.len());
    assert!(instance_of(&items[0].1, &fixture("AutoconfiguredService1")));
    assert!(instance_of(&items[1].1, &fixture("AutoconfiguredService2")));

    let locator = property(&s, "locator");
    let has = |id: &str| {
        call_method(&locator, "has", &[Value::from(id)])
            .unwrap()
            .is_truthy()
    };
    assert!(has(&fixture("AutoconfiguredService1")));
    assert!(has(&fixture("AutoconfiguredService2")));
    assert!(!has(&consumer_name));
}

#[test]
fn testCanDecorateServiceLocator() {
    let decorated_service_locator = format!("{NS}DecoratedServiceLocator");
    let mut container = ContainerBuilder::new();
    container.set_class_registry(decorated_service_locator_classes());

    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container
        .register(SERVICE_LOCATOR_CLASS, None)
        .unwrap()
        .add_tag("container.service_locator", PhpArray::new())
        .set_arguments(PhpArray::list([Value::Array(PhpArray::list([
            Reference::new("foo").into(),
        ]))]));
    container
        .register(&decorated_service_locator, None)
        .unwrap()
        .set_decorated_service(
            Some(SERVICE_LOCATOR_CLASS),
            None,
            0,
            InvalidBehavior::Exception,
        )
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Reference::new(format!(
            "{decorated_service_locator}.inner"
        ))
        .into()]));

    let container = compiled_shared(container);

    let decorator = shared_get(&container, &decorated_service_locator);
    assert!(instance_of(&decorator, &decorated_service_locator));
    let foo = shared_get(&container, "foo");
    assert!(foo.identical(&call_method(&decorator, "get", &[Value::from("foo")]).unwrap()));
}

const SERVICE_SUBSCRIBER: &str = "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

/// `ServiceSubscriberStub` (`__construct(ContainerInterface $container)`,
/// empty `getSubscribedServices()`) and `DecoratedServiceSubscriber`
/// (`public $inner`), with `ServiceLocator`.
fn decorated_subscriber_container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    registry
        .add_class(ClassMetadata::interface(CONTAINER_INTERFACE))
        .add_class(ClassMetadata::interface(SERVICE_SUBSCRIBER));
    let stub = format!("{NS}ServiceSubscriberStub");
    let constructed = stub.clone();
    registry.add_class(
        ClassMetadata::class(&stub)
            .with_interfaces(&[SERVICE_SUBSCRIBER])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("container", Some(CONTAINER_INTERFACE)),
            ]))
            .with_method(
                static_method("getSubscribedServices", Value::Array(PhpArray::new()))
                    .with_return_type("array"),
            )
            .with_constructor(move |arguments| {
                let container = arguments.get(&0.into()).cloned().unwrap_or_default();
                Ok(ServiceObject::new(&constructed)
                    .with_property("container", container)
                    .into_value())
            }),
    );
    let decorated = format!("{NS}DecoratedServiceSubscriber");
    let constructed = decorated.clone();
    registry.add_class(ClassMetadata::class(&decorated).with_constructor(move |_| {
        Ok(ServiceObject::new(&constructed)
            .with_property("inner", Value::Null)
            .into_value())
    }));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// The checks of the two `testCanDecorateServiceSubscriber*` tests.
fn assert_decorated_subscriber(mut container: ContainerBuilder) {
    let stub = format!("{NS}ServiceSubscriberStub");
    let decorated = format!("{NS}DecoratedServiceSubscriber");
    container
        .register(&decorated, None)
        .unwrap()
        .set_property("inner", Reference::new(format!("{decorated}.inner")))
        .set_decorated_service(Some(&stub), None, 0, InvalidBehavior::Exception)
        .unwrap();

    let container = compiled_shared(container);

    let service = shared_get(&container, &stub);
    assert!(instance_of(&service, &decorated));
    let inner = property(&service, "inner");
    assert!(instance_of(&inner, &stub));
    assert!(instance_of(
        &property(&inner, "container"),
        SERVICE_LOCATOR_CLASS
    ));
}

#[test]
fn testCanDecorateServiceSubscriberReplacingArgument() {
    let mut container = decorated_subscriber_container();
    container
        .register(&format!("{NS}ServiceSubscriberStub"), None)
        .unwrap()
        .set_arguments(PhpArray::list([Reference::new(CONTAINER_INTERFACE).into()]))
        .add_tag("container.service_subscriber", PhpArray::new())
        .set_public(true);
    assert_decorated_subscriber(container);
}

#[test]
fn testCanDecorateServiceSubscriberUsingBinding() {
    let mut container = decorated_subscriber_container();
    container
        .register(&format!("{NS}ServiceSubscriberStub"), None)
        .unwrap()
        .add_tag("container.service_subscriber", PhpArray::new())
        .set_public(true);
    assert_decorated_subscriber(container);
}

const REQUIRED: &str = "Symfony\\Contracts\\Service\\Attribute\\Required";

/// `TaggedLocatorConsumerWithServiceSubscriber`:
/// `__construct(#[AutowireLocator('foo_bar', indexAttribute: 'key')]
/// ContainerInterface $locator)`, `getLocator()`, `getContainer()`, the
/// `#[Required]` `setContainer()` and `getSubscribedServices()` giving
/// `['subscribed_service']`.
fn locator_consumer_with_service_subscriber() -> ClassMetadata {
    let class = fixture("TaggedLocatorConsumerWithServiceSubscriber");
    let constructed = class.clone();
    let mut locator = ParameterMetadata::new("locator", Some(CONTAINER_INTERFACE));
    locator.attributes.push(AttributeMetadata {
        class: AUTOWIRE_LOCATOR.to_owned(),
        arguments: php_array![0 => "foo_bar", "indexAttribute" => "key"],
    });
    let mut set_container = MethodMetadata::public("setContainer")
        .with_parameters(vec![ParameterMetadata::new(
            "container",
            Some(CONTAINER_INTERFACE),
        )])
        .with_return_type("void");
    set_container.attributes.push(AttributeMetadata {
        class: REQUIRED.to_owned(),
        arguments: PhpArray::new(),
    });
    ClassMetadata::class(&class)
        .with_interfaces(&[SERVICE_SUBSCRIBER])
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![locator]))
        .with_method(MethodMetadata::public("getLocator").with_return_type(CONTAINER_INTERFACE))
        .with_method(
            MethodMetadata::public("getContainer")
                .with_return_type(&format!("?{CONTAINER_INTERFACE}")),
        )
        .with_method(set_container)
        .with_method(
            static_method(
                "getSubscribedServices",
                Value::Array(php_array![0 => "subscribed_service"]),
            )
            .with_return_type("array"),
        )
        .with_constructor(move |arguments| {
            let locator = arguments.get(&0.into()).cloned().unwrap_or_default();
            Ok(ServiceObject::new(&constructed)
                .with_property("locator", locator)
                .with_property("container", Value::Null)
                .method("getLocator", |s, _| {
                    Ok(s.property("locator").unwrap_or_default())
                })
                .method("getContainer", |s, _| {
                    Ok(s.property("container").unwrap_or_default())
                })
                .method("setContainer", |s, args| {
                    s.set_property("container", args.first().cloned().unwrap_or_default());
                    Ok(Value::Null)
                })
                .into_value())
        })
}

/// `FooTagClass` (tagged `foo_bar` with `key: tagged_service`),
/// `TaggedLocatorConsumerWithServiceSubscriber` (`$locator` bound to
/// `service_container`, a `container.service_subscriber`) and
/// `subscribed_service`, compiled and shared.
fn subscriber_with_bindings_container(autowired: bool) -> Arc<Mutex<ContainerBuilder>> {
    let mut registry = tag_registry();
    registry
        .add_class(ClassMetadata::interface(CONTAINER_INTERFACE))
        .add_class(ClassMetadata::interface(SERVICE_SUBSCRIBER))
        .add_class(ClassMetadata::class("stdClass"))
        .add_class(locator_consumer_with_service_subscriber());
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register(&fixture("FooTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["key" => "tagged_service"]);
    container
        .register(&fixture("TaggedLocatorConsumerWithServiceSubscriber"), None)
        .unwrap()
        .set_bindings(&php_array![
            "$locator" => BoundArgument::new(
                Reference::new("service_container").into(),
                false,
                0,
                None,
            )
            .to_value(),
        ])
        .set_public(true)
        .set_autowired(autowired)
        .add_tag("container.service_subscriber", PhpArray::new());
    container
        .register("subscribed_service", Some("stdClass"))
        .unwrap()
        .set_public(true);
    compiled_shared(container)
}

#[test]
fn testAutowireAttributeHasPriorityOverBindings() {
    let container = subscriber_with_bindings_container(true);

    let s = shared_get(
        &container,
        &fixture("TaggedLocatorConsumerWithServiceSubscriber"),
    );

    let subscriber_locator = call_method(&s, "getContainer", &[]).unwrap();
    assert!(instance_of(&subscriber_locator, CONTAINER_INTERFACE));
    assert!(
        call_method(
            &subscriber_locator,
            "has",
            &[Value::from("subscribed_service")]
        )
        .unwrap()
        .is_truthy()
    );
    let tagged_locator = call_method(&s, "getLocator", &[]).unwrap();
    assert!(!subscriber_locator.identical(&tagged_locator));
    assert!(instance_of(&tagged_locator, CONTAINER_INTERFACE));
    assert!(
        call_method(&tagged_locator, "has", &[Value::from("tagged_service")])
            .unwrap()
            .is_truthy()
    );
}

#[test]
fn testBindingsWithAutowireAttributeAndAutowireFalse() {
    let container = subscriber_with_bindings_container(false);

    let s = shared_get(
        &container,
        &fixture("TaggedLocatorConsumerWithServiceSubscriber"),
    );

    assert!(call_method(&s, "getContainer", &[]).unwrap().is_null());
    let tagged_locator = call_method(&s, "getLocator", &[]).unwrap();
    assert!(instance_of(&tagged_locator, CONTAINER_INTERFACE));
    assert!(shared_get(&container, "service_container").identical(&tagged_locator));
}

#[test]
fn testSubscribedServiceWithAutowireLocatorAttribute() {
    let class = fixture("ServiceSubscriberWithAutowireLocator");
    let constructed = class.clone();
    let mut registry = tag_registry();
    registry
        .add_class(ClassMetadata::interface(CONTAINER_INTERFACE))
        .add_class(ClassMetadata::interface(SERVICE_SUBSCRIBER))
        .add_class(
            ClassMetadata::class(&class)
                .with_interfaces(&[SERVICE_SUBSCRIBER])
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    ParameterMetadata::new("container", Some(CONTAINER_INTERFACE)),
                ]))
                .with_method(
                    static_method(
                        "getSubscribedServices",
                        Value::Array(php_array![
                            0 => keyed_subscribed_service(
                                Some("nested_locator"),
                                CONTAINER_INTERFACE,
                                attribute(
                                    AUTOWIRE_LOCATOR,
                                    php_array![0 => "foo_bar", "indexAttribute" => "key"],
                                ),
                            ),
                        ]),
                    )
                    .with_return_type("array"),
                )
                .with_constructor(move |arguments| {
                    let container = arguments.get(&0.into()).cloned().unwrap_or_default();
                    Ok(ServiceObject::new(&constructed)
                        .with_property("container", container)
                        .into_value())
                }),
        );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register(&fixture("BarTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["key" => "bar"]);
    container
        .register(&fixture("FooTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["key" => "foo"]);
    container
        .register(&class, None)
        .unwrap()
        .set_autowired(true)
        .set_public(true)
        .add_tag("container.service_subscriber", PhpArray::new());
    let container = compiled_shared(container);

    let s = shared_get(&container, &class);

    let nested_locator = locator_get(&property(&s, "container"), "nested_locator");
    assert_eq!(vec!["bar", "foo"], factory_ids(&nested_locator));
    assert!(
        shared_get(&container, &fixture("BarTagClass"))
            .identical(&locator_get(&nested_locator, "bar"))
    );
    assert!(
        shared_get(&container, &fixture("FooTagClass"))
            .identical(&locator_get(&nested_locator, "foo"))
    );
}

/// `new TaggedLocatorConsumer($locator)`.
fn tagged_locator_consumer(locator: Value) -> Value {
    ServiceObject::new(fixture("TaggedLocatorConsumer"))
        .method("getLocator", move |_, _| Ok(locator.clone()))
        .into_value()
}

#[test]
fn testFactoryWithAutoconfiguredArgument() {
    let factory = fixture("TaggedLocatorConsumerFactory");
    let mut locator = ParameterMetadata::new("locator", Some(CONTAINER_INTERFACE));
    locator.attributes.push(AttributeMetadata {
        class: AUTOWIRE_LOCATOR.to_owned(),
        arguments: php_array![0 => "foo_bar", "indexAttribute" => "key"],
    });
    let constructed = factory.clone();
    let mut registry = tag_registry();
    registry
        .add_class(ClassMetadata::interface(CONTAINER_INTERFACE))
        .add_class(consumer(
            "TaggedLocatorConsumer",
            AUTOWIRE_LOCATOR,
            php_array![0 => "foo_bar", "indexAttribute" => "foo"],
            CONTAINER_INTERFACE,
            "getLocator",
        ))
        .add_class(
            ClassMetadata::class(&factory)
                .with_method(
                    MethodMetadata::public("__invoke")
                        .with_parameters(vec![locator])
                        .with_return_type(&fixture("TaggedLocatorConsumer")),
                )
                .with_constructor(move |_| {
                    Ok(ServiceObject::new(&constructed)
                        .method("__invoke", |_, args| {
                            Ok(tagged_locator_consumer(
                                args.first().cloned().unwrap_or_default(),
                            ))
                        })
                        .into_value())
                }),
        );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register(&fixture("FooTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["key" => "my_service"]);
    container.register(&factory, None).unwrap();
    container
        .register(&fixture("TaggedLocatorConsumer"), None)
        .unwrap()
        .set_public(true)
        .set_autowired(true)
        .set_factory(Reference::new(&factory));
    let container = compiled_shared(container);

    let s = shared_get(&container, &fixture("TaggedLocatorConsumer"));

    let locator = call_method(&s, "getLocator", &[]).unwrap();
    assert!(
        shared_get(&container, &fixture("FooTagClass"))
            .identical(&locator_get(&locator, "my_service"))
    );
}

#[test]
fn testNestedDefinitionWithAutoconfiguredConstructorArgument() {
    let consumer_consumer = fixture("TaggedLocatorConsumerConsumer");
    let constructed = consumer_consumer.clone();
    let mut registry = tag_registry();
    registry
        .add_class(ClassMetadata::interface(CONTAINER_INTERFACE))
        .add_class(consumer(
            "TaggedLocatorConsumer",
            AUTOWIRE_LOCATOR,
            php_array![0 => "foo_bar", "indexAttribute" => "foo"],
            CONTAINER_INTERFACE,
            "getLocator",
        ))
        .add_class(
            ClassMetadata::class(&consumer_consumer)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    ParameterMetadata::new(
                        "locatorConsumer",
                        Some(&fixture("TaggedLocatorConsumer")),
                    ),
                ]))
                .with_method(
                    MethodMetadata::public("getLocatorConsumer")
                        .with_return_type(&fixture("TaggedLocatorConsumer")),
                )
                .with_constructor(move |arguments| {
                    let consumer = arguments.get(&0.into()).cloned().unwrap_or_default();
                    Ok(ServiceObject::new(&constructed)
                        .method("getLocatorConsumer", move |_, _| Ok(consumer.clone()))
                        .into_value())
                }),
        );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register(&fixture("FooTagClass"), None)
        .unwrap()
        .set_public(true)
        .add_tag("foo_bar", php_array!["foo" => "foo"]);
    let nested = Definition::new(Some(&fixture("TaggedLocatorConsumer")), PhpArray::new());
    nested.set_autowired(true);
    container
        .register(&consumer_consumer, None)
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([nested.to_value()]));
    let container = compiled_shared(container);

    let s = shared_get(&container, &consumer_consumer);

    let locator_consumer = call_method(&s, "getLocatorConsumer", &[]).unwrap();
    let locator = call_method(&locator_consumer, "getLocator", &[]).unwrap();
    assert!(
        shared_get(&container, &fixture("FooTagClass")).identical(&locator_get(&locator, "foo"))
    );
}
