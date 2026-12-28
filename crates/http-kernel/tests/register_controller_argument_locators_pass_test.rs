//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\RegisterControllerArgumentLocatorsPassTest.php.
//! Names and assertions are PHPUnit's (`expectExceptionMessage()` is a
//! substring check); the data providers are loops. The fixture classes
//! at the bottom of the upstream file are class metadata, with their
//! `#[Target]` and `#[Autowire]` attributes.
//!
//! The tests that compile the container and then fetch the locators use
//! a shared builder whose class registry has `ServiceLocator`'s
//! constructor and PHP's `current()` ([`compiled`]).
//!
//! `CustomAutowire` (a user subclass of `Autowire`) is created by the
//! constructor its class metadata gives (`parent::__construct(param:)`).
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/RegisterControllerArgumentLocatorsPassTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::dependency_injection::RegisterControllerArgumentLocatorsPass;
use php2rs_rustfony_http_kernel::map_payload_attribute::{MapQueryString, MapRequestPayload};
use php2rs_rustfony_http_kernel::request_payload_value_resolver::RequestPayloadValueResolver;
use symfony_dependency_injection::argument::lazy_closure::LazyClosure;
use symfony_dependency_injection::argument::{RewindableGenerator, ServiceClosureArgument};
use symfony_dependency_injection::attribute::autowire;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
    MethodMetadata, ParameterMetadata, Visibility,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, new_autowire_attribute};
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_locator::{self, SERVICE_LOCATOR_CLASS, ServiceLocator};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference, Result,
};

const NS: &str = "Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\";
const SUIT: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Suit";
const DUMMY_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\DataCollector\\DummyController";
const CONTAINER_INTERFACE: &str = "Symfony\\Component\\DependencyInjection\\ContainerInterface";
const RESPONSE: &str = "Symfony\\Component\\HttpFoundation\\Response";
const TARGET: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Target";
const AUTOWIRE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire";
const AUTOWIRE_ITERATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireIterator";
const AUTOWIRE_LOCATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireLocator";
const AUTOWIRE_INLINE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireInline";
const AUTOWIRE_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireCallable";

fn c(short: &str) -> String {
    format!("{NS}{short}")
}

/// A parameter of the type `type_` (`""`: none).
fn p(name: &str, type_: &str) -> ParameterMetadata {
    ParameterMetadata::new(name, (!type_.is_empty()).then_some(type_))
}

fn with(mut parameter: ParameterMetadata, class: &str, arguments: PhpArray) -> ParameterMetadata {
    parameter.attributes.push(AttributeMetadata {
        class: class.to_string(),
        arguments,
    });
    parameter
}

fn method(name: &str, parameters: Vec<ParameterMetadata>) -> MethodMetadata {
    MethodMetadata::public(name).with_parameters(parameters)
}

fn class(short: &str, methods: Vec<MethodMetadata>) -> ClassMetadata {
    methods
        .into_iter()
        .fold(ClassMetadata::class(&c(short)), ClassMetadata::with_method)
}

#[expect(
    clippy::too_many_lines,
    reason = "one fixture class per upstream class"
)]
fn registry() -> Arc<ClassRegistry> {
    let dummy = c("ControllerDummy");
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::interface(CONTAINER_INTERFACE));
    registry.add_class(ClassMetadata::class(RESPONSE));
    registry.add_class(ClassMetadata::class(&dummy));
    registry.add_class(ClassMetadata::class(DUMMY_CONTROLLER));
    registry.add_class(ClassMetadata::interface("UnitEnum"));
    service_locator::register_classes(&mut registry);
    // PHP's built-in `current($array)`, the factory of the locator entries
    // that are not references.
    registry.add_function(FunctionMetadata {
        name: "current".to_owned(),
        implementation: Some(Implementation::new(|arguments| {
            Ok(match arguments.get(&Key::Int(0)) {
                Some(Value::Array(array)) => array
                    .iter()
                    .next()
                    .map_or(Value::Bool(false), |(_, v)| v.clone()),
                _ => Value::Null,
            })
        })),
        ..FunctionMetadata::default()
    });
    let mut suit = ClassMetadata::class(SUIT);
    suit.kind = ClassKind::Enum;
    suit.interfaces = vec!["UnitEnum".to_string()];
    registry.add_class(suit);

    registry.add_class(class(
        "RegisterTestController",
        vec![
            method("__construct", vec![p("bar", &dummy)]),
            method("fooAction", vec![p("bar", &dummy)]),
            method("barAction", vec![p("bar", &dummy)]).with_visibility(Visibility::Protected),
        ],
    ));
    registry.add_class(class(
        "ContainerAwareRegisterTestController",
        vec![
            method(
                "setContainer",
                vec![p("container", &format!("?{CONTAINER_INTERFACE}")).with_default(Value::Null)],
            ),
            method("fooAction", vec![p("bar", &dummy)]),
        ],
    ));
    registry.add_class(class(
        "NonExistentClassController",
        vec![method(
            "fooAction",
            vec![p("nonExistent", &c("NonExistentClass"))],
        )],
    ));
    registry.add_class(class(
        "NonExistentClassDifferentNamespaceController",
        vec![method(
            "fooAction",
            vec![p("nonExistent", "Acme\\NonExistentClass")],
        )],
    ));
    let nullable = format!("?{}", c("NonExistentClass"));
    registry.add_class(class(
        "NonExistentClassOptionalController",
        vec![
            method(
                "fooAction",
                vec![p("nonExistent", &nullable).with_default(Value::Null)],
            ),
            method("barAction", vec![p("nonExistent", &nullable), p("bar", "")]),
        ],
    ));
    registry.add_class(class(
        "ArgumentWithoutTypeController",
        vec![method("fooAction", vec![p("someArg", "string")])],
    ));
    registry.add_class(class(
        "NonNullableEnumArgumentWithDefaultController",
        vec![method(
            "fooAction",
            vec![p("suit", SUIT).with_default(Value::Null)],
        )],
    ));
    registry.add_class(class(
        "WithTarget",
        vec![method(
            "fooAction",
            vec![
                with(p("apiKey", "string"), TARGET, php_array!["some.api.key"]),
                with(p("service1", &dummy), TARGET, php_array!["image.storage"]),
                p("service2", &dummy),
            ],
        )],
    ));
    registry.add_class(ClassMetadata::interface(&c("DummyLimiterFactoryInterface")));
    registry.add_class(
        ClassMetadata::class(&c("DummyRateLimiterFactory"))
            .with_interfaces(&[&c("DummyLimiterFactoryInterface")]),
    );
    registry.add_class(class(
        "WithTargetShortName",
        vec![method(
            "fooAction",
            vec![with(
                p("limiterFactory", &c("DummyLimiterFactoryInterface")),
                TARGET,
                php_array!["anonymous_action"],
            )],
        )],
    ));
    registry.add_class(class(
        "WithResponseArgument",
        vec![method(
            "fooAction",
            vec![
                p("response", RESPONSE),
                p("nullableResponse", &format!("?{RESPONSE}")),
            ],
        )],
    ));
    registry.add_class(class(
        "WithAutowireAttributeNullableInvalidReference",
        vec![method(
            "invalidReference",
            vec![with(
                p("service", "?stdClass"),
                AUTOWIRE,
                php_array!["service" => "invalid.id"],
            )],
        )],
    ));
    registry.add_class(class(
        "WithAutowireIteratorAndAutowireLocator",
        vec![method(
            "fooAction",
            vec![
                with(
                    p("iterator1", "iterable"),
                    AUTOWIRE_ITERATOR,
                    php_array!["foobar"],
                ),
                with(
                    p("locator1", SERVICE_LOCATOR_CLASS),
                    AUTOWIRE_LOCATOR,
                    php_array!["foobar"],
                ),
                with(
                    p("container1", CONTAINER_INTERFACE),
                    AUTOWIRE_LOCATOR,
                    php_array![Value::Array(php_array!["bar", "baz"])],
                ),
                with(
                    p("container2", CONTAINER_INTERFACE),
                    AUTOWIRE_LOCATOR,
                    php_array![Value::Array(php_array![
                        "foo" => new_autowire_attribute(&AttributeMetadata {
                            class: AUTOWIRE.to_string(),
                            arguments: php_array!["%some.parameter%"],
                        })
                        .unwrap()
                    ])],
                ),
            ],
        )],
    ));
    // interface FooInterface { public function foo(); }
    registry.add_class(
        ClassMetadata::interface(&c("FooInterface")).with_method(MethodMetadata::public("foo")),
    );
    // class CustomAutowire extends Autowire { __construct(string $parameter)
    // { parent::__construct(param: $parameter); } }
    registry.add_class(
        ClassMetadata::class(&c("CustomAutowire"))
            .with_parent(AUTOWIRE)
            .with_method(method("__construct", vec![p("parameter", "string")]))
            .with_constructor(|arguments| {
                let parameter = arguments
                    .get(&Key::Int(0))
                    .or_else(|| arguments.get(&Key::from("parameter")))
                    .and_then(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned());
                autowire::new(
                    &c("CustomAutowire"),
                    autowire::Arguments {
                        param: parameter,
                        ..autowire::Arguments::default()
                    },
                )
            }),
    );
    registry.add_class(class("CallableService", vec![method("bar", vec![])]));
    registry.add_class(class(
        "WithAutowireInlineAttribute",
        vec![method(
            "fooAction",
            vec![with(
                p("inline", &c("AutowireInlineService")),
                AUTOWIRE_INLINE,
                php_array![c("AutowireInlineService"), php_array!["@some.id"]],
            )],
        )],
    ));
    registry.add_class(
        class(
            "AutowireInlineService",
            vec![method("__construct", vec![p("service", "stdClass")])],
        )
        .with_constructor(|arguments| {
            let service = arguments.iter().next().map(|(_, v)| v.clone());
            Ok(Value::new_object(GenericObject::new(
                c("AutowireInlineService"),
                php_array!["service" => service.unwrap_or(Value::Null)],
            )))
        }),
    );
    registry.add_class(class(
        "WithAutowireAttribute",
        vec![method(
            "fooAction",
            vec![
                with(
                    p("service1", "stdClass"),
                    AUTOWIRE,
                    php_array!["service" => "some.id"],
                ),
                with(
                    p("value", "string"),
                    AUTOWIRE,
                    php_array!["value" => "%some.parameter%/bar"],
                ),
                with(
                    p("expression", "string"),
                    AUTOWIRE,
                    php_array!["expression" => "parameter('some.parameter')"],
                ),
                with(
                    p("serviceAsValue", "stdClass"),
                    AUTOWIRE,
                    php_array!["@some.id"],
                ),
                with(
                    p("expressionAsValue", "stdClass"),
                    AUTOWIRE,
                    php_array!["@=service('some.id')"],
                ),
                with(p("rawValue", "string"), AUTOWIRE, php_array!["bar"]),
                with(
                    p("suit", SUIT),
                    AUTOWIRE,
                    php_array!["env" => format!("enum:\\{SUIT}:APP_SUIT")],
                ),
                with(
                    p("escapedRawValue", "string"),
                    AUTOWIRE,
                    php_array!["@@bar"],
                ),
                with(
                    p("customAutowire", "string"),
                    &c("CustomAutowire"),
                    php_array!["some.parameter"],
                ),
                with(
                    p("autowireCallable", &c("FooInterface")),
                    AUTOWIRE_CALLABLE,
                    php_array!["service" => "some.callable", "method" => "bar"],
                ),
            ],
        )],
    ));
    registry.add_class(class(
        "WithAutowireAttributeInvalidReference",
        vec![method(
            "invalidReference",
            vec![with(
                p("service2", "stdClass"),
                AUTOWIRE,
                php_array!["service" => "invalid.id"],
            )],
        )],
    ));
    register_composite_types(&mut registry);
    register_mapped_dto_controller(&mut registry);
    Arc::new(registry)
}

/// `CombinedTypeA&CombinedTypeB`.
fn intersection() -> String {
    format!("{}&{}", c("CombinedTypeA"), c("CombinedTypeB"))
}

/// `CombinedTypeA|CombinedTypeB`.
fn union() -> String {
    format!("{}|{}", c("CombinedTypeA"), c("CombinedTypeB"))
}

/// `(CombinedTypeA&CombinedTypeB)|ControllerDummy`.
fn dnf() -> String {
    format!("({})|{}", intersection(), c("ControllerDummy"))
}

fn register_composite_types(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::interface(&c("CombinedTypeA")));
    registry.add_class(ClassMetadata::interface(&c("CombinedTypeB")));
    registry.add_class(
        ClassMetadata::class(&c("CombinedTypeService"))
            .with_interfaces(&[&c("CombinedTypeA"), &c("CombinedTypeB")]),
    );
    let action = |name: &str, type_: &str| method(name, vec![p("service", type_)]);
    registry.add_class(class(
        "WithCompositeTypes",
        vec![
            action("intersectionAction", &intersection()),
            action("unionAction", &union()),
            action("nullableUnionAction", &format!("{}|null", union())),
            action(
                "nullableIntersectionAction",
                &format!("({})|null", intersection()),
            ),
            action("dnfAction", &dnf()),
        ],
    ));
    registry.add_class(class(
        "WithTargetedIntersection",
        vec![method(
            "fooAction",
            vec![with(
                p("service", &intersection()),
                TARGET,
                php_array!["some.service"],
            )],
        )],
    ));
    registry.add_class(class(
        "WithUnionWithBuiltinType",
        vec![action(
            "fooAction",
            &format!("{}|string", c("ControllerDummy")),
        )],
    ));
}

fn register_mapped_dto_controller(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::class("DateTimeImmutable"));
    registry.add_class(ClassMetadata::class(MapRequestPayload::CLASS));
    registry.add_class(ClassMetadata::class(MapQueryString::CLASS));
    for dto in [
        "PayloadDto",
        "QueryDto",
        "ArrayItemDto",
        "PositionalItemDto",
    ] {
        registry.add_class(ClassMetadata::class(&c(dto)));
    }
    registry.add_class(class(
        "MappedDtoController",
        vec![
            method(
                "payload",
                vec![
                    with(
                        p("payload", &format!("?{}", c("PayloadDto"))),
                        MapRequestPayload::CLASS,
                        PhpArray::new(),
                    ),
                    p("service", &format!("?{}", c("ControllerDummy"))).with_default(Value::Null),
                ],
            ),
            method(
                "query",
                vec![with(
                    p("query", &c("QueryDto")),
                    MapQueryString::CLASS,
                    PhpArray::new(),
                )],
            ),
            method(
                "list",
                vec![with(
                    p("items", "array"),
                    MapRequestPayload::CLASS,
                    php_array!["type" => c("ArrayItemDto")],
                )],
            ),
            method(
                "positionalList",
                vec![with(
                    p("items", "array"),
                    MapRequestPayload::CLASS,
                    php_array![
                        Value::Null,
                        Value::Array(PhpArray::new()),
                        Value::Null,
                        RequestPayloadValueResolver::CLASS,
                        422,
                        c("PositionalItemDto")
                    ],
                )],
            ),
            method("unrelated", vec![p("service", &c("ControllerDummy"))]),
        ],
    ));
}

/// `new ContainerBuilder()` with the fixture classes, and
/// `argument_resolver.service` registered with `[]`.
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
        .register("argument_resolver.service", None)
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()));
    container
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterControllerArgumentLocatorsPass::new().process(container)
}

fn tagged(container: &mut ContainerBuilder, id: &str, short: &str) -> Definition {
    let definition = container.register(id, Some(&c(short))).unwrap();
    definition.add_tag("controller.service_arguments", PhpArray::new());
    definition
}

fn assert_error(result: Result<()>, kind: &ErrorKind, message: &str) {
    let e = result.unwrap_err();
    assert!(e.is(kind), "{e:?}");
    assert!(e.message().contains(message), "{}", e.message());
}

/// `(string) $reference`.
fn id(value: &Value) -> String {
    Reference::from_value(value).unwrap().to_string()
}

/// `$container->getDefinition((string) $resolver->getArgument(0))->getArgument(0)`.
fn controllers(container: &ContainerBuilder) -> PhpArray {
    let resolver = container
        .get_definition("argument_resolver.service")
        .unwrap();
    let locator = container
        .get_definition(&id(&resolver.argument(0).unwrap()))
        .unwrap();
    locator.argument(0).unwrap().as_array().unwrap().clone()
}

/// `$argumentRef->getValues()[0]`.
fn closure_value(argument: &Value) -> Value {
    ServiceClosureArgument::from_value(argument)
        .unwrap()
        .values()
        .get(&Key::Int(0))
        .unwrap()
        .clone()
}

/// The service locator definition behind `$controllers[$key]`.
fn action_locator(container: &ContainerBuilder, key: &str) -> Definition {
    let controllers = controllers(container);
    let locator = container
        .get_definition(&id(&closure_value(
            controllers.get(&Key::from(key)).unwrap(),
        )))
        .unwrap();
    let factory = locator.factory();
    let first = factory
        .as_array()
        .unwrap()
        .get(&Key::Int(0))
        .unwrap()
        .clone();
    container.get_definition(&id(&first)).unwrap()
}

fn keys(array: &PhpArray) -> Vec<String> {
    array
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}

fn closure(reference: Reference) -> Value {
    ServiceClosureArgument::new(Value::from(reference)).to_value()
}

fn assert_equals(expected: &PhpArray, actual: &Value) {
    assert!(
        phpunit_equals(&Value::Array(expected.clone()), actual),
        "{expected:?} != {actual:?}"
    );
}

#[test]
fn testInvalidClass() {
    let mut container = container();
    tagged(&mut container, "foo", "NotFound");

    assert_error(
        process(&mut container),
        &ErrorKind::InvalidArgument,
        "Class \"Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\NotFound\" used for service \"foo\" cannot be found.",
    );
}

fn tag_with(container: &mut ContainerBuilder, attributes: PhpArray) {
    container
        .register("foo", Some(&c("RegisterTestController")))
        .unwrap()
        .add_tag("controller.service_arguments", attributes);
}

#[test]
fn testNoAction() {
    let mut container = container();
    tag_with(&mut container, php_array!["argument" => "bar"]);

    assert_error(
        process(&mut container),
        &ErrorKind::InvalidArgument,
        "Missing \"action\" attribute on tag \"controller.service_arguments\" {\"argument\":\"bar\"} for service \"foo\".",
    );
}

#[test]
fn testNoArgument() {
    let mut container = container();
    tag_with(&mut container, php_array!["action" => "fooAction"]);

    assert_error(
        process(&mut container),
        &ErrorKind::InvalidArgument,
        "Missing \"argument\" attribute on tag \"controller.service_arguments\" {\"action\":\"fooAction\"} for service \"foo\".",
    );
}

#[test]
fn testNoService() {
    let mut container = container();
    tag_with(
        &mut container,
        php_array!["action" => "fooAction", "argument" => "bar"],
    );

    assert_error(
        process(&mut container),
        &ErrorKind::InvalidArgument,
        "Missing \"id\" attribute on tag \"controller.service_arguments\" {\"action\":\"fooAction\",\"argument\":\"bar\"} for service \"foo\".",
    );
}

#[test]
fn testInvalidMethod() {
    let mut container = container();
    tag_with(
        &mut container,
        php_array!["action" => "barAction", "argument" => "bar", "id" => "bar_service"],
    );

    assert_error(
        process(&mut container),
        &ErrorKind::InvalidArgument,
        "Invalid \"action\" attribute on tag \"controller.service_arguments\" for service \"foo\": no public \"barAction()\" method found on class \"Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\RegisterTestController\".",
    );
}

#[test]
fn testInvalidArgument() {
    let mut container = container();
    tag_with(
        &mut container,
        php_array!["action" => "fooAction", "argument" => "baz", "id" => "bar"],
    );

    assert_error(
        process(&mut container),
        &ErrorKind::InvalidArgument,
        "Invalid \"controller.service_arguments\" tag for service \"foo\": method \"fooAction()\" has no \"baz\" argument on class \"Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\RegisterTestController\".",
    );
}

#[test]
fn testAllActions() {
    let mut container = container();
    tagged(&mut container, "foo", "RegisterTestController");

    process(&mut container).unwrap();

    let locator = controllers(&container);
    assert_eq!(vec!["foo::fooAction"], keys(&locator));
    assert!(
        ServiceClosureArgument::from_value(locator.get(&Key::from("foo::fooAction")).unwrap())
            .is_some()
    );

    let locator = action_locator(&container, "foo::fooAction");

    assert_eq!(
        Some("Symfony\\Component\\DependencyInjection\\ServiceLocator".to_string()),
        locator.class()
    );
    assert!(!locator.is_public());

    let dummy = c("ControllerDummy");
    let expected = php_array![
        "bar" => closure(Reference::typed(
            dummy.as_str(),
            dummy.as_str(),
            InvalidBehavior::RuntimeException,
            Some("bar".to_string()),
            PhpArray::new(),
        )),
    ];
    assert_equals(&expected, &locator.argument(0).unwrap());
}

/// `property_info.cache_warmer` with `[null, $classes, null]`.
fn property_info_cache_warmer(container: &mut ContainerBuilder, classes: PhpArray) -> Definition {
    let warmer = container
        .register("property_info.cache_warmer", None)
        .unwrap();
    warmer.set_arguments(PhpArray::list([
        Value::Null,
        Value::Array(classes),
        Value::Null,
    ]));
    warmer
}

#[test]
fn testMappedControllerArgumentClassesAreAddedToPropertyInfoCacheWarmer() {
    let mut container = container();
    let warmer = property_info_cache_warmer(&mut container, php_array!["DateTimeImmutable"]);
    tagged(&mut container, "controller", "MappedDtoController");

    process(&mut container).unwrap();

    let mut expected = vec![
        "DateTimeImmutable".to_owned(),
        c("PayloadDto"),
        c("QueryDto"),
        c("ArrayItemDto"),
        c("PositionalItemDto"),
    ];
    expected.sort();
    assert_eq!(
        Value::Array(PhpArray::list(expected.into_iter().map(Value::from))),
        warmer.argument(1).unwrap()
    );
}

#[test]
fn testExplicitArgumentsArePreservedWithMapRequestPayloadAndPropertyInfoCacheWarmer() {
    let mut container = container();
    property_info_cache_warmer(&mut container, PhpArray::new());
    let controller = container
        .register("controller", Some(&c("MappedDtoController")))
        .unwrap();
    for (action, id) in [
        ("payload", "explicit_payload_service"),
        ("unrelated", "explicit_unrelated_service"),
    ] {
        controller.add_tag(
            "controller.service_arguments",
            php_array!["action" => action, "argument" => "service", "id" => id],
        );
    }

    process(&mut container).unwrap();

    assert_eq!(
        vec!["controller::payload", "controller::unrelated"],
        keys(&controllers(&container))
    );
    for (key, id) in [
        ("controller::payload", "explicit_payload_service"),
        ("controller::unrelated", "explicit_unrelated_service"),
    ] {
        let expected = php_array![
            "service" => closure(Reference::typed(
                id,
                c("ControllerDummy"),
                InvalidBehavior::RuntimeException,
                None,
                PhpArray::new(),
            )),
        ];
        let locator = action_locator(&container, key);
        assert_equals(&expected, &locator.argument(0).unwrap());
    }
}

#[test]
fn testExplicitArgument() {
    let mut container = container();
    let foo = container
        .register("foo", Some(&c("RegisterTestController")))
        .unwrap();
    foo.add_tag(
        "controller.service_arguments",
        php_array!["action" => "fooAction", "argument" => "bar", "id" => "bar"],
    );
    // should be ignored, the first wins
    foo.add_tag(
        "controller.service_arguments",
        php_array!["action" => "fooAction", "argument" => "bar", "id" => "baz"],
    );

    process(&mut container).unwrap();

    let locator = action_locator(&container, "foo::fooAction");
    let expected = php_array![
        "bar" => closure(Reference::typed(
            "bar",
            c("ControllerDummy"),
            InvalidBehavior::RuntimeException,
            None,
            PhpArray::new(),
        )),
    ];
    assert_equals(&expected, &locator.argument(0).unwrap());
}

#[test]
fn testOptionalArgument() {
    let mut container = container();
    tag_with(
        &mut container,
        php_array!["action" => "fooAction", "argument" => "bar", "id" => "?bar"],
    );

    process(&mut container).unwrap();

    let locator = action_locator(&container, "foo::fooAction");
    let expected = php_array![
        "bar" => closure(Reference::typed(
            "bar",
            c("ControllerDummy"),
            InvalidBehavior::Ignore,
            None,
            PhpArray::new(),
        )),
    ];
    assert_equals(&expected, &locator.argument(0).unwrap());
}

#[test]
fn testSkipSetContainer() {
    let mut container = container();
    tagged(
        &mut container,
        "foo",
        "ContainerAwareRegisterTestController",
    );

    process(&mut container).unwrap();

    assert_eq!(vec!["foo::fooAction"], keys(&controllers(&container)));
}

/// The errored service the `nonExistent` argument of `foo::fooAction`
/// points to, fetched: `$container->get($error)`.
fn get_errored(container: &mut ContainerBuilder) -> Result<Option<Value>> {
    let error = id(&container
        .get_definition("argument_resolver.service")
        .unwrap()
        .argument(0)
        .unwrap());
    let error = container
        .get_definition(&error)
        .unwrap()
        .argument(0)
        .unwrap();
    let error = id(&closure_value(
        error
            .as_array()
            .unwrap()
            .get(&Key::from("foo::fooAction"))
            .unwrap(),
    ));
    let error = container
        .get_definition(&error)
        .unwrap()
        .argument(0)
        .unwrap();
    let error = id(&closure_value(
        error
            .as_array()
            .unwrap()
            .get(&Key::from("nonExistent"))
            .unwrap(),
    ));

    container.get(&error, InvalidBehavior::Exception)
}

#[test]
fn testExceptionOnNonExistentTypeHint() {
    let mut container = container();
    tagged(&mut container, "foo", "NonExistentClassController");

    process(&mut container).unwrap();

    let e = get_errored(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e:?}");
    assert!(
        e.message().contains("Cannot determine controller argument for \"Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\NonExistentClassController::fooAction()\": the $nonExistent argument is type-hinted with the non-existent class or interface: \"Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\NonExistentClass\". Did you forget to add a use statement?"),
        "{}",
        e.message()
    );
}

#[test]
fn testExceptionOnNonExistentTypeHintDifferentNamespace() {
    let mut container = container();
    tagged(
        &mut container,
        "foo",
        "NonExistentClassDifferentNamespaceController",
    );

    process(&mut container).unwrap();

    let e = get_errored(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e:?}");
    assert!(
        e.message().contains("Cannot determine controller argument for \"Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\NonExistentClassDifferentNamespaceController::fooAction()\": the $nonExistent argument is type-hinted with the non-existent class or interface: \"Acme\\NonExistentClass\"."),
        "{}",
        e.message()
    );
    assert!(!e.message().contains("Did you forget"), "{}", e.message());
}

#[test]
fn testNoExceptionOnNonExistentTypeHintOptionalArg() {
    let mut container = container();
    tagged(&mut container, "foo", "NonExistentClassOptionalController");

    process(&mut container).unwrap();

    let mut keys = keys(&controllers(&container));
    keys.sort();
    assert_eq!(vec!["foo::barAction", "foo::fooAction"], keys);
}

#[test]
fn testArgumentWithNoTypeHintIsOk() {
    let mut container = container();
    tagged(&mut container, "foo", "ArgumentWithoutTypeController");

    process(&mut container).unwrap();

    assert_eq!(Vec::<String>::new(), keys(&controllers(&container)));
}

#[test]
fn testControllersAreMadePublic() {
    let mut container = container();
    tagged(&mut container, "foo", "ArgumentWithoutTypeController");

    process(&mut container).unwrap();

    assert!(container.get_definition("foo").unwrap().is_public());
}

#[test]
fn testControllersAreMadeNonLazy() {
    let mut container = container();
    container
        .register("foo", Some(DUMMY_CONTROLLER))
        .unwrap()
        .add_tag("controller.service_arguments", PhpArray::new())
        .set_lazy(true);

    process(&mut container).unwrap();

    assert!(!container.get_definition("foo").unwrap().is_lazy());
}

#[test]
fn testBindings() {
    // provideBindings
    for binding_name in [
        format!("{}$bar", c("ControllerDummy")),
        c("ControllerDummy"),
        "$bar".to_string(),
    ] {
        let mut container = container();
        let foo = tagged(&mut container, "foo", "RegisterTestController");
        foo.set_bindings(&php_array![binding_name.as_str() => Value::from(Reference::new("foo"))]);

        process(&mut container).unwrap();

        let locator = action_locator(&container, "foo::fooAction");
        let expected = php_array!["bar" => closure(Reference::new("foo"))];
        assert_equals(&expected, &locator.argument(0).unwrap());
    }
}

#[test]
fn testBindingsOnChildDefinitions() {
    let mut container = container();
    container
        .register("parent", Some(&c("ArgumentWithoutTypeController")))
        .unwrap();

    let child = Definition::child("parent");
    child.set_bindings(&php_array!["$someArg" => Value::from(Reference::new("parent"))]);
    child.add_tag("controller.service_arguments", PhpArray::new());
    container.set_definition("child", child).unwrap();

    process(&mut container).unwrap();

    let locator = controllers(&container);
    assert!(
        ServiceClosureArgument::from_value(locator.get(&Key::from("child::fooAction")).unwrap())
            .is_some()
    );

    let locator = action_locator(&container, "child::fooAction")
        .argument(0)
        .unwrap();
    let some_arg = locator
        .as_array()
        .unwrap()
        .get(&Key::from("someArg"))
        .unwrap()
        .clone();
    assert!(ServiceClosureArgument::from_value(&some_arg).is_some());
    assert!(phpunit_equals(
        &Value::from(Reference::new("parent")),
        &closure_value(&some_arg)
    ));
}

#[test]
fn testNotTaggedControllerServiceReceivesLocatorArgument() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
        .register("argument_resolver.not_tagged_controller", None)
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()));

    process(&mut container).unwrap();

    let locator_argument = container
        .get_definition("argument_resolver.not_tagged_controller")
        .unwrap()
        .argument(0)
        .unwrap();

    assert!(Reference::from_value(&locator_argument).is_some());
}

#[test]
fn testAlias() {
    let mut container = container();
    tagged(&mut container, "foo", "RegisterTestController");

    container
        .set_alias(&c("RegisterTestController"), "foo")
        .unwrap()
        .set_public(true);

    process(&mut container).unwrap();

    let mut keys = keys(&controllers(&container));
    keys.sort();
    let mut expected = vec![
        format!("{}::fooAction", c("RegisterTestController")),
        "foo::fooAction".to_string(),
    ];
    expected.sort();
    assert_eq!(expected, keys);
}

#[test]
fn testEnumArgumentIsIgnored() {
    let mut container = container();
    tagged(
        &mut container,
        "foo",
        "NonNullableEnumArgumentWithDefaultController",
    );

    process(&mut container).unwrap();

    assert!(
        keys(&controllers(&container)).is_empty(),
        "enum typed argument is ignored"
    );
}

#[test]
fn testBindWithTarget() {
    let mut container = container();
    let dummy = c("ControllerDummy");
    container.register(&dummy, Some("bar")).unwrap();
    container
        .register(&format!("{dummy} $imageStorage"), Some("baz"))
        .unwrap();

    let foo = tagged(&mut container, "foo", "WithTarget");
    foo.set_bindings(
        &php_array!["string $someApiKey" => Value::from(Reference::new("the_api_key"))],
    );

    process(&mut container).unwrap();

    let locator = action_locator(&container, "foo::fooAction");
    let target = new_autowire_attribute(&AttributeMetadata {
        class: TARGET.to_string(),
        arguments: php_array!["image.storage"],
    })
    .unwrap();
    let expected = php_array![
        "apiKey" => closure(Reference::new("the_api_key")),
        "service1" => closure(Reference::typed(
            dummy.as_str(),
            dummy.as_str(),
            InvalidBehavior::RuntimeException,
            Some("imageStorage".to_string()),
            PhpArray::list([target]),
        )),
        "service2" => closure(Reference::typed(
            dummy.as_str(),
            dummy.as_str(),
            InvalidBehavior::RuntimeException,
            Some("service2".to_string()),
            PhpArray::new(),
        )),
    ];
    assert_equals(&expected, &locator.argument(0).unwrap());
}

#[test]
fn testTargetAttributeUsesShortNameForControllerArguments() {
    let mut container = container();
    let interface = c("DummyLimiterFactoryInterface");
    container
        .register(
            "limiter.anonymous_action",
            Some(&c("DummyRateLimiterFactory")),
        )
        .unwrap();
    container
        .register_alias_for_argument(
            "limiter.anonymous_action",
            &interface,
            Some("anonymous_action.limiter"),
            Some("anonymous_action"),
        )
        .unwrap();

    tagged(&mut container, "foo", "WithTargetShortName");

    process(&mut container).unwrap();

    let locator = action_locator(&container, "foo::fooAction")
        .argument(0)
        .unwrap();
    let argument = closure_value(
        locator
            .as_array()
            .unwrap()
            .get(&Key::from("limiterFactory"))
            .unwrap(),
    );
    let argument = Reference::from_value(&argument).unwrap();
    assert!(argument.is_typed());
    assert_eq!(Some(interface.as_str()), argument.type_());
    assert_eq!(Some("anonymous_action"), argument.name());
    let target = new_autowire_attribute(&AttributeMetadata {
        class: TARGET.to_string(),
        arguments: php_array!["anonymous_action"],
    })
    .unwrap();
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([target])),
        &Value::Array(argument.attributes().cloned().unwrap_or_default())
    ));
}

#[test]
fn testResponseArgumentIsIgnored() {
    let mut container = container();
    tagged(&mut container, "foo", "WithResponseArgument");

    process(&mut container).unwrap();

    assert!(
        keys(&controllers(&container)).is_empty(),
        "Response typed argument is ignored"
    );
}

#[test]
fn testAutowireAttribute() {
    let mut container = container();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));

    container
        .register("some.id", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container
        .register("some.callable", Some(&c("CallableService")))
        .unwrap();
    container.set_parameter("some.parameter", "foo").unwrap();

    tagged(&mut container, "foo", "WithAutowireAttribute");

    process(&mut container).unwrap();
    let (container, locator_id) = compiled(container);

    let locator = action_service_locator(&container, &locator_id, "foo::fooAction");
    let locator = locator_of(&locator);

    let std_class = |value: &Value| value.as_object().is_some_and(|o| o.class() == "stdClass");
    assert_eq!(10, locator.get_provided_services().len());
    assert!(std_class(&locator.get("service1").unwrap()));
    assert!(Value::from("foo/bar").identical(&locator.get("value").unwrap()));
    assert!(Value::from("foo").identical(&locator.get("expression").unwrap()));
    assert!(std_class(&locator.get("serviceAsValue").unwrap()));
    assert!(std_class(&locator.get("expressionAsValue").unwrap()));
    assert!(Value::from("bar").identical(&locator.get("rawValue").unwrap()));
    let suit = locator.get("suit").unwrap();
    assert!(
        suit.to_php_string()
            .unwrap()
            .to_string_lossy()
            .contains("Symfony_Component_HttpKernel_Tests_Fixtures_Suit_APP_SUIT"),
        "{suit:?}"
    );
    assert!(Value::from("@bar").identical(&locator.get("escapedRawValue").unwrap()));
    assert!(Value::from("foo").identical(&locator.get("customAutowire").unwrap()));
    let autowire_callable = locator.get("autowireCallable").unwrap();
    let object = autowire_callable.as_object().unwrap();
    assert!(object.instance_of(&c("FooInterface")));
    assert!(object.instance_of(LazyClosure::CLASS));
    let service = downcast::<ServiceObject>(&autowire_callable)
        .unwrap()
        .read_property("service")
        .unwrap()
        .unwrap();
    assert_eq!(
        Some(c("CallableService").as_str()),
        service.as_object().map(|o| o.class())
    );
    assert!(!locator.has("service2"));
}

#[test]
fn testAutowireInlineAttribute() {
    let mut container = container();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));
    container.register("some.id", Some("stdClass")).unwrap();
    tagged(&mut container, "foo", "WithAutowireInlineAttribute");

    process(&mut container).unwrap();
    let (container, locator_id) = compiled(container);

    let locator = action_service_locator(&container, &locator_id, "foo::fooAction");
    let inline = locator_of(&locator).get("inline").unwrap();
    let inline = inline.as_object().unwrap();
    assert_eq!(c("AutowireInlineService"), inline.class());
    let service = inline.properties().get(&Key::from("service")).cloned();
    assert_eq!("stdClass", service.unwrap().as_object().unwrap().class());
}

#[test]
fn testAutowireAttributeInvalidReference() {
    let mut container = container();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));
    tagged(
        &mut container,
        "foo",
        "WithAutowireAttributeInvalidReference",
    );

    process(&mut container).unwrap();

    let locator_id = id(&container
        .get_definition("argument_resolver.service")
        .unwrap()
        .argument(0)
        .unwrap());
    container
        .get_definition(&locator_id)
        .unwrap()
        .set_public(true);

    let e = container.compile(false).unwrap_err();
    assert!(e.is(&ErrorKind::ServiceNotFound), "{e:?}");
}

#[test]
fn testTaggedControllersAreRegisteredInControllerResolver() {
    let mut container = container();
    let controller_resolver = container.register("controller_resolver", None).unwrap();

    tagged(&mut container, "foo", "RegisterTestController");

    // duplicates should be removed
    tagged(&mut container, "bar", "RegisterTestController");

    // services with no tag should be ignored
    container
        .register("baz", Some(&c("ControllerDummy")))
        .unwrap();

    process(&mut container).unwrap();

    let expected = php_array![php_array![
        "allowControllers",
        php_array![php_array![c("RegisterTestController")]],
    ]];
    assert_eq!(expected, controller_resolver.method_calls());
}

/// `(string) $resolver->getArgument(0)`, made public, then
/// `$container->compile()`: the shared compiled builder and the locator id.
fn compiled(mut container: ContainerBuilder) -> (Arc<Mutex<ContainerBuilder>>, String) {
    let locator_id = id(&container
        .get_definition("argument_resolver.service")
        .unwrap()
        .argument(0)
        .unwrap());
    container
        .get_definition(&locator_id)
        .unwrap()
        .set_public(true);
    container.compile(false).unwrap();

    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    (shared, locator_id)
}

/// The `ServiceLocator` (or `Argument\ServiceLocator`) in `value`.
fn locator_of(value: &Value) -> &ServiceLocator {
    value
        .as_object()
        .and_then(|o| o.downcast_ref::<ServiceLocator>())
        .expect("a ServiceLocator")
}

/// `$container->get($locatorId)->get($key)`.
fn action_service_locator(
    container: &Arc<Mutex<ContainerBuilder>>,
    locator_id: &str,
    key: &str,
) -> Value {
    let locator = container
        .get(locator_id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    locator_of(&locator).get(key).unwrap()
}

#[test]
fn testBindScalarValueToControllerArgument() {
    // provideBindScalarValueToControllerArgument
    for binding_key in ["$someArg", "string $someArg"] {
        let mut container = container();
        container
            .get_definition("argument_resolver.service")
            .unwrap()
            .set_class(Some("stdClass"));
        let foo = tagged(&mut container, "foo", "ArgumentWithoutTypeController");
        foo.set_bindings(&php_array![binding_key => "%foo%"]);
        container.set_parameter("foo", "foo_val").unwrap();

        process(&mut container).unwrap();
        let (container, locator_id) = compiled(container);

        let action = action_service_locator(&container, &locator_id, "foo::fooAction");
        assert_eq!(
            locator_of(&action).get("someArg").unwrap(),
            Value::from("foo_val"),
            "{binding_key}"
        );
    }
}

#[test]
fn testAutowireAttributeNullableInvalidReferenceResolvesToNull() {
    let mut container = container();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));
    tagged(
        &mut container,
        "foo",
        "WithAutowireAttributeNullableInvalidReference",
    );

    process(&mut container).unwrap();
    let (container, locator_id) = compiled(container);

    let locator = action_service_locator(&container, &locator_id, "foo::invalidReference");
    assert_eq!(locator_of(&locator).get("service").unwrap(), Value::Null);
}

#[test]
fn testAutowireIteratorAndAutowireLocatorAttributes() {
    let mut container = container();
    container.set_parameter("some.parameter", "bar").unwrap();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));
    for id in ["bar", "baz"] {
        container
            .register(id, Some("stdClass"))
            .unwrap()
            .add_tag("foobar", PhpArray::new());
    }
    tagged(
        &mut container,
        "foo",
        "WithAutowireIteratorAndAutowireLocator",
    );

    process(&mut container).unwrap();
    let (container, locator_id) = compiled(container);

    let action = action_service_locator(&container, &locator_id, "foo::fooAction");
    let locator = locator_of(&action);

    let iterator1 = locator.get("iterator1").unwrap();
    let generator = iterator1
        .as_object()
        .and_then(|o| o.downcast_ref::<RewindableGenerator>())
        .expect("a RewindableGenerator");
    let iterated: Vec<Value> = generator
        .get_iterator()
        .map(|item| item.unwrap().1)
        .collect();

    let locator1 = locator.get("locator1").unwrap();
    let locator1 = locator_of(&locator1);
    let located = vec![locator1.get("bar").unwrap(), locator1.get("baz").unwrap()];

    let container1 = locator.get("container1").unwrap();
    let container1 = locator_of(&container1);
    let container2 = locator.get("container2").unwrap();
    let container2 = locator_of(&container2);

    let same = iterated.len() == located.len()
        && iterated.iter().zip(&located).all(
            |(a, b)| matches!((a, b), (Value::Object(a), Value::Object(b)) if Arc::ptr_eq(a, b)),
        );

    assert_eq!(
        (
            (
                locator.get_provided_services().len(),
                locator.has("iterator1"),
                generator.count().unwrap(),
            ),
            (
                locator.has("locator1"),
                locator1.count(),
                locator1.has("bar"),
                locator1.has("baz"),
                same,
            ),
            (
                locator.has("container1"),
                container1.count(),
                container1.has("bar"),
                container1.has("baz"),
            ),
            (
                locator.has("container2"),
                container2.count(),
                container2.has("foo"),
                container2.get("foo").unwrap(),
            ),
        ),
        (
            (4, true, 2),
            (true, 2, true, true, true),
            (true, 2, true, true),
            (true, 1, true, Value::from("bar")),
        )
    );
}

#[test]
fn testTaggedControllersAreGivenToTheSerializeControllerResultCacheWarmer() {
    let mut container = container();
    let cache_warmer = container
        .register("serialize_controller_result_listener.cache_warmer", None)
        .unwrap();
    cache_warmer.add_argument(Value::Array(PhpArray::new()));
    tagged(&mut container, "foo", "RegisterTestController");
    tagged(&mut container, "bar", "RegisterTestController");
    container
        .register("baz", Some(&c("ControllerDummy")))
        .unwrap();

    process(&mut container).unwrap();

    assert_eq!(
        Value::Array(php_array![c("RegisterTestController")]),
        cache_warmer.argument(0).unwrap()
    );
}

#[test]
fn testCompositeTypeArguments() {
    let mut container = container();
    tagged(&mut container, "foo", "WithCompositeTypes");

    process(&mut container).unwrap();

    let nullable_union = format!("{}|null", union());
    let nullable_intersection = format!("({})|null", intersection());
    for (key, type_, behavior) in [
        (
            "foo::intersectionAction",
            intersection(),
            InvalidBehavior::RuntimeException,
        ),
        (
            "foo::unionAction",
            union(),
            InvalidBehavior::RuntimeException,
        ),
        (
            "foo::nullableUnionAction",
            nullable_union,
            InvalidBehavior::Ignore,
        ),
        (
            "foo::nullableIntersectionAction",
            nullable_intersection,
            InvalidBehavior::Ignore,
        ),
        ("foo::dnfAction", dnf(), InvalidBehavior::RuntimeException),
    ] {
        let expected = php_array![
            "service" => closure(Reference::typed(
                &type_,
                type_.clone(),
                behavior,
                Some("service".to_owned()),
                PhpArray::new(),
            )),
        ];
        assert_equals(
            &expected,
            &action_locator(&container, key).argument(0).unwrap(),
        );
    }
}

/// The compiled container of a controller `foo` of the class `short`, with
/// the service `combined` and its aliases.
fn compiled_with_combined(short: &str, aliases: &[&str]) -> (Arc<Mutex<ContainerBuilder>>, String) {
    let mut container = container();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));
    container
        .register("combined", Some(&c("CombinedTypeService")))
        .unwrap();
    for alias in aliases {
        container.set_alias(alias, "combined").unwrap();
    }
    tagged(&mut container, "foo", short);

    process(&mut container).unwrap();
    compiled(container)
}

/// `$locator->get($key)->get('service')`.
fn service_of(
    (container, locator_id): &(Arc<Mutex<ContainerBuilder>>, String),
    key: &str,
) -> Result<Value> {
    locator_of(&action_service_locator(container, locator_id, key)).get("service")
}

#[track_caller]
fn assert_instance_of(short: &str, service: Result<Value>) {
    let service = service.unwrap();
    assert_eq!(c(short), service.as_object().unwrap().class());
}

#[track_caller]
fn assert_cannot_autowire(service: Result<Value>, action: &str, type_: &str) {
    let e = service.unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e:?}");
    let message = format!(
        "Cannot autowire service \"service\" required by \"foo::{action}()\": it has type \"{type_}\" but this class was not found."
    );
    assert!(e.message().contains(&message), "{}", e.message());
}

#[test]
fn testCompositeTypesAreAutowired() {
    let compiled = compiled_with_combined(
        "WithCompositeTypes",
        &[&c("CombinedTypeA"), &c("CombinedTypeB")],
    );

    for key in [
        "foo::intersectionAction",
        "foo::unionAction",
        "foo::nullableUnionAction",
        "foo::nullableIntersectionAction",
    ] {
        assert_instance_of("CombinedTypeService", service_of(&compiled, key));
    }
}

#[test]
fn testMixedDnfTypeIsNotAutowired() {
    let compiled = compiled_with_combined(
        "WithCompositeTypes",
        &[&c("CombinedTypeA"), &c("CombinedTypeB")],
    );

    assert_cannot_autowire(service_of(&compiled, "foo::dnfAction"), "dnfAction", &dnf());
}

#[test]
fn testCompositeTypeWithoutMatchingAlias() {
    let (container, locator_id) =
        compiled_with_combined("WithCompositeTypes", &[&c("CombinedTypeA")]);

    for key in [
        "foo::nullableUnionAction",
        "foo::nullableIntersectionAction",
    ] {
        let locator = action_service_locator(&container, &locator_id, key);
        assert!(!locator_of(&locator).has("service"), "{key}");
    }
}

#[test]
fn testIntersectionTypeWithoutMatchingAliasThrows() {
    let compiled = compiled_with_combined("WithCompositeTypes", &[&c("CombinedTypeA")]);

    assert_cannot_autowire(
        service_of(&compiled, "foo::intersectionAction"),
        "intersectionAction",
        &intersection(),
    );
}

#[test]
fn testTargetedCompositeTypeIsAutowired() {
    let compiled = compiled_with_combined(
        "WithTargetedIntersection",
        &[
            &format!(".{} $some.service", c("CombinedTypeA")),
            &format!(".{} $some.service", c("CombinedTypeB")),
        ],
    );

    assert_instance_of(
        "CombinedTypeService",
        service_of(&compiled, "foo::fooAction"),
    );
}

#[test]
fn testUnionTypeWithBuiltinIsAutowired() {
    let mut container = container();
    container
        .get_definition("argument_resolver.service")
        .unwrap()
        .set_class(Some("stdClass"));
    let dummy = c("ControllerDummy");
    container.register(&dummy, Some(&dummy)).unwrap();
    tagged(&mut container, "foo", "WithUnionWithBuiltinType");

    process(&mut container).unwrap();

    assert_instance_of(
        "ControllerDummy",
        service_of(&compiled(container), "foo::fooAction"),
    );
}
