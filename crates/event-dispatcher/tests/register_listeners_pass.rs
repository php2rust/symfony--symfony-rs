//! Port of Symfony\Component\EventDispatcher\Tests\DependencyInjection\RegisterListenersPassTest.php.
//!
//! The fixture classes are class metadata: `getSubscribedEvents()` is the
//! recorded return value of the static method, and the two anonymous
//! classes of `testInvokableEventListener` are named classes with their
//! one method. `assertEquals()` is PHPUnit's (`phpunit_equals`).
//!
//! Upstream: symfony/event-dispatcher Tests/DependencyInjection/RegisterListenersPassTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_event_dispatcher::Subscription;
use php2rs_rustfony_event_dispatcher::attribute::AsEventListener;
use php2rs_rustfony_event_dispatcher::dependency_injection::{
    AddEventAliasesPass, RegisterListenersPass, declare_subscriber,
};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata, Reflector,
};
use symfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;
use symfony_dependency_injection::kernel::{BundleInterface as _, ServicesBundle};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Reference,
};

const NS: &str = "Symfony\\Component\\EventDispatcher\\Tests\\DependencyInjection\\";
const FIXTURES: &str = "Symfony\\Component\\EventDispatcher\\Tests\\Fixtures\\";
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const ANONYMOUS_FOO_BAR: &str = "class@anonymous/RegisterListenersPassTest.php:284$0";
const ANONYMOUS_FOO_BAR_ZAR: &str = "class@anonymous/RegisterListenersPassTest.php:291$1";

fn ns(class: &str) -> String {
    format!("{NS}{class}")
}

fn fixture(class: &str) -> String {
    format!("{FIXTURES}{class}")
}

fn custom_event() -> String {
    fixture("CustomEvent")
}

fn dummy_event() -> String {
    fixture("DummyEvent")
}

fn aliased_event() -> String {
    ns("AliasedEvent")
}

fn map(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    array
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

fn s(value: &str) -> Value {
    Value::from(value)
}

fn method(name: &str) -> MethodMetadata {
    MethodMetadata::public(name)
}

fn typed_method(name: &str, type_: &str) -> MethodMetadata {
    method(name).with_parameters(vec![ParameterMetadata::new("event", Some(type_))])
}

fn subscriber(class: &str, events: PhpArray) -> ClassMetadata {
    ClassMetadata::class(class)
        .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
        .with_method(
            method("getSubscribedEvents")
                .with_static(true)
                .with_return_type("array")
                .with_returns(Value::Array(events)),
        )
}

fn as_event_listener(arguments: &[(&str, Value)]) -> AttributeMetadata {
    AttributeMetadata {
        class: AsEventListener::CLASS.to_string(),
        arguments: map(arguments),
    }
}

fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    r.add_class(ClassMetadata::class("stdClass"));
    r.add_class(ClassMetadata::interface(EVENT_SUBSCRIBER_INTERFACE));
    r.add_class(ClassMetadata::class(AsEventListener::CLASS));
    for event in [custom_event(), dummy_event(), aliased_event()] {
        r.add_class(ClassMetadata::class(&event));
    }

    r.add_class(subscriber(
        &ns("SubscriberService"),
        map(&[("event", s("onEvent"))]),
    ));
    r.add_class(
        ClassMetadata::class(&ns("InvokableListenerService"))
            .with_method(method("__invoke"))
            .with_method(method("onEvent")),
    );
    r.add_class(subscriber(
        &ns("AliasedSubscriber"),
        map(&[
            (&aliased_event(), s("onAliasedEvent")),
            (&custom_event(), s("onCustomEvent")),
        ]),
    ));
    r.add_class(
        ClassMetadata::class(&ns("TypedListener"))
            .with_method(typed_method("__invoke", &aliased_event()))
            .with_method(typed_method("onEvent", &custom_event())),
    );
    r.add_class(
        ClassMetadata::class(&ns("GenericListener"))
            .with_method(typed_method("__invoke", "object")),
    );
    r.add_class(
        subscriber(&ns("IncompleteSubscriber"), map(&[("foo", s("onFoo"))]))
            .with_method(method("onFoo"))
            .with_method(method("onBar"))
            .with_method(typed_method("__invoke", &custom_event())),
    );
    r.add_class(ClassMetadata::class(ANONYMOUS_FOO_BAR).with_method(method("onFooBar")));
    r.add_class(ClassMetadata::class(ANONYMOUS_FOO_BAR_ZAR).with_method(method("onFooBarZar")));

    let mut invokable = ClassMetadata::class(&fixture("TaggedInvokableListener"))
        .with_method(typed_method("__invoke", &custom_event()));
    invokable.attributes = vec![as_event_listener(&[])];
    r.add_class(invokable);

    let mut on_baz = method("onBazEvent");
    on_baz.attributes = vec![as_event_listener(&[("event", s("baz"))])];
    let mut multi = ClassMetadata::class(&fixture("TaggedMultiListener"))
        .with_method(typed_method("onCustomEvent", &custom_event()))
        .with_method(method("onFoo"))
        .with_method(method("onBarEvent"))
        .with_method(on_baz);
    multi.attributes = vec![
        as_event_listener(&[
            ("event", Value::from(custom_event())),
            ("method", s("onCustomEvent")),
        ]),
        as_event_listener(&[("event", s("foo")), ("priority", Value::Int(42))]),
        as_event_listener(&[("event", s("bar")), ("method", s("onBarEvent"))]),
    ];
    r.add_class(multi);

    let mut union = typed_method(
        "onUnionEvent",
        &format!("{}|{}", custom_event(), dummy_event()),
    );
    union.attributes = vec![as_event_listener(&[])];
    r.add_class(ClassMetadata::class(&fixture("TaggedUnionTypeListener")).with_method(union));

    r.add_class(ClassMetadata::class(&ns("ListenerService")).with_method(method("onEvent")));
    let mut ordered = ClassMetadata::class(&ns("OrderedListener")).with_method(method("onEvent"));
    ordered.attributes = vec![as_event_listener(&[
        ("event", s("foo")),
        ("method", s("onEvent")),
        ("before", s("a")),
    ])];
    r.add_class(ordered);
    add_ordered_subscribers(&mut r);

    Arc::new(r)
}

/// The subscribers of the `before`/`after` tests.
fn add_ordered_subscribers(r: &mut ClassRegistry) {
    let keyed = |entries: &[(&str, Value)]| Value::Array(map(entries));
    let pair =
        |name: &str, priority: i64| Value::from(PhpArray::list([s(name), Value::Int(priority)]));
    let both = |r: &mut ClassRegistry, class: &str, listeners: Value| {
        r.add_class(
            subscriber(&ns(class), map(&[("event", listeners)]))
                .with_method(method("onEarly"))
                .with_method(method("onLate")),
        );
    };
    both(
        r,
        "MultiPrioritySubscriber",
        Value::from(PhpArray::list([pair("onEarly", 100), pair("onLate", -100)])),
    );
    both(
        r,
        "NamedKeysSubscriber",
        Value::from(PhpArray::list([
            keyed(&[("method", s("onEarly")), ("priority", Value::Int(100))]),
            keyed(&[("method", s("onLate")), ("priority", Value::Int(-100))]),
        ])),
    );
    both(
        r,
        "DeclaringListSubscriber",
        Value::from(PhpArray::list([
            pair("onEarly", 100),
            keyed(&[
                ("method", s("onLate")),
                ("after", Value::Array(list(&["a", "b::onEvent"]))),
            ]),
        ])),
    );
    r.add_class(
        subscriber(
            &ns("DeclaringSubscriber"),
            map(&[(
                "event",
                keyed(&[("method", s("onEvent")), ("before", s("a"))]),
            )]),
        )
        .with_method(method("onEvent")),
    );
    r.add_class(
        subscriber(
            &ns("PinnedDeclaringSubscriber"),
            map(&[(
                "event",
                keyed(&[
                    ("method", s("onEvent")),
                    ("priority", Value::Int(0)),
                    ("before", s("a")),
                ]),
            )]),
        )
        .with_method(method("onEvent")),
    );
}

fn new_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// `createContainerBuilder()`: `#[AsEventListener]` autoconfigured as a
/// `kernel.event_listener` tag.
fn create_container_builder() -> ContainerBuilder {
    let mut container = new_container();
    container.register_attribute_for_autoconfiguration_with_reflector(
        AsEventListener::CLASS,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
                let mut tag_attributes = AsEventListener::from_attribute(attribute)?.to_vars();
                if let Reflector::Method { method, .. } = reflector {
                    tag_attributes.insert("method", Value::from(method.name.as_str()));
                }
                definition.add_tag("kernel.event_listener", tag_attributes);
                Ok(())
            },
        ),
        AttributeConfiguratorReflector::Typed(vec![
            "ReflectionClass".to_string(),
            "ReflectionMethod".to_string(),
        ]),
    );
    container
}

/// `['addListener', [$event, [new ServiceClosureArgument(new
/// Reference($id)), $method], $priority]]`.
fn add_listener(event: &str, id: &str, method: &str, priority: i64) -> Value {
    Value::Array(PhpArray::list([
        s("addListener"),
        Value::Array(PhpArray::list([
            s(event),
            Value::Array(PhpArray::list([
                ServiceClosureArgument::new(Value::from(Reference::new(id))).to_value(),
                s(method),
            ])),
            Value::Int(priority),
        ])),
    ]))
}

fn assert_calls(expected: Vec<Value>, actual: &PhpArray) {
    let expected = Value::Array(PhpArray::list(expected));
    assert!(
        phpunit_equals(&expected, &Value::Array(actual.clone())),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `array_slice($calls, 0, $count)`.
fn first_calls(calls: &PhpArray, count: usize) -> PhpArray {
    PhpArray::list(calls.values().take(count).cloned())
}

fn calls(container: &ContainerBuilder, id: &str) -> PhpArray {
    container.get_definition(id).unwrap().method_calls()
}

fn has_tag(container: &ContainerBuilder, id: &str, tag: &str) -> bool {
    container.get_definition(id).unwrap().has_tag(tag)
}

fn process(container: &mut ContainerBuilder) -> Result<(), Error> {
    RegisterListenersPass::new().process(container)
}

fn tag(attributes: &[(&str, Value)]) -> PhpArray {
    map(attributes)
}

fn assert_invalid_argument(error: &Error, message: &str) {
    assert!(
        matches!(
            error.kind(),
            ErrorKind::InvalidArgument | ErrorKind::ParameterNotFound
        ),
        "{error:?}"
    );
    assert_eq!(message, error.message());
}

/// Runs `f`, returning the deprecations it triggered.
fn deprecations(f: impl FnOnce()) -> Vec<String> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    symfony_deprecation_contracts::with_handler(
        move |d| {
            sink.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(String::from_utf8_lossy(&d.message).into_owned());
        },
        f,
    );
    std::mem::take(&mut *seen.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Tests that event subscribers not implementing `EventSubscriberInterface`
/// trigger an exception.
#[test]
fn testEventSubscriberWithoutInterface() {
    let mut builder = new_container();
    builder.register("event_dispatcher", None).unwrap();
    builder
        .register("my_event_subscriber", Some("stdClass"))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());

    let error = process(&mut builder).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, error.kind());
}

#[test]
fn testValidEventSubscriber() {
    let mut builder = new_container();
    builder.register("event_dispatcher", None).unwrap();
    builder
        .register("my_event_subscriber", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());

    process(&mut builder).unwrap();

    assert_calls(
        vec![add_listener("event", "my_event_subscriber", "onEvent", 0)],
        &calls(&builder, "event_dispatcher"),
    );
}

#[test]
fn testAliasedEventSubscriber() {
    let mut builder = new_container();
    builder
        .set_parameter(
            "event_dispatcher.event_aliases",
            Value::Array(map(&[(&aliased_event(), s("aliased_event"))])),
        )
        .unwrap();
    builder.register("event_dispatcher", None).unwrap();
    builder
        .register("my_event_subscriber", Some(&ns("AliasedSubscriber")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());

    AddEventAliasesPass::new(
        map(&[(&custom_event(), s("custom_event"))]),
        PhpArray::new(),
        PhpArray::new(),
    )
    .process(&mut builder)
    .unwrap();

    process(&mut builder).unwrap();

    assert_calls(
        vec![
            add_listener("aliased_event", "my_event_subscriber", "onAliasedEvent", 0),
            add_listener("custom_event", "my_event_subscriber", "onCustomEvent", 0),
        ],
        &calls(&builder, "event_dispatcher"),
    );
}

#[test]
fn testAbstractEventListener() {
    let mut container = new_container();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_abstract(true)
        .add_tag("kernel.event_listener", PhpArray::new());
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let error = process(&mut container).unwrap_err();
    assert_invalid_argument(
        &error,
        "The service \"foo\" tagged \"kernel.event_listener\" must not be abstract.",
    );
}

#[test]
fn testAbstractEventSubscriber() {
    let mut container = new_container();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_abstract(true)
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let error = process(&mut container).unwrap_err();
    assert_invalid_argument(
        &error,
        "The service \"foo\" tagged \"kernel.event_subscriber\" must not be abstract.",
    );
}

#[test]
fn testEventSubscriberResolvableClassName() {
    let mut container = new_container();

    container
        .set_parameter("subscriber.class", Value::from(ns("SubscriberService")))
        .unwrap();
    container
        .register("foo", Some("%subscriber.class%"))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    process(&mut container).unwrap();

    assert_calls(
        vec![add_listener("event", "foo", "onEvent", 0)],
        &calls(&container, "event_dispatcher"),
    );
}

#[test]
fn testHotPathEvents() {
    let mut container = new_container();

    container
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let triggered = deprecations(|| {
        RegisterListenersPass::new()
            .set_hot_path_events(&list(&["event"]))
            .process(&mut container)
            .unwrap();
    });

    assert!(has_tag(&container, "foo", "container.hot_path"));
    assert_eq!(
        vec![
            "Since symfony/event-dispatcher 8.1: The \"Symfony\\Component\\EventDispatcher\\DependencyInjection\\RegisterListenersPass::setHotPathEvents()\" method is deprecated, register an \"Symfony\\Component\\EventDispatcher\\DependencyInjection\\AddEventAliasesPass\" compiler pass with the hot-path events instead."
        ],
        triggered
    );
}

#[test]
fn testNoPreloadEvents() {
    let mut container = new_container();

    container
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("bar", None)
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("cold_event"))]));
    container
        .register("baz", None)
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("event"))]))
        .add_tag("kernel.event_listener", tag(&[("event", s("cold_event"))]));
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let triggered = deprecations(|| {
        RegisterListenersPass::new()
            .set_hot_path_events(&list(&["event"]))
            .set_no_preload_events(&list(&["cold_event"]))
            .process(&mut container)
            .unwrap();
    });

    assert!(!has_tag(&container, "foo", "container.no_preload"));
    assert!(has_tag(&container, "bar", "container.no_preload"));
    assert!(!has_tag(&container, "baz", "container.no_preload"));
    assert_eq!(2, triggered.len());
    assert!(triggered[1].contains("RegisterListenersPass::setNoPreloadEvents()\" method is deprecated, register an \"Symfony\\Component\\EventDispatcher\\DependencyInjection\\AddEventAliasesPass\" compiler pass with the no-preload events instead."));
}

#[test]
fn testHotPathEventsViaAddEventAliasesPass() {
    let mut container = new_container();

    container
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    AddEventAliasesPass::new(PhpArray::new(), list(&["event"]), PhpArray::new())
        .process(&mut container)
        .unwrap();
    process(&mut container).unwrap();

    assert!(has_tag(&container, "foo", "container.hot_path"));
}

#[test]
fn testNoPreloadEventsViaAddEventAliasesPass() {
    let mut container = new_container();

    container
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("bar", None)
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("cold_event"))]));
    container
        .register("baz", None)
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("event"))]))
        .add_tag("kernel.event_listener", tag(&[("event", s("cold_event"))]));
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    AddEventAliasesPass::new(PhpArray::new(), list(&["event"]), list(&["cold_event"]))
        .process(&mut container)
        .unwrap();
    process(&mut container).unwrap();

    assert!(!has_tag(&container, "foo", "container.no_preload"));
    assert!(has_tag(&container, "bar", "container.no_preload"));
    assert!(!has_tag(&container, "baz", "container.no_preload"));
}

#[test]
fn testRegisterListenersPassIsIdempotentAcrossContainers() {
    let mut first = new_container();
    first
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    first
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();
    first
        .set_parameter(
            "event_dispatcher.hot_path_events",
            Value::Array(list(&["event"])),
        )
        .unwrap();

    let mut second = new_container();
    second
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    second
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let mut pass = RegisterListenersPass::new();
    pass.process(&mut first).unwrap();
    pass.process(&mut second).unwrap();

    assert!(has_tag(&first, "foo", "container.hot_path"));
    assert!(!has_tag(&second, "foo", "container.hot_path"));
}

#[test]
fn testMultipleAddEventAliasesPassMerge() {
    let mut container = new_container();

    container
        .register("foo", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("bar", None)
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("cold_event"))]));
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    // Two passes contribute different metadata (like two bundles would)
    AddEventAliasesPass::new(PhpArray::new(), list(&["event"]), PhpArray::new())
        .process(&mut container)
        .unwrap();
    AddEventAliasesPass::new(PhpArray::new(), PhpArray::new(), list(&["cold_event"]))
        .process(&mut container)
        .unwrap();
    process(&mut container).unwrap();

    assert!(has_tag(&container, "foo", "container.hot_path"));
    assert!(has_tag(&container, "bar", "container.no_preload"));
}

#[test]
fn testEventSubscriberUnresolvableClassName() {
    let mut container = new_container();
    container
        .register("foo", Some("%subscriber.class%"))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let error = process(&mut container).unwrap_err();
    assert_eq!(&ErrorKind::ParameterNotFound, error.kind());
    assert!(
        error
            .message()
            .contains("You have requested a non-existent parameter \"subscriber.class\"")
    );
}

#[test]
fn testInvokableEventListener() {
    let mut container = new_container();
    container
        .set_parameter(
            "event_dispatcher.event_aliases",
            Value::Array(map(&[(&aliased_event(), s("aliased_event"))])),
        )
        .unwrap();

    container
        .register("foo", Some(ANONYMOUS_FOO_BAR))
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("foo.bar"))]));
    container
        .register("bar", Some(&ns("InvokableListenerService")))
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("foo.bar"))]));
    container
        .register("baz", Some(&ns("InvokableListenerService")))
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("event"))]));
    container
        .register("zar", Some(ANONYMOUS_FOO_BAR_ZAR))
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("foo.bar_zar"))]));
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    process(&mut container).unwrap();

    assert_calls(
        vec![
            add_listener("foo.bar", "foo", "onFooBar", 0),
            add_listener("foo.bar", "bar", "__invoke", 0),
            add_listener("event", "baz", "onEvent", 0),
            add_listener("foo.bar_zar", "zar", "onFooBarZar", 0),
        ],
        &calls(&container, "event_dispatcher"),
    );
}

#[test]
fn testItThrowsAnExceptionIfTagIsMissingMethodAndClassHasNoValidMethod() {
    let mut container = new_container();

    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("event", s("foo.bar"))]));
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    let error = process(&mut container).unwrap_err();
    assert_invalid_argument(
        &error,
        "None of the \"onFooBar\" or \"__invoke\" methods exist for the service \"foo\". Please define the \"method\" attribute on \"kernel.event_listener\" tags.",
    );
}

/// The attribute passes, then `RegisterListenersPass`.
fn process_autoconfigured(container: &mut ContainerBuilder) {
    AttributeAutoconfigurationPass::new()
        .process(container)
        .unwrap();
    ResolveInstanceofConditionalsPass::new()
        .process(container)
        .unwrap();
    process(container).unwrap();
}

#[test]
fn testTaggedInvokableEventListener() {
    let mut container = create_container_builder();
    container
        .register("foo", Some(&fixture("TaggedInvokableListener")))
        .unwrap()
        .set_autoconfigured(true);
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    process_autoconfigured(&mut container);

    let expected = vec![add_listener(&custom_event(), "foo", "__invoke", 0)];
    let count = expected.len();
    assert_calls(
        expected,
        &first_calls(&calls(&container, "event_dispatcher"), count),
    );
}

#[test]
fn testTaggedMultiEventListener() {
    let mut container = create_container_builder();

    container
        .register("foo", Some(&fixture("TaggedMultiListener")))
        .unwrap()
        .set_autoconfigured(true);
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    process_autoconfigured(&mut container);

    let expected = vec![
        add_listener(&custom_event(), "foo", "onCustomEvent", 0),
        add_listener("foo", "foo", "onFoo", 42),
        add_listener("bar", "foo", "onBarEvent", 0),
        add_listener("baz", "foo", "onBazEvent", 0),
    ];
    let count = expected.len();
    assert_calls(
        expected,
        &first_calls(&calls(&container, "event_dispatcher"), count),
    );
}

#[test]
fn testTaggedMethodUnionTypeEventListener() {
    let mut container = create_container_builder();

    container
        .register("foo", Some(&fixture("TaggedUnionTypeListener")))
        .unwrap()
        .set_autoconfigured(true);
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();

    process_autoconfigured(&mut container);

    let expected = vec![
        add_listener(&custom_event(), "foo", "onUnionEvent", 0),
        add_listener(&dummy_event(), "foo", "onUnionEvent", 0),
    ];
    let count = expected.len();
    assert_calls(
        expected,
        &first_calls(&calls(&container, "event_dispatcher"), count),
    );
}

#[test]
fn testAliasedEventListener() {
    let mut container = new_container();
    let event_aliases = map(&[(&aliased_event(), s("aliased_event"))]);
    container
        .set_parameter(
            "event_dispatcher.event_aliases",
            Value::Array(event_aliases.clone()),
        )
        .unwrap();
    container
        .register("foo", Some(&ns("InvokableListenerService")))
        .unwrap()
        .add_tag(
            "kernel.event_listener",
            tag(&[
                ("event", Value::from(aliased_event())),
                ("method", s("onEvent")),
            ]),
        );
    container
        .register("bar", Some(&ns("InvokableListenerService")))
        .unwrap()
        .add_tag(
            "kernel.event_listener",
            tag(&[
                ("event", Value::from(custom_event())),
                ("method", s("onEvent")),
            ]),
        );
    container.register("event_dispatcher", None).unwrap();

    let custom_event_alias = map(&[(&custom_event(), s("custom_event"))]);
    AddEventAliasesPass::new(custom_event_alias.clone(), PhpArray::new(), PhpArray::new())
        .process(&mut container)
        .unwrap();

    process(&mut container).unwrap();

    assert!(container.has_parameter("event_dispatcher.event_aliases"));
    // assertSame(array_merge($eventAliases, $customEventAlias), ...)
    let mut merged = event_aliases;
    for (key, value) in custom_event_alias.iter() {
        merged.insert(key.clone(), value.clone());
    }
    assert!(
        Value::Array(merged).identical(
            &container
                .get_parameter("event_dispatcher.event_aliases")
                .unwrap()
        )
    );

    assert_calls(
        vec![
            add_listener("aliased_event", "foo", "onEvent", 0),
            add_listener("custom_event", "bar", "onEvent", 0),
        ],
        &calls(&container, "event_dispatcher"),
    );
}

#[test]
fn testOmitEventNameOnTypedListener() {
    let mut container = new_container();
    container
        .set_parameter(
            "event_dispatcher.event_aliases",
            Value::Array(map(&[(&aliased_event(), s("aliased_event"))])),
        )
        .unwrap();
    container
        .register("foo", Some(&ns("TypedListener")))
        .unwrap()
        .add_tag("kernel.event_listener", tag(&[("method", s("onEvent"))]));
    container
        .register("bar", Some(&ns("TypedListener")))
        .unwrap()
        .add_tag("kernel.event_listener", PhpArray::new());
    container.register("event_dispatcher", None).unwrap();

    process(&mut container).unwrap();

    assert_calls(
        vec![
            add_listener(&custom_event(), "foo", "onEvent", 0),
            add_listener("aliased_event", "bar", "__invoke", 0),
        ],
        &calls(&container, "event_dispatcher"),
    );
}

fn assert_missing_event(class: &str, attributes: PhpArray) {
    let mut container = new_container();
    container
        .register("foo", Some(class))
        .unwrap()
        .add_tag("kernel.event_listener", attributes);
    container.register("event_dispatcher", None).unwrap();

    let error = process(&mut container).unwrap_err();
    assert_invalid_argument(
        &error,
        "Service \"foo\" must define the \"event\" attribute on \"kernel.event_listener\" tags.",
    );
}

#[test]
fn testOmitEventNameOnUntypedListener() {
    assert_missing_event(
        &ns("InvokableListenerService"),
        tag(&[("method", s("onEvent"))]),
    );
}

#[test]
fn testOmitEventNameAndMethodOnUntypedListener() {
    assert_missing_event(&ns("InvokableListenerService"), PhpArray::new());
}

#[test]
fn testOmitEventNameAndMethodOnGenericListener() {
    assert_missing_event(&ns("GenericListener"), PhpArray::new());
}

#[test]
fn testOmitEventNameOnSubscriber() {
    let mut container = new_container();
    container
        .register("subscriber", Some(&ns("IncompleteSubscriber")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new())
        .add_tag("kernel.event_listener", PhpArray::new())
        .add_tag(
            "kernel.event_listener",
            tag(&[("event", s("bar")), ("method", s("onBar"))]),
        );
    container.register("event_dispatcher", None).unwrap();

    process(&mut container).unwrap();

    assert_calls(
        vec![
            add_listener("bar", "subscriber", "onBar", 0),
            add_listener("foo", "subscriber", "onFoo", 0),
        ],
        &calls(&container, "event_dispatcher"),
    );
}

/// A container whose registry has this package's classes, the fixtures
/// and the two decorators, built by `ServicesBundle`.
fn services_bundle_container() -> ContainerBuilder {
    let mut r = (*registry()).clone();
    php2rs_rustfony_event_dispatcher::dependency_injection::register_classes(&mut r);
    r.add_class(
        ClassMetadata::class(&ns("DecoratingListener"))
            .with_method(
                method("__construct").with_parameters(vec![ParameterMetadata::new(
                    "inner",
                    Some(&fixture("TaggedInvokableListener")),
                )]),
            )
            .with_method(typed_method("__invoke", &custom_event())),
    );
    r.add_class(
        subscriber(
            &ns("SubscribingDecorator"),
            map(&[("some_event", s("onSomeEvent"))]),
        )
        .with_method(
            method("__construct")
                .with_parameters(vec![ParameterMetadata::new("inner", Some("object"))]),
        )
        .with_method(method("onSomeEvent")),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(r));
    ServicesBundle::bundle().build(&mut container).unwrap();
    container
}

/// The services of the `addListener()` calls on `event_dispatcher`.
fn listener_ids(container: &ContainerBuilder) -> Vec<String> {
    let mut listeners = Vec::new();
    for call in calls(container, "event_dispatcher").values() {
        let call = call.as_array().unwrap();
        if call.get(&Key::Int(0)) != Some(&s("addListener")) {
            continue;
        }
        let arguments = call.get(&Key::Int(1)).and_then(Value::as_array).unwrap();
        let listener = arguments
            .get(&Key::Int(1))
            .and_then(Value::as_array)
            .unwrap();
        let closure =
            ServiceClosureArgument::from_value(listener.get(&Key::Int(0)).unwrap()).unwrap();
        let value = closure.values().get(&Key::Int(0)).cloned().unwrap();
        listeners.push(Reference::from_value(&value).unwrap().to_string());
    }
    listeners
}

#[test]
fn testDecoratingAListenerRegistersTheDecoratorAsListener() {
    let mut container = services_bundle_container();

    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap()
        .set_public(true);
    container
        .register("listener", Some(&fixture("TaggedInvokableListener")))
        .unwrap()
        .set_public(true)
        .add_tag(
            "kernel.event_listener",
            tag(&[("event", Value::from(custom_event()))]),
        );
    container
        .register("decorator", Some(&ns("DecoratingListener")))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Value::from(Reference::new(
            "decorator.inner",
        ))]))
        .set_decorated_service(Some("listener"), None, 0, InvalidBehavior::Exception)
        .unwrap();

    container.compile(false).unwrap();

    assert_eq!(vec!["decorator".to_string()], listener_ids(&container));
}

#[test]
fn testDecoratorThatIsAlsoAnEventSubscriberStaysRegistered() {
    let mut container = services_bundle_container();
    container
        .register_for_autoconfiguration(EVENT_SUBSCRIBER_INTERFACE)
        .add_tag("kernel.event_subscriber", PhpArray::new());

    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap()
        .set_public(true);
    container.register("decorated", Some("stdClass")).unwrap();
    container
        .register("decorator", Some(&ns("SubscribingDecorator")))
        .unwrap()
        .set_autoconfigured(true)
        .set_public(true)
        .set_arguments(PhpArray::list([Value::from(Reference::new(
            "decorator.inner",
        ))]))
        .set_decorated_service(Some("decorated"), None, 0, InvalidBehavior::Exception)
        .unwrap();

    container.compile(false).unwrap();

    assert_eq!(vec!["decorator".to_string()], listener_ids(&container));
}

/// `$container->register($id, $class)->addTag('kernel.event_listener',
/// ['event' => $event, 'method' => 'onEvent'] + $attributes)`.
fn listener(
    container: &mut ContainerBuilder,
    id: &str,
    event: &str,
    attributes: &[(&str, Value)],
) -> Definition {
    let mut tagged = tag(&[("event", s(event)), ("method", s("onEvent"))]);
    for (name, value) in attributes {
        tagged.insert(*name, value.clone());
    }
    let definition = container
        .register(id, Some(&ns("InvokableListenerService")))
        .unwrap();
    definition.add_tag("kernel.event_listener", tagged);
    definition
}

fn event_subscriber(container: &mut ContainerBuilder, id: &str, class: &str) {
    container
        .register(id, Some(&ns(class)))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
}

/// A container with the `event_dispatcher` service.
fn with_dispatcher() -> ContainerBuilder {
    let mut container = new_container();
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();
    container
}

/// `getListenerCalls()`: event, service id and priority.
fn listener_calls(container: &ContainerBuilder, dispatcher: &str) -> Vec<(String, String, i64)> {
    let mut found = Vec::new();
    for call in calls(container, dispatcher).values() {
        let call = call.as_array().unwrap();
        if call.get(&Key::Int(0)) != Some(&s("addListener")) {
            continue;
        }
        let arguments = call.get(&Key::Int(1)).and_then(Value::as_array).unwrap();
        let callable = arguments
            .get(&Key::Int(1))
            .and_then(Value::as_array)
            .unwrap();
        let closure =
            ServiceClosureArgument::from_value(callable.get(&Key::Int(0)).unwrap()).unwrap();
        let Some(Value::Int(priority)) = arguments.get(&Key::Int(2)) else {
            panic!("no priority: {arguments:?}");
        };
        found.push((
            arguments
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            Reference::from_value(&closure.value()).unwrap().to_string(),
            *priority,
        ));
    }
    found
}

fn assert_listener_calls(container: &ContainerBuilder, expected: &[(&str, &str, i64)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|&(event, id, priority)| (event.to_owned(), id.to_owned(), priority))
        .collect();
    assert_eq!(expected, listener_calls(container, "event_dispatcher"));
}

fn assert_refused(container: &mut ContainerBuilder, message: &str) {
    let error = process(container).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, error.kind());
    assert!(error.message().contains(message), "{}", error.message());
}

#[test]
fn testListenersWithoutConstraintsAreRegisteredInTagOrder() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[]);
    listener(&mut container, "b", "foo", &[("priority", Value::Int(10))]);
    listener(&mut container, "c", "foo", &[]);

    process(&mut container).unwrap();

    assert_calls(
        vec![
            add_listener("foo", "a", "onEvent", 0),
            add_listener("foo", "b", "onEvent", 10),
            add_listener("foo", "c", "onEvent", 0),
        ],
        &calls(&container, "event_dispatcher"),
    );
}

#[test]
fn testABeforeConstraintReordersListenersOfTheSamePriority() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[]);
    listener(&mut container, "b", "foo", &[]);
    listener(&mut container, "c", "foo", &[("before", s("a"))]);

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[("foo", "c", 0), ("foo", "a", 0), ("foo", "b", 0)],
    );
}

#[test]
fn testAListenerCanBeInsertedBetweenTwoOthers() {
    let mut container = with_dispatcher();
    listener(&mut container, "b", "foo", &[]);
    listener(&mut container, "x", "bar", &[]);
    listener(&mut container, "c", "foo", &[]);
    listener(
        &mut container,
        "e",
        "foo",
        &[("after", s("b")), ("before", s("c"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("foo", "b", 0),
            ("bar", "x", 0),
            ("foo", "e", 0),
            ("foo", "c", 0),
        ],
    );
}

#[test]
fn testAConstraintRaisesThePriorityOfTheConstrainedListener() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[("priority", Value::Int(10))]);
    listener(&mut container, "b", "foo", &[("before", s("a"))]);
    listener(&mut container, "d", "foo", &[("priority", Value::Int(5))]);

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[("foo", "b", 10), ("foo", "a", 10), ("foo", "d", 5)],
    );
}

#[test]
fn testAServiceIdOutranksTheClassOfAnotherListener() {
    let mut container = with_dispatcher();
    let invokable = ns("InvokableListenerService");
    listener(&mut container, "impl", "event", &[]);
    let on_event = tag(&[("event", s("event")), ("method", s("onEvent"))]);
    container
        .register(&invokable, Some(&ns("ListenerService")))
        .unwrap()
        .add_tag("kernel.event_listener", on_event.clone());
    let mut before = on_event;
    before.insert("before", s(&invokable));
    container
        .register("a", Some(&ns("ListenerService")))
        .unwrap()
        .add_tag("kernel.event_listener", before);

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "impl", 0),
            ("event", "a", 0),
            ("event", &invokable, 0),
        ],
    );
}

#[test]
fn testConstraintsTargetingAnUnknownListenerAreIgnored() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[]);
    listener(
        &mut container,
        "b",
        "foo",
        &[("after", s("from_a_bundle_that_is_not_installed"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("foo", "a", 0), ("foo", "b", 0)]);
}

#[test]
fn testAListenerCanBeOrderedAfterASubscriber() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "event", &[("after", s("subscriber"))]);
    event_subscriber(&mut container, "subscriber", "SubscriberService");

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("event", "subscriber", 0), ("event", "a", 0)]);
}

#[test]
fn testAConstraintCanTargetAClass() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "a",
        "event",
        &[("after", s(&ns("SubscriberService")))],
    );
    event_subscriber(&mut container, "subscriber", "SubscriberService");

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("event", "subscriber", 0), ("event", "a", 0)]);
}

#[test]
fn testAConstraintCanTargetAnAliasOfAListener() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "debug.firewall",
        "event",
        &[("priority", Value::Int(8))],
    );
    container.set_alias("firewall", "debug.firewall").unwrap();
    container.set_alias("app.firewall", "firewall").unwrap();
    listener(&mut container, "a", "event", &[("before", s("firewall"))]);
    listener(
        &mut container,
        "b",
        "event",
        &[("before", s("app.firewall"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "a", 8),
            ("event", "b", 8),
            ("event", "debug.firewall", 8),
        ],
    );
}

#[test]
fn testAMethodTargetCanUseAnAliasOfAListener() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "debug.firewall",
        "event",
        &[("priority", Value::Int(8))],
    );
    container.set_alias("firewall", "debug.firewall").unwrap();
    listener(
        &mut container,
        "a",
        "event",
        &[("before", s("firewall::onEvent"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[("event", "a", 8), ("event", "debug.firewall", 8)],
    );
}

#[test]
fn testAMethodTargetOnAnAliasOfAKnownListenerMustExist() {
    let mut container = with_dispatcher();
    listener(&mut container, "debug.firewall", "event", &[]);
    container.set_alias("firewall", "debug.firewall").unwrap();
    listener(
        &mut container,
        "a",
        "event",
        &[("before", s("firewall::onRequest"))],
    );

    assert_refused(
        &mut container,
        "Invalid \"before\" constraint on listener \"a\": \"firewall\" does not listen to event \"event\" with method \"onRequest\".",
    );
}

#[test]
fn testAConstraintOnADeprecatedAliasTriggersItsDeprecation() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "firewall",
        "event",
        &[("priority", Value::Int(8))],
    );
    container
        .set_alias("old", "firewall")
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%alias_id%\" alias is deprecated.",
        )
        .unwrap();
    listener(
        &mut container,
        "a",
        "event",
        &[("before", s("old::onEvent"))],
    );

    let triggered = deprecations(|| process(&mut container).unwrap());

    assert_eq!(
        vec![
            "Since vendor/pkg 1.0: The \"old\" alias is deprecated. It is being referenced by the \"before\" constraint of the \"a\" service."
        ],
        triggered
    );
    assert_listener_calls(&container, &[("event", "a", 8), ("event", "firewall", 8)]);
}

#[test]
fn testAConstraintOfADeprecatedListenerOnADeprecatedAliasTriggersNoDeprecation() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "firewall",
        "event",
        &[("priority", Value::Int(8))],
    );
    container
        .set_alias("old", "firewall")
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%alias_id%\" alias is deprecated.",
        )
        .unwrap();
    listener(&mut container, "a", "event", &[("after", s("old"))])
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%service_id%\" service is deprecated.",
        )
        .unwrap();

    let triggered = deprecations(|| process(&mut container).unwrap());

    assert!(triggered.is_empty(), "{triggered:?}");
    assert_listener_calls(&container, &[("event", "firewall", 8), ("event", "a", 0)]);
}

#[test]
fn testAConstraintCanTargetADecoratedListener() {
    let mut container = services_bundle_container();
    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap()
        .set_public(true);
    listener(
        &mut container,
        "listener",
        "event",
        &[("priority", Value::Int(8))],
    );
    container
        .register("decorator", Some(&ns("InvokableListenerService")))
        .unwrap()
        .set_public(true)
        .set_decorated_service(Some("listener"), None, 0, InvalidBehavior::Exception)
        .unwrap();
    listener(&mut container, "a", "event", &[("before", s("listener"))]).set_public(true);

    container.compile(false).unwrap();

    assert_listener_calls(&container, &[("event", "a", 8), ("event", "decorator", 8)]);
}

#[test]
fn testSeveralRegistrationsOfTheSameServiceKeepTheirOwnPlace() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "a",
        "event",
        &[("priority", Value::Int(-200)), ("before", s("b"))],
    );
    listener(&mut container, "b", "event", &[]);
    event_subscriber(&mut container, "subscriber", "MultiPrioritySubscriber");

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "subscriber", 100),
            ("event", "subscriber", -100),
            ("event", "a", -200),
            ("event", "b", -200),
        ],
    );
}

#[test]
fn testConstraintsAreScopedToTheirDispatcher() {
    let mut container = with_dispatcher();
    container
        .register("other_dispatcher", Some("stdClass"))
        .unwrap();
    listener(
        &mut container,
        "a",
        "foo",
        &[("dispatcher", s("other_dispatcher"))],
    );
    listener(&mut container, "b", "foo", &[("before", s("a"))]);
    listener(&mut container, "c", "foo", &[]);

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("foo", "b", 0), ("foo", "c", 0)]);
    assert_eq!(
        vec![("foo".to_owned(), "a".to_owned(), 0)],
        listener_calls(&container, "other_dispatcher")
    );
}

#[test]
fn testCyclicConstraintsAreReported() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[("before", s("b"))]);
    listener(&mut container, "b", "foo", &[("before", s("a"))]);

    assert_refused(
        &mut container,
        "Cannot order the listeners of event \"foo\": cycle detected in the \"before\"/\"after\" constraints: \"a\" -> \"b\" -> \"a\".",
    );
}

#[test]
fn testBeforeAndAfterAreReadFromTheAttribute() {
    let mut container = create_container_builder();
    container
        .register("event_dispatcher", Some("stdClass"))
        .unwrap();
    listener(&mut container, "a", "foo", &[]);
    container
        .register("b", Some(&ns("OrderedListener")))
        .unwrap()
        .set_autoconfigured(true);

    AttributeAutoconfigurationPass::default()
        .process(&mut container)
        .unwrap();
    ResolveInstanceofConditionalsPass
        .process(&mut container)
        .unwrap();
    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("foo", "b", 0), ("foo", "a", 0)]);
}

#[test]
fn testAConstraintCanTargetASingleMethodOfAListener() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "MultiPrioritySubscriber");
    listener(&mut container, "a", "event", &[("after", s("sub::onLate"))]);

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "sub", 100),
            ("event", "sub", -100),
            ("event", "a", -100),
        ],
    );
}

#[test]
fn testTargetingTheWholeServiceOutranksAllOfItsMethods() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "MultiPrioritySubscriber");
    listener(&mut container, "a", "event", &[("before", s("sub"))]);

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "a", 100),
            ("event", "sub", 100),
            ("event", "sub", -100),
        ],
    );
}

#[test]
fn testAMethodTargetCanUseTheClassName() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "MultiPrioritySubscriber");
    listener(
        &mut container,
        "a",
        "event",
        &[(
            "after",
            s(&format!("{}::onLate", ns("MultiPrioritySubscriber"))),
        )],
    );

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "sub", 100),
            ("event", "sub", -100),
            ("event", "a", -100),
        ],
    );
}

#[test]
fn testAMethodTargetOnAKnownListenerMustExist() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "MultiPrioritySubscriber");
    listener(&mut container, "a", "event", &[("before", s("sub::onLat"))]);

    assert_refused(
        &mut container,
        "Invalid \"before\" constraint on listener \"a\": \"sub\" does not listen to event \"event\" with method \"onLat\".",
    );
}

#[test]
fn testAMethodTargetOnAnAbsentServiceIsIgnored() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "a",
        "event",
        &[("before", s("from_an_absent_bundle::onWhatever"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("event", "a", 0)]);
}

#[test]
fn testAMethodTargetResolvesAgainstASubscriberUsingNamedKeys() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "NamedKeysSubscriber");
    listener(&mut container, "a", "event", &[("after", s("sub::onLate"))]);

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "sub", 100),
            ("event", "sub", -100),
            ("event", "a", -100),
        ],
    );
}

#[test]
fn testAnExplicitPriorityIsNeverRewritten() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[("priority", Value::Int(10))]);
    listener(
        &mut container,
        "b",
        "foo",
        &[("priority", Value::Int(10)), ("before", s("a"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("foo", "b", 10), ("foo", "a", 10)]);
}

#[test]
fn testAConstraintContradictingAnExplicitPriorityIsReported() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[("priority", Value::Int(10))]);
    listener(
        &mut container,
        "b",
        "foo",
        &[("priority", Value::Int(0)), ("before", s("a"))],
    );

    assert_refused(
        &mut container,
        "Cannot order the listeners of event \"foo\": the priority of \"b\" (0) contradicts its \"before\" constraint on \"a\" (10): raise it to 10 or more, remove it, or drop the constraint.",
    );
}

#[test]
fn testASubscriberWithoutPriorityIsPlacedByTheConstraintsOfOthers() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "a",
        "event",
        &[("priority", Value::Int(10)), ("after", s("subscriber"))],
    );
    event_subscriber(&mut container, "subscriber", "SubscriberService");

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[("event", "subscriber", 10), ("event", "a", 10)],
    );
}

#[test]
fn testTheAttributeWithoutPriorityLeavesTheListenerFree() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "foo", &[("priority", Value::Int(10))]);
    listener(
        &mut container,
        "b",
        "foo",
        &[("priority", Value::Null), ("before", s("a"))],
    );

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("foo", "b", 10), ("foo", "a", 10)]);
}

#[test]
fn testAContradictionNamesTheTargetedListener() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "MultiPrioritySubscriber");
    listener(
        &mut container,
        "a",
        "event",
        &[("priority", Value::Int(0)), ("before", s("sub::onEarly"))],
    );

    assert_refused(
        &mut container,
        "the priority of \"a\" (0) contradicts its \"before\" constraint on \"sub\" (100)",
    );
}

#[test]
fn testAContradictionNamesTheTargetedMethodWhenItIsNotTheFirstOne() {
    let mut container = with_dispatcher();
    event_subscriber(&mut container, "sub", "MultiPrioritySubscriber");
    listener(
        &mut container,
        "a",
        "event",
        &[("priority", Value::Int(10)), ("after", s("sub::onLate"))],
    );

    assert_refused(
        &mut container,
        "the priority of \"a\" (10) contradicts its \"after\" constraint on \"sub::onLate\" (-100): lower it to -100 or less",
    );
}

#[test]
fn testASubscriberCanDeclareConstraintsWithNamedKeys() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "a",
        "event",
        &[("priority", Value::Int(10))],
    );
    event_subscriber(&mut container, "sub", "DeclaringSubscriber");

    process(&mut container).unwrap();

    assert_listener_calls(&container, &[("event", "sub", 10), ("event", "a", 10)]);
}

#[test]
fn testASubscriberCanDeclareConstraintsInTheListForm() {
    let mut container = with_dispatcher();
    listener(&mut container, "a", "event", &[("priority", Value::Int(0))]);
    listener(
        &mut container,
        "b",
        "event",
        &[("priority", Value::Int(-5))],
    );
    event_subscriber(&mut container, "sub", "DeclaringListSubscriber");

    process(&mut container).unwrap();

    assert_listener_calls(
        &container,
        &[
            ("event", "sub", 100),
            ("event", "a", 0),
            ("event", "b", -5),
            ("event", "sub", -5),
        ],
    );
}

#[test]
fn testASubscriberConstraintContradictingItsPriorityIsReported() {
    let mut container = with_dispatcher();
    listener(
        &mut container,
        "a",
        "event",
        &[("priority", Value::Int(10))],
    );
    event_subscriber(&mut container, "sub", "PinnedDeclaringSubscriber");

    assert_refused(
        &mut container,
        "the priority of \"sub\" (0) contradicts its \"before\" constraint on \"a\" (10)",
    );
}

// ----- beyond the upstream tests -----

/// The expected calls do not match another service's listener.
#[test]
fn assertCallsComparesTheReference() {
    let mut builder = new_container();
    builder.register("event_dispatcher", None).unwrap();
    builder
        .register("my_event_subscriber", Some(&ns("SubscriberService")))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    process(&mut builder).unwrap();

    let expected = Value::Array(PhpArray::list([add_listener(
        "event", "other", "onEvent", 0,
    )]));
    assert!(!phpunit_equals(
        &expected,
        &Value::Array(calls(&builder, "event_dispatcher"))
    ));
}

/// Subscriber shapes: `['m', $priority]`, `[['m1', $p], ['m2']]`, the
/// `dispatcher` tag attribute, and a subscriber whose metadata has no
/// return value.
#[test]
fn subscriberShapesAndDispatchers() {
    let mut r = (*registry()).clone();
    let mut events = PhpArray::new();
    events.insert("a", Value::Array(PhpArray::list([s("onA"), Value::Int(5)])));
    events.insert(
        "b",
        Value::Array(PhpArray::list([
            Value::Array(PhpArray::list([s("onB1"), s("7")])),
            Value::Array(PhpArray::list([s("onB2")])),
        ])),
    );
    r.add_class(subscriber("ShapedSubscriber", events));
    r.add_class(
        ClassMetadata::class("UnknownSubscriber")
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_method(method("getSubscribedEvents").with_static(true)),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(r));
    container.register("event_dispatcher", None).unwrap();
    container.register("other_dispatcher", None).unwrap();
    container
        .register("shaped", Some("ShapedSubscriber"))
        .unwrap()
        .add_tag(
            "kernel.event_subscriber",
            tag(&[("dispatcher", s("other_dispatcher"))]),
        );

    process(&mut container).unwrap();

    assert!(calls(&container, "event_dispatcher").is_empty());
    assert_calls(
        vec![
            add_listener("a", "shaped", "onA", 5),
            add_listener("b", "shaped", "onB1", 7),
            add_listener("b", "shaped", "onB2", 0),
        ],
        &calls(&container, "other_dispatcher"),
    );

    container
        .register("unknown", Some("UnknownSubscriber"))
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());
    let error = process(&mut container).unwrap_err();
    assert_eq!(&ErrorKind::Logic, error.kind());
}

/// The method name built from the event name.
#[test]
fn listenerMethodFromEventName() {
    let mut container = new_container();
    container
        .register("foo", None)
        .unwrap()
        .add_tag(
            "kernel.event_listener",
            tag(&[("event", s("kernel.view_2x-foo"))]),
        )
        .add_tag("kernel.event_listener", tag(&[("event", s("1abc.Déf"))]));
    container.register("event_dispatcher", None).unwrap();

    process(&mut container).unwrap();

    assert_calls(
        vec![
            add_listener("kernel.view_2x-foo", "foo", "onKernelView2xFoo", 0),
            add_listener("1abc.Déf", "foo", "on1abcDF", 0),
        ],
        &calls(&container, "event_dispatcher"),
    );
}

/// No `event_dispatcher` definition or alias: nothing is done.
#[test]
fn withoutEventDispatcher() {
    let mut container = new_container();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_abstract(true)
        .add_tag("kernel.event_listener", PhpArray::new());
    process(&mut container).unwrap();
}

/// `#[AsEventListener]` arguments: positional, named, coerced, refused.
#[test]
fn asEventListenerArguments() {
    let attribute = |arguments: PhpArray| AttributeMetadata {
        class: AsEventListener::CLASS.to_string(),
        arguments,
    };
    let positional =
        AsEventListener::from_attribute(&attribute(PhpArray::list([s("e"), Value::Null, s("3")])))
            .unwrap();
    assert_eq!(
        AsEventListener {
            event: Some("e".to_string()),
            method: None,
            priority: Some(3),
            dispatcher: None,
            before: Value::Null,
            after: Value::Null,
        },
        positional
    );

    let error = AsEventListener::from_attribute(&attribute(map(&[("nope", s("x"))]))).unwrap_err();
    assert_eq!("Unknown named parameter $nope", error.message());

    let error = AsEventListener::from_attribute(&attribute(map(&[(
        "priority",
        Value::Array(PhpArray::new()),
    )])))
    .unwrap_err();
    assert_eq!(&ErrorKind::Other("TypeError".to_string()), error.kind());
}

/// The class of a recorded registry has `getSubscribedEvents()` without
/// its answer: `declare_subscriber()` gives the answer to that method.
#[test]
fn declare_subscriber_gives_a_known_method_its_answer() {
    const CLASS: &str = "App\\Subscriber";
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(CLASS)
            .with_method(MethodMetadata::public("getSubscribedEvents").with_static(true)),
    );

    declare_subscriber(
        &mut registry,
        CLASS,
        [("event", Subscription::Method("onEvent"))],
    );

    let class = registry.class(CLASS).unwrap();
    let answers: Vec<_> = class
        .methods
        .iter()
        .filter(|method| method.name == "getSubscribedEvents")
        .map(|method| method.returns.clone())
        .collect();
    assert_eq!(
        vec![Some(Value::Array(php_array!["event" => "onEvent"]))],
        answers
    );
}
