//! Tests/Compiler/IntegrationTest.php at symfony/dependency-injection
//! v8.2.3: tag attributes computed by a closure or a static method, the
//! tagged class map, and the services of `#[AsCallable]` methods. The
//! other tests of the file are in `integration_test.rs`; the ones that
//! dump the container are in `fixtures/php-dumper`. Names and assertions
//! are PHPUnit's.
//!
//! The fixture classes are class metadata. A static method that a class
//! inherits and that calls `static::...` is declared on that class with
//! its result; `Loaders::$instantiations` and `Exporters::$instantiations`
//! are counters of the test.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/IntegrationTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::RewindableGenerator;
use php2rs_rustfony_dependency_injection::attribute::{
    AUTOCONFIGURE_RESOURCE_TAG, AUTOCONFIGURE_TAG, AUTOWIRE, AUTOWIRE_CALLABLE, AUTOWIRE_CLASS_MAP,
    AUTOWIRE_ITERATOR, AUTOWIRE_LOCATOR, AUTOWIRE_METHOD_OF,
};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata, Visibility,
};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, RegisterAutoconfigureAttributesPass, ResolveInstanceofConditionalsPass,
};
use php2rs_rustfony_dependency_injection::loader::YamlFileLoader;
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::service_object::call_method;
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Reference, Result,
    ServiceObject, service_locator,
};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;

const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";
const AS_CALLABLE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AsCallable";
const TARGET: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Target";
const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";

fn f(short: &str) -> String {
    format!("{NS}{short}")
}

/// A class of the `RegisterCallableServicesPass` fixtures.
fn c(short: &str) -> String {
    format!("{NS}RegisterCallableServicesPass\\{short}")
}

fn attribute(class: &str, arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_owned(),
        arguments,
    }
}

fn php_error(message: String) -> Error {
    Error::new(ErrorKind::Other("Error".to_owned()), message)
}

fn static_method(name: &str) -> MethodMetadata {
    MethodMetadata::public(name).with_static(true)
}

fn abstract_method(mut method: MethodMetadata) -> MethodMetadata {
    method.is_abstract = true;
    method
}

/// A static method that ends with `$message`, an `\Error`.
fn failing(name: &str, message: String) -> MethodMetadata {
    static_method(name).with_implementation(move |_| Err(php_error(message.clone())))
}

fn private_constructor(class: ClassMetadata) -> ClassMetadata {
    class.with_method(MethodMetadata::public("__construct").with_visibility(Visibility::Private))
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// The classes with a static `getTagAttributes()`: `prefix` is empty for
/// the `app.handler` tag, "Resource" for the `foo_bar` resource tag.
fn add_callable_classes(r: &mut ClassRegistry, prefix: &str, attribute_class: &str) {
    let (tag, key) = if prefix.is_empty() {
        ("app.handler", "key")
    } else {
        ("foo_bar", "foo")
    };
    let name = |short: &str| f(&format!("{short}{prefix}TaggedWithCallable"));
    let interface = f(&format!("{prefix}TaggedWithCallableInterface"));
    let returns = |value: &str| {
        static_method("getTagAttributes").with_returns(Value::Array(php_array![key => value]))
    };

    let mut declaration = ClassMetadata::interface(&interface)
        .with_method(abstract_method(static_method("getTagAttributes")));
    declaration.attributes = vec![attribute(
        attribute_class,
        php_array![
            0 => tag,
            "attributes" => php_array![interface.as_str(), "getTagAttributes"],
        ],
    )];
    r.add_class(declaration);
    let implements = |class: &str| ClassMetadata::class(class).with_interfaces(&[&interface]);

    for (short, value) in [("Foo", "foo"), ("Bar", "bar"), ("Enum", "enum")] {
        r.add_class(implements(&name(short)).with_method(returns(value)));
    }
    r.add_class(private_constructor(
        implements(&name("PrivateConstructor")).with_method(returns("private")),
    ));

    let delegating = name("AbstractDelegating");
    let getter = if prefix.is_empty() {
        "getKey"
    } else {
        "getFoo"
    };
    r.add_class(
        implements(&delegating)
            .with_abstract(true)
            .with_method(failing(
                "getTagAttributes",
                format!("Cannot call abstract method {delegating}::{getter}()"),
            ))
            .with_method(abstract_method(static_method(getter))),
    );
    r.add_class(
        ClassMetadata::class(&name("Child"))
            .with_parent(&delegating)
            .with_method(returns("child"))
            .with_method(static_method(getter).with_returns(Value::from("child"))),
    );

    let constant = name("AbstractConstant");
    r.add_class(
        implements(&constant)
            .with_abstract(true)
            .with_method(failing(
                "getTagAttributes",
                format!("Undefined constant {constant}::KEY"),
            )),
    );
    r.add_class(
        implements(&name("Abstract"))
            .with_abstract(true)
            .with_method(returns("abstract")),
    );
}

/// `static function (string $class): array { return [$key => $class::getKey()]; }`.
fn key_closure(key: &'static str) -> Value {
    Closure::object(move |arguments: &[Value]| {
        let class = text(&arguments[0]);
        let value = ["Foo", "Bar", "PrivateConstructor"]
            .into_iter()
            .zip(["foo", "bar", "private"])
            .find(|(short, _)| class.starts_with(&f(short)));
        match value {
            Some((_, value)) => Ok(Value::Array(php_array![key => value])),
            None => Err(php_error(format!("{class}::getKey() must not be called"))),
        }
    })
}

/// The classes whose interface has a closure as tag attributes.
fn add_closure_classes(r: &mut ClassRegistry) {
    for (prefix, attribute_class, tag, key) in [
        ("", AUTOCONFIGURE_TAG, "app.handler", "key"),
        ("Resource", AUTOCONFIGURE_RESOURCE_TAG, "foo_bar", "foo"),
    ] {
        let interface = f(&format!("{prefix}TaggedWithClosureInterface"));
        let mut declaration = ClassMetadata::interface(&interface)
            .with_method(abstract_method(static_method("getKey")));
        declaration.attributes = vec![attribute(
            attribute_class,
            php_array![0 => tag, "attributes" => key_closure(key)],
        )];
        r.add_class(declaration);
        for (short, value) in [("Foo", "foo"), ("Bar", "bar"), ("Abstract", "abstract")] {
            r.add_class(
                ClassMetadata::class(&f(&format!("{short}{prefix}TaggedWithClosure")))
                    .with_interfaces(&[&interface])
                    .with_abstract(short == "Abstract")
                    .with_method(static_method("getKey").with_returns(Value::from(value))),
            );
        }
        r.add_class(private_constructor(
            ClassMetadata::class(&f(&format!("PrivateConstructor{prefix}TaggedWithClosure")))
                .with_interfaces(&[&interface])
                .with_method(static_method("getKey").with_returns(Value::from("private"))),
        ));
    }

    let interface = f("ResourceTaggedWithClosureMarkerInterface");
    let mut marker = ClassMetadata::interface(&interface);
    marker.attributes = vec![attribute(
        AUTOCONFIGURE_RESOURCE_TAG,
        php_array![
            0 => "foo_bar",
            "attributes" => Closure::object(|arguments: &[Value]| {
                Ok(Value::Array(php_array!["class" => arguments[0].clone()]))
            }),
        ],
    )];
    r.add_class(marker);
    r.add_class(
        ClassMetadata::class(&f("FooResourceTaggedWithClosureMarker"))
            .with_interfaces(&[&interface]),
    );
}

/// A class with `__construct(...$parameters)`, whose instances keep the
/// arguments as their properties and give the first one from `$getter()`.
fn consumer(class: &str, getter: &str, parameters: Vec<ParameterMetadata>) -> ClassMetadata {
    let constructed = class.to_owned();
    let getter_name = getter.to_owned();
    let names: Vec<String> = parameters.iter().map(|p| p.name.clone()).collect();
    ClassMetadata::class(class)
        .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
        .with_method(MethodMetadata::public(getter))
        .with_constructor(move |arguments| {
            let mut object = ServiceObject::new(&constructed);
            for (name, value) in names.iter().zip(arguments.values()) {
                object = object.with_property(name, value.clone());
            }
            let first = arguments.values().next().cloned().unwrap_or_default();
            Ok(object
                .method(&getter_name, move |_, _| Ok(first.clone()))
                .into_value())
        })
}

fn parameter(name: &str, type_: &str, attributes: Vec<AttributeMetadata>) -> ParameterMetadata {
    let mut parameter = ParameterMetadata::new(name, Some(type_));
    parameter.attributes = attributes;
    parameter
}

fn as_callable(mut method: MethodMetadata, arguments: PhpArray) -> MethodMetadata {
    method.attributes.push(attribute(AS_CALLABLE, arguments));
    method
}

fn int(arguments: &[Value]) -> i64 {
    match arguments {
        [Value::Int(value)] => *value,
        other => panic!("one int, not {other:?}"),
    }
}

/// `Loaders`, and the classes that use its methods.
fn add_loaders(r: &mut ClassRegistry, instantiations: &Arc<AtomicUsize>) {
    let int_parameter = || vec![ParameterMetadata::new("age", Some("int"))];
    let loads = |name: &str| {
        MethodMetadata::public(name)
            .with_parameters(int_parameter())
            .with_return_type("bool")
    };
    let tag = |key: &str| php_array!["app.loader" => php_array!["key" => key]];
    let count = Arc::clone(instantiations);
    r.add_class(
        ClassMetadata::class(&c("Loaders"))
            .with_method(MethodMetadata::public("__construct"))
            .with_method(as_callable(
                loads("loadAdults"),
                php_array!["tags" => php_array![tag("adult")]],
            ))
            .with_method(as_callable(
                loads("loadMinors"),
                php_array!["tags" => php_array![tag("minor"), tag("young")]],
            ))
            .with_constructor(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(ServiceObject::new(c("Loaders"))
                    .method("loadAdults", |_, a| Ok(Value::Bool(int(a) >= 18)))
                    .method("loadMinors", |_, a| Ok(Value::Bool(int(a) < 18)))
                    .into_value())
            }),
    );
    r.add_class(
        ClassMetadata::class(&c("DecoratingLoaders"))
            .with_method(
                MethodMetadata::public("__construct")
                    .with_parameters(vec![ParameterMetadata::new("inner", Some(&c("Loaders")))]),
            )
            .with_method(loads("loadAdults"))
            .with_method(loads("loadMinors"))
            .with_constructor(|arguments| {
                let inner = arguments.values().next().cloned().unwrap_or_default();
                let minors = inner.clone();
                Ok(ServiceObject::new(c("DecoratingLoaders"))
                    .method("loadAdults", move |_, a| {
                        let adult = call_method(&inner, "loadAdults", a)?;
                        Ok(Value::Bool(!adult.is_truthy()))
                    })
                    .method("loadMinors", move |_, a| {
                        call_method(&minors, "loadMinors", a)
                    })
                    .into_value())
            }),
    );
    r.add_class(
        ClassMetadata::class(&c("IncompleteDecorator")).with_method(
            MethodMetadata::public("__construct")
                .with_parameters(vec![ParameterMetadata::new("inner", Some(&c("Loaders")))]),
        ),
    );
    r.add_class(consumer(
        &c("ClosureConsumer"),
        "getLoadAdults",
        vec![parameter(
            "loadAdults",
            "Closure",
            vec![attribute(
                AUTOWIRE,
                php_array!["service" => "app.loaders::loadAdults"],
            )],
        )],
    ));
    r.add_class(consumer(
        &c("IteratorConsumer"),
        "getLoaders",
        vec![parameter(
            "loaders",
            "iterable",
            vec![attribute(AUTOWIRE_ITERATOR, php_array!["app.loader"])],
        )],
    ));
    r.add_class(consumer(
        &c("LocatorConsumer"),
        "getLoaders",
        vec![parameter(
            "loaders",
            CONTAINER_INTERFACE,
            vec![attribute(
                AUTOWIRE_LOCATOR,
                php_array![0 => "app.loader", "indexAttribute" => "key"],
            )],
        )],
    ));
}

/// `'$format:'.\count($rows)`.
fn export(format: &str, rows: Option<&Value>) -> Value {
    let rows = rows.and_then(Value::as_array).map_or(0, PhpArray::len);
    Value::from(format!("{format}:{rows}"))
}

/// `Exporters`, `PdfExporter` and `ExporterConsumer`.
fn add_exporters(r: &mut ClassRegistry, instantiations: &Arc<AtomicUsize>) {
    let interface = c("ExporterInterface");
    let exports = |name: &str| {
        MethodMetadata::public(name)
            .with_parameters(vec![ParameterMetadata::new("rows", Some("array"))])
            .with_return_type("string")
    };
    let tags =
        |format: &str| php_array![php_array!["app.exporter" => php_array!["format" => format]]];
    r.add_class(
        ClassMetadata::interface(&interface).with_method(abstract_method(exports("export"))),
    );
    let count = Arc::clone(instantiations);
    r.add_class(
        ClassMetadata::class(&c("Exporters"))
            .with_method(MethodMetadata::public("__construct"))
            .with_method(as_callable(
                exports("exportCsv"),
                php_array!["tags" => tags("csv"), "lazy" => interface.as_str(), "target" => "csv"],
            ))
            .with_method(as_callable(
                exports("exportTsv")
                    .with_static(true)
                    .with_implementation(|a| Ok(export("tsv", a.values().next()))),
                php_array!["tags" => tags("tsv"), "lazy" => interface.as_str()],
            ))
            .with_method(as_callable(
                exports("exportHtml"),
                php_array!["target" => "html exporter"],
            ))
            .with_constructor(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(ServiceObject::new(c("Exporters"))
                    .method("exportCsv", |_, a| Ok(export("csv", a.first())))
                    .method("exportHtml", |_, a| Ok(export("html", a.first())))
                    .into_value())
            }),
    );
    let implemented = interface.clone();
    r.add_class(
        ClassMetadata::class(&c("PdfExporter"))
            .with_interfaces(&[&interface])
            .with_method(exports("export"))
            .with_constructor(move |_| {
                Ok(ServiceObject::new(c("PdfExporter"))
                    .implements(implemented.as_str())
                    .method("export", |_, a| Ok(export("pdf", a.first())))
                    .into_value())
            }),
    );
    r.add_class(consumer(
        &c("ExporterConsumer"),
        "getExporters",
        vec![
            parameter(
                "exporters",
                "iterable",
                vec![attribute(
                    AUTOWIRE_ITERATOR,
                    php_array![0 => "app.exporter", "indexAttribute" => "format"],
                )],
            ),
            parameter(
                "csvExporter",
                &interface,
                vec![attribute(TARGET, php_array!["csv"])],
            ),
            parameter(
                "htmlExporter",
                "Closure",
                vec![attribute(TARGET, php_array!["html exporter"])],
            ),
        ],
    ));
}

/// `AutowireCallableTarget` and `AutowireCallableConsumer`.
fn add_autowire_callables(r: &mut ClassRegistry) {
    const TESTS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";
    r.add_class(
        ClassMetadata::class(&format!("{TESTS}AutowireCallableTarget"))
            .with_method(MethodMetadata::public("__invoke").with_return_type("string"))
            .with_method(MethodMetadata::public("format").with_return_type("string"))
            .with_constructor(|_| {
                Ok(ServiceObject::new(format!("{TESTS}AutowireCallableTarget"))
                    .method("__invoke", |_, _| Ok(Value::from("callable")))
                    .method("format", |_, _| Ok(Value::from("formatted")))
                    .into_value())
            }),
    );
    r.add_class(consumer(
        &format!("{TESTS}AutowireCallableConsumer"),
        "getCallable",
        vec![
            parameter(
                "callable",
                "Closure",
                vec![attribute(
                    AUTOWIRE_CALLABLE,
                    php_array!["service" => "callable"],
                )],
            ),
            parameter(
                "format",
                "Closure",
                vec![attribute(AUTOWIRE_METHOD_OF, php_array!["method"])],
            ),
            parameter(
                "eagerCallable",
                "Closure",
                vec![attribute(
                    AUTOWIRE_CALLABLE,
                    php_array!["service" => "eager_callable", "lazy" => false],
                )],
            ),
        ],
    ));
}

fn container_counting(instantiations: &Arc<AtomicUsize>) -> ContainerBuilder {
    let mut r = ClassRegistry::new();
    service_locator::register_classes(&mut r);
    php2rs_rustfony_dependency_injection::closure::register_classes(&mut r);
    add_callable_classes(&mut r, "", AUTOCONFIGURE_TAG);
    add_callable_classes(&mut r, "Resource", AUTOCONFIGURE_RESOURCE_TAG);
    add_closure_classes(&mut r);
    add_loaders(&mut r, instantiations);
    add_exporters(&mut r, instantiations);
    add_autowire_callables(&mut r);
    r.add_class(ClassMetadata::class(&f("BarTagClass")));
    r.add_class(ClassMetadata::class(&f("FooTagClass")));
    r.add_class(consumer(
        &f("TaggedClassMapConsumer"),
        "getParam",
        vec![parameter(
            "param",
            "array",
            vec![attribute(
                AUTOWIRE_CLASS_MAP,
                php_array![0 => "foo_bar", "indexAttribute" => "foo"],
            )],
        )],
    ));
    r.add_class(consumer(
        &f("TaggedWithClosureLocatorConsumer"),
        "getLocator",
        vec![parameter(
            "locator",
            CONTAINER_INTERFACE,
            vec![attribute(
                AUTOWIRE_LOCATOR,
                php_array![0 => "app.handler", "indexAttribute" => "key"],
            )],
        )],
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(r));
    container
}

fn container() -> ContainerBuilder {
    container_counting(&Arc::new(AtomicUsize::new(0)))
}

/// `$container->register($id, $class)->setAutoconfigured(true)`.
fn autoconfigured(container: &mut ContainerBuilder, id: &str, class: &str) -> Definition {
    let definition = container.register(id, Some(class)).unwrap();
    definition.set_autoconfigured(true);
    definition
}

/// Several [`autoconfigured`] services, with fixture classes.
fn autoconfigured_all(container: &mut ContainerBuilder, services: &[(&str, &str)]) {
    for (id, class) in services {
        autoconfigured(container, id, &f(class));
    }
}

/// `$container->register($class)->setAutowired(true)->setPublic(true)`.
fn autowired(container: &mut ContainerBuilder, class: &str) {
    container
        .register(class, None)
        .unwrap()
        .set_autowired(true)
        .set_public(true);
}

/// `(new RegisterAutoconfigureAttributesPass())->processClass(...)`, then
/// the pass that applies the conditionals.
fn process(container: &mut ContainerBuilder, interface: &str) {
    let interface = container.class_registry().class(&f(interface)).unwrap();
    RegisterAutoconfigureAttributesPass::process_class(container, &interface).unwrap();
    resolve(container).unwrap();
}

fn resolve(container: &mut ContainerBuilder) -> Result<()> {
    ResolveInstanceofConditionalsPass::new().process(container)
}

fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).unwrap()
}

/// `assertSame([[$key => $value]], $container->getDefinition($id)->getTag($tag))`.
#[track_caller]
fn assert_tag(container: &ContainerBuilder, id: &str, tag: &str, key: &str, value: &str) {
    let actual = Value::Array(definition(container, id).tag(tag));
    let expected = Value::Array(php_array![php_array![key => value]]);
    assert!(expected.identical(&actual), "{id}: {actual:?}");
}

/// `$container->compile()`, shared as a kernel holds it.
fn compiled(mut container: ContainerBuilder) -> Arc<Mutex<ContainerBuilder>> {
    container.compile(false).unwrap();
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

fn get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `$service->$name`.
fn property(service: &Value, name: &str) -> Value {
    service
        .as_object()
        .unwrap()
        .properties()
        .get(&name.into())
        .cloned()
        .unwrap()
}

/// `$closure(...$arguments)`.
fn invoke(closure: &Value, arguments: &[Value]) -> Value {
    Closure::from_value(closure)
        .unwrap()
        .invoke(arguments)
        .unwrap()
}

/// `iterator_to_array($iterator)`, as key/value pairs.
fn iterated(iterator: &Value) -> Vec<(String, Value)> {
    downcast::<RewindableGenerator>(iterator)
        .unwrap()
        .get_iterator()
        .map(|pair| {
            let (key, value) = pair.unwrap();
            (text(&key), value)
        })
        .collect()
}

/// `$locator->get($id)`.
fn located(locator: &Value, id: &str) -> Value {
    call_method(locator, "get", &[Value::from(id)]).unwrap()
}

#[test]
fn testAutoconfiguredTagWithClosureAttributes() {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("foo", "FooTaggedWithClosure"),
            ("bar", "BarTaggedWithClosure"),
        ],
    );

    process(&mut container, "TaggedWithClosureInterface");

    assert_tag(&container, "foo", "app.handler", "key", "foo");
    assert_tag(&container, "bar", "app.handler", "key", "bar");
}

#[test]
fn testAutoconfiguredTagWithClosureAttributesViaLocator() {
    let mut container = container();
    autoconfigured(
        &mut container,
        &f("TaggedWithClosureInterface"),
        &f("TaggedWithClosureInterface"),
    )
    .set_abstract(true);
    autoconfigured(&mut container, "foo", &f("FooTaggedWithClosure")).set_public(true);
    autoconfigured(&mut container, "bar", &f("BarTaggedWithClosure")).set_public(true);
    autowired(&mut container, &f("TaggedWithClosureLocatorConsumer"));

    let container = compiled(container);

    let consumer = get(&container, &f("TaggedWithClosureLocatorConsumer"));
    let locator = call_method(&consumer, "getLocator", &[]).unwrap();
    for id in ["foo", "bar"] {
        assert!(get(&container, id).identical(&located(&locator, id)));
    }
}

#[test]
fn testAutoconfiguredTagWithCallableArrayAttributes() {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("foo", "FooTaggedWithCallable"),
            ("bar", "BarTaggedWithCallable"),
            ("private", "PrivateConstructorTaggedWithCallable"),
        ],
    );

    process(&mut container, "TaggedWithCallableInterface");

    for id in ["foo", "bar", "private"] {
        assert_tag(&container, id, "app.handler", "key", id);
    }
}

#[test]
fn testAutoconfiguredTagWithCallableArrayAttributesSkipsAbstractClassesThatCannotComputeThem() {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("child", "ChildTaggedWithCallable"),
            ("abstract", "AbstractDelegatingTaggedWithCallable"),
            ("abstract_constant", "AbstractConstantTaggedWithCallable"),
        ],
    );

    process(&mut container, "TaggedWithCallableInterface");

    assert_tag(&container, "child", "app.handler", "key", "child");
    assert!(!definition(&container, "abstract").has_tag("app.handler"));
    assert!(!definition(&container, "abstract_constant").has_tag("app.handler"));
    let pass = ResolveInstanceofConditionalsPass::CLASS;
    let delegating = f("AbstractDelegatingTaggedWithCallable");
    let constant = f("AbstractConstantTaggedWithCallable");
    assert_eq!(
        [
            format!(
                "{pass}: Skipping tag \"app.handler\" on service \"abstract\" because its attributes cannot be computed on abstract class \"{delegating}\": Cannot call abstract method {delegating}::getKey()"
            ),
            format!(
                "{pass}: Skipping tag \"app.handler\" on service \"abstract_constant\" because its attributes cannot be computed on abstract class \"{constant}\": Undefined constant {constant}::KEY"
            ),
        ],
        container.get_compiler().get_log()
    );
}

/// `$container->registerForAutoconfiguration(TaggedWithCallableInterface::class)
/// ->addTag('app.handler', $attributes)`, on a container with "foo".
fn tagged_for_autoconfiguration(attributes: PhpArray) -> ContainerBuilder {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("foo", "FooTaggedWithCallable"),
            ("bar", "BarTaggedWithCallable"),
        ],
    );
    container
        .register_for_autoconfiguration(&f("TaggedWithCallableInterface"))
        .add_tag("app.handler", attributes);
    container
}

#[test]
fn testAutoconfiguredTagAttributesDoNotSilenceErrorsOnConcreteClasses() {
    let mut container =
        tagged_for_autoconfiguration(php_array![Closure::object(|arguments: &[Value]| {
            Err(php_error(format!(
                "Undefined constant {}::KEY",
                text(&arguments[0])
            )))
        })]);

    let e = resolve(&mut container).unwrap_err();

    assert!(e.instance_of("Error"), "{e:?}");
    assert_eq!(
        format!("Undefined constant {}::KEY", f("FooTaggedWithCallable")),
        e.message()
    );
}

#[test]
fn testAutoconfiguredResourceTagWithClosureAttributes() {
    let mut container = container();
    let ids = [
        ("foo", "FooResourceTaggedWithClosure"),
        ("bar", "BarResourceTaggedWithClosure"),
        ("private", "PrivateConstructorResourceTaggedWithClosure"),
        ("abstract", "AbstractResourceTaggedWithClosure"),
    ];
    autoconfigured_all(&mut container, &ids);

    process(&mut container, "ResourceTaggedWithClosureInterface");

    for id in ["foo", "bar", "private"] {
        assert_tag(&container, id, "foo_bar", "foo", id);
    }
    for id in ["foo", "bar"] {
        assert!(definition(&container, id).has_tag("container.excluded"));
    }
    // closures cannot be introspected: abstract classes are skipped, only the marker tag is added
    assert!(!definition(&container, "abstract").has_tag("foo_bar"));
    assert!(definition(&container, "abstract").has_tag("container.excluded"));
}

#[test]
fn testAutoconfiguredResourceTagWithClosureAttributesOnMarkerInterface() {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("foo", "FooResourceTaggedWithClosureMarker"),
            ("interface", "ResourceTaggedWithClosureMarkerInterface"),
        ],
    );

    process(&mut container, "ResourceTaggedWithClosureMarkerInterface");

    let class = f("FooResourceTaggedWithClosureMarker");
    assert_tag(&container, "foo", "foo_bar", "class", &class);
    // an interface without methods is not reported abstract by reflection, closures must not run on it either
    assert!(!definition(&container, "interface").has_tag("foo_bar"));
    assert!(definition(&container, "interface").has_tag("container.excluded"));
}

#[test]
fn testAutoconfiguredResourceTagWithCallableArrayAttributes() {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("foo", "FooResourceTaggedWithCallable"),
            ("bar", "BarResourceTaggedWithCallable"),
            ("private", "PrivateConstructorResourceTaggedWithCallable"),
            ("enum", "EnumResourceTaggedWithCallable"),
            ("abstract", "AbstractResourceTaggedWithCallable"),
            ("interface", "ResourceTaggedWithCallableInterface"),
        ],
    );

    process(&mut container, "ResourceTaggedWithCallableInterface");

    for id in ["foo", "bar", "private", "enum", "abstract"] {
        assert_tag(&container, id, "foo_bar", "foo", id);
    }
    for id in ["foo", "bar"] {
        assert!(definition(&container, id).has_tag("container.excluded"));
    }
    // on the interface itself the method is abstract: the tag is skipped, only the marker tag is added
    assert!(!definition(&container, "interface").has_tag("foo_bar"));
    assert!(definition(&container, "interface").has_tag("container.excluded"));
}

#[test]
fn testAutoconfiguredResourceTagWithCallableArrayAttributesSkipsAbstractClassesThatCannotComputeThem()
 {
    let mut container = container();
    autoconfigured_all(
        &mut container,
        &[
            ("child", "ChildResourceTaggedWithCallable"),
            ("abstract", "AbstractDelegatingResourceTaggedWithCallable"),
        ],
    );

    process(&mut container, "ResourceTaggedWithCallableInterface");

    assert_tag(&container, "child", "foo_bar", "foo", "child");
    let tagged = container
        .find_tagged_resource_ids("foo_bar", false)
        .unwrap();
    let tagged: Vec<_> = tagged
        .iter()
        .map(|(id, tags)| (id.to_string(), Value::Array(tags.clone())))
        .collect();
    let [(id, tags)] = tagged.as_slice() else {
        panic!("one resource, not {tagged:?}");
    };
    assert_eq!("child", id);
    assert!(Value::Array(php_array![php_array!["foo" => "child"]]).identical(tags));
    assert!(!definition(&container, "abstract").has_tag("foo_bar"));
    assert!(definition(&container, "abstract").has_tag("container.excluded"));
    let class = f("AbstractDelegatingResourceTaggedWithCallable");
    assert_eq!(
        [format!(
            "{}: Skipping tag \"foo_bar\" on service \"abstract\" because its attributes cannot be computed on abstract class \"{class}\": Cannot call abstract method {class}::getFoo()",
            ResolveInstanceofConditionalsPass::CLASS
        )],
        container.get_compiler().get_log()
    );
}

/// `assertSame($expected, $container->get(TaggedClassMapConsumer::class)->getParam())`.
#[track_caller]
fn assert_class_map(container: ContainerBuilder, expected: PhpArray) {
    let container = compiled(container);
    let consumer = get(&container, &f("TaggedClassMapConsumer"));
    let map = call_method(&consumer, "getParam", &[]).unwrap();
    assert!(Value::Array(expected).identical(&map), "{map:?}");
}

#[test]
fn testAutoconfiguredResourceTagWithCallableArrayAttributesViaClassMap() {
    let mut container = container();
    let interface = f("ResourceTaggedWithCallableInterface");
    let foo = f("FooResourceTaggedWithCallable");
    let bar = f("BarResourceTaggedWithCallable");
    autoconfigured(&mut container, &interface, &interface).set_abstract(true);
    autoconfigured(&mut container, &foo, &foo);
    autoconfigured(&mut container, &bar, &bar);
    autowired(&mut container, &f("TaggedClassMapConsumer"));

    assert_class_map(container, php_array!["foo" => foo, "bar" => bar]);
}

/// The `Fixtures/yaml` file `file`, loaded, with its conditionals applied.
/// The files are upstream's, written by the test.
fn from_yaml(file: &str, contents: &str) -> Arc<Mutex<ContainerBuilder>> {
    let dir = std::env::temp_dir().join(format!(
        "sf_di_callable_attributes_{}_{file}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(file), contents).unwrap();
    let container = Arc::new(Mutex::new(container()));
    let loader = YamlFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([dir.to_string_lossy().into_owned()])),
        None,
        false,
    );
    let result = loader.load(&Value::from(file), None);
    std::fs::remove_dir_all(&dir).unwrap();
    result.unwrap();
    resolve(&mut container.lock().unwrap()).unwrap();
    container
}

#[test]
fn testAutoconfiguredTagWithCallableArrayAttributesFromYaml() {
    let container = from_yaml(
        "services_with_callable_tag_attributes.yml",
        r"services:
    _instanceof:
        Symfony\Component\DependencyInjection\Tests\Fixtures\TaggedWithCallableInterface:
            tags:
                - app.handler: [Symfony\Component\DependencyInjection\Tests\Fixtures\TaggedWithCallableInterface, getTagAttributes]

    foo:
        class: Symfony\Component\DependencyInjection\Tests\Fixtures\FooTaggedWithCallable
        public: true

    bar:
        class: Symfony\Component\DependencyInjection\Tests\Fixtures\BarTaggedWithCallable
        public: true
",
    );

    let container = container.lock().unwrap();
    assert_tag(&container, "foo", "app.handler", "key", "foo");
    assert_tag(&container, "bar", "app.handler", "key", "bar");
}

#[test]
fn testAutoconfiguredResourceTagWithCallableArrayAttributesFromYaml() {
    let container = from_yaml(
        "services_with_callable_resource_tag_attributes.yml",
        r"services:
    _instanceof:
        Symfony\Component\DependencyInjection\Tests\Fixtures\ResourceTaggedWithCallableInterface:
            resource_tags:
                - foo_bar: [Symfony\Component\DependencyInjection\Tests\Fixtures\ResourceTaggedWithCallableInterface, getTagAttributes]

    foo:
        class: Symfony\Component\DependencyInjection\Tests\Fixtures\FooResourceTaggedWithCallable

    bar:
        class: Symfony\Component\DependencyInjection\Tests\Fixtures\BarResourceTaggedWithCallable
",
    );

    let container = container.lock().unwrap();
    for id in ["foo", "bar"] {
        assert_tag(&container, id, "foo_bar", "foo", id);
        assert!(definition(&container, id).has_tag("container.excluded"));
    }
}

#[test]
fn testAutoconfiguredTagAttributesCanComputePriority() {
    let mut container =
        tagged_for_autoconfiguration(php_array![Closure::object(|arguments: &[Value]| {
            let is_foo = text(&arguments[0]) == f("FooTaggedWithCallable");
            let (key, priority) = if is_foo {
                ("foo", 10_i64)
            } else {
                ("bar", 20_i64)
            };
            Ok(Value::Array(
                php_array!["key" => key, "priority" => priority],
            ))
        })]);

    resolve(&mut container).unwrap();

    for (id, priority) in [("foo", 10_i64), ("bar", 20_i64)] {
        let expected = php_array![php_array!["key" => id, "priority" => priority]];
        let actual = Value::Array(definition(&container, id).tag("app.handler"));
        assert!(Value::Array(expected).identical(&actual), "{actual:?}");
    }
}

/// The `InvalidArgumentException` of `resolve()` for these attributes.
fn refused(attributes: PhpArray) -> String {
    let e = resolve(&mut tagged_for_autoconfiguration(attributes)).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    e.message()
}

#[test]
fn testAutoconfiguredTagAttributesMustReturnArray() {
    let message = refused(php_array![Closure::object(|_: &[Value]| Ok(Value::from(
        "not-an-array"
    )))]);

    assert!(
        message.contains("must return an array of attributes, \"string\" returned."),
        "{message}"
    );
}

#[test]
fn testAutoconfiguredTagWithCallableArrayDoesNotSilenceMethodTypos() {
    // The method name is not validated upfront, so a typo is reported when the tag is
    // resolved instead of being silently treated as a literal attributes array.
    let message = refused(php_array![
        f("TaggedWithCallableInterface"),
        "getTagAttribiutes"
    ]);

    assert!(
        message.contains("because that method does not exist"),
        "{message}"
    );
}

#[test]
fn testAutoconfiguredTagCallableRejectsNonSubtypeDeclaringClass() {
    // The declaring class must be a supertype of the tagged service, otherwise the static
    // method would not be reachable on it; this is reported instead of failing silently.
    let message = refused(php_array![f("BarTaggedWithCallable"), "getTagAttributes"]);

    assert!(
        message.contains(&format!(
            "Cannot tag \"{}\" through \"{}::getTagAttributes()\" because it is not a subtype of",
            f("FooTaggedWithCallable"),
            f("BarTaggedWithCallable")
        )),
        "{message}"
    );
}

#[test]
fn testTaggedClassMapConfiguredViaAttribute() {
    let mut container = container();
    let bar = f("BarTagClass");
    let foo = f("FooTagClass");
    for (class, value) in [(&bar, "bar"), (&foo, "foo")] {
        container
            .register(class, Some(class))
            .unwrap()
            .add_resource_tag("foo_bar", php_array!["foo" => value]);
    }
    autowired(&mut container, &f("TaggedClassMapConsumer"));

    assert_class_map(container, php_array!["bar" => bar, "foo" => foo]);
}

/// A compiled container with "app.loaders", autoconfigured, and an
/// autowired `$consumer`, with the counter of `Loaders`.
fn loaders_container(
    consumer: &str,
    more: impl FnOnce(&mut ContainerBuilder),
) -> (Arc<Mutex<ContainerBuilder>>, Arc<AtomicUsize>) {
    let instantiations = Arc::new(AtomicUsize::new(0));
    let mut container = container_counting(&instantiations);
    autoconfigured(&mut container, "app.loaders", &c("Loaders"));
    more(&mut container);
    autowired(&mut container, &c(consumer));
    (compiled(container), instantiations)
}

fn assert_loads(expected: bool, closure: &Value, age: i64) {
    let actual = invoke(closure, &[Value::Int(age)]);
    assert!(Value::Bool(expected).identical(&actual), "{actual:?}");
}

#[test]
fn testAClosureServiceCanBeInjected() {
    let (container, instantiations) = loaders_container("ClosureConsumer", |_| {});

    let consumer = get(&container, &c("ClosureConsumer"));
    assert_eq!(0, instantiations.load(Ordering::SeqCst));
    let load_adults = property(&consumer, "loadAdults");
    assert_loads(true, &load_adults, 20);
    assert_loads(false, &load_adults, 10);
    assert_eq!(1, instantiations.load(Ordering::SeqCst));
}

#[test]
fn testClosureServicesAreCollectedByALocator() {
    let (container, instantiations) = loaders_container("LocatorConsumer", |_| {});

    let loaders = property(&get(&container, &c("LocatorConsumer")), "loaders");
    assert_eq!(0, instantiations.load(Ordering::SeqCst));
    assert_loads(true, &located(&loaders, "adult"), 20);
    assert_loads(true, &located(&loaders, "minor"), 10);
    // a method declaring the tag twice is reachable under either key
    assert_loads(true, &located(&loaders, "young"), 10);
    assert_eq!(1, instantiations.load(Ordering::SeqCst));
}

#[test]
fn testClosureServicesAreCollectedByAnIterator() {
    let (container, instantiations) = loaders_container("IteratorConsumer", |_| {});

    let loaders = iterated(&property(
        &get(&container, &c("IteratorConsumer")),
        "loaders",
    ));
    // two services, although one of them declares the tag twice
    assert_eq!(2, loaders.len());
    assert!(
        loaders
            .iter()
            .all(|(_, loader)| Closure::from_value(loader).is_some())
    );
    assert_eq!(0, instantiations.load(Ordering::SeqCst));
}

#[test]
fn testAClosureServiceCanBeAnAdapter() {
    let instantiations = Arc::new(AtomicUsize::new(0));
    let mut container = container_counting(&instantiations);
    autoconfigured(&mut container, "app.exporters", &c("Exporters"));
    container
        .register(&c("PdfExporter"), None)
        .unwrap()
        .add_tag("app.exporter", php_array!["format" => "pdf"]);
    autowired(&mut container, &c("ExporterConsumer"));
    let container = compiled(container);

    let consumer = get(&container, &c("ExporterConsumer"));
    let mut exporters = iterated(&property(&consumer, "exporters"));
    exporters.sort_by(|a, b| a.0.cmp(&b.0));

    let formats: Vec<&str> = exporters
        .iter()
        .map(|(format, _)| format.as_str())
        .collect();
    assert_eq!(["csv", "pdf", "tsv"], formats.as_slice());
    for (_, exporter) in &exporters {
        assert!(
            exporter
                .as_object()
                .unwrap()
                .instance_of(&c("ExporterInterface"))
        );
    }
    assert_eq!(0, instantiations.load(Ordering::SeqCst));
    let rows = |count: i64| Value::Array(PhpArray::list((1..=count).map(Value::Int)));
    let export =
        |exporter: &Value, count| text(&call_method(exporter, "export", &[rows(count)]).unwrap());
    assert_eq!("pdf:1", export(&exporters[1].1, 1));
    assert_eq!("tsv:2", export(&exporters[2].1, 2));
    assert_eq!("csv:3", export(&property(&consumer, "csvExporter"), 3));
    let html = invoke(&property(&consumer, "htmlExporter"), &[rows(4)]);
    assert_eq!("html:4", text(&html));
    assert_eq!(1, instantiations.load(Ordering::SeqCst));
}

#[test]
fn testAClosureServiceCallsTheDecoratorOfItsOwner() {
    let (container, instantiations) = loaders_container("LocatorConsumer", |container| {
        container
            .register("app.decorating_loaders", Some(&c("DecoratingLoaders")))
            .unwrap()
            .set_decorated_service(Some("app.loaders"), None, 0, InvalidBehavior::Exception)
            .unwrap()
            .set_arguments(php_array![Reference::new("app.decorating_loaders.inner")]);
    });

    let loaders = property(&get(&container, &c("LocatorConsumer")), "loaders");
    // the closure holds the "app.loaders" id, which decoration now points at the decorator
    assert_loads(false, &located(&loaders, "adult"), 20);
    assert_eq!(1, instantiations.load(Ordering::SeqCst));
}

/// Upstream's container "no longer dumps"; here the adapter is written
/// when the closure service is created, with the same message.
#[test]
fn testAClosureServiceFailsWhenTheDecoratorDropsTheMethod() {
    let (container, _) = loaders_container("LocatorConsumer", |container| {
        container
            .register("app.incomplete_decorator", Some(&c("IncompleteDecorator")))
            .unwrap()
            .set_decorated_service(Some("app.loaders"), None, 0, InvalidBehavior::Exception)
            .unwrap()
            .set_arguments(php_array![Reference::new("app.incomplete_decorator.inner")]);
    });

    let loaders = property(&get(&container, &c("LocatorConsumer")), "loaders");
    let e = call_method(&loaders, "get", &[Value::from("adult")]).unwrap_err();

    assert!(e.is(&ErrorKind::Runtime), "{e:?}");
    assert_eq!(
        format!(
            "Cannot create lazy closure for service \"app.loaders::loadAdults\" because method \"{}::loadAdults()\" does not exist.",
            c("IncompleteDecorator")
        ),
        e.message()
    );
}

/// The same assertions on the compiled container are in
/// `fixtures/php-dumper`.
#[test]
fn testAutowireCallablesAreLazyByDefault() {
    let tests = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler";
    let mut container = container();
    for id in ["callable", "method", "eager_callable"] {
        container
            .register(id, Some(&format!("{tests}\\AutowireCallableTarget")))
            .unwrap()
            .set_public(true);
    }
    let consumer_class = format!("{tests}\\AutowireCallableConsumer");
    autowired(&mut container, &consumer_class);
    let container = compiled(container);

    let consumer = get(&container, &consumer_class);

    let initialized = |id: &str| container.lock().unwrap().initialized(id);
    assert!(!initialized("callable"));
    assert!(!initialized("method"));
    assert!(initialized("eager_callable"));
    let call = |name: &str| text(&invoke(&property(&consumer, name), &[]));
    assert_eq!("callable", call("callable"));
    assert_eq!("formatted", call("format"));
    assert_eq!("callable", call("eagerCallable"));
    assert!(initialized("callable"));
    assert!(initialized("method"));
}
