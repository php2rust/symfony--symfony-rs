//! CompileListenersPassTest.php at symfony/event-dispatcher v8.2.1. Names
//! and assertions are PHPUnit's.
//!
//! Upstream: symfony/event-dispatcher Tests/DependencyInjection/CompileListenersPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_event_dispatcher::CompiledEventDispatcher;
use php2rs_rustfony_event_dispatcher::dependency_injection::{
    CompileListenersPass, register_classes,
};
use symfony_dependency_injection::argument::{ServiceClosureArgument, ServiceLocatorArgument};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const DECORATING_DISPATCHER: &str =
    "Symfony\\Component\\EventDispatcher\\Tests\\DependencyInjection\\DecoratingDispatcher";
const TAG: &str = "event_dispatcher.dispatcher";

fn new_container() -> ContainerBuilder {
    let mut classes = ClassRegistry::new();
    register_classes(&mut classes);
    let mut decorating = ClassMetadata::class(DECORATING_DISPATCHER);
    decorating.parent = Some(EVENT_DISPATCHER.to_owned());
    classes.add_class(decorating);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
}

/// `$container->register('event_dispatcher', $class)->addTag(...)`.
fn dispatcher(container: &mut ContainerBuilder, class: &str) -> Definition {
    let definition = container.register("event_dispatcher", Some(class)).unwrap();
    definition.add_tag(TAG, PhpArray::new());
    definition
}

fn listener(id: &str) -> Value {
    Value::from(PhpArray::list([
        ServiceClosureArgument::new(Value::from(Reference::new(id))).to_value(),
        Value::from("onEvent"),
    ]))
}

fn call(definition: &Definition, method: &str, arguments: impl IntoIterator<Item = Value>) {
    definition
        .add_method_call(method, PhpArray::list(arguments), false)
        .unwrap();
}

fn add_listener(definition: &Definition, event: &str, id: &str, priority: Option<i64>) {
    let arguments = [Value::from(event), listener(id)]
        .into_iter()
        .chain(priority.map(Value::Int));
    call(definition, "addListener", arguments);
}

fn process(container: &mut ContainerBuilder) {
    CompileListenersPass.process(container).unwrap();
}

fn log(container: &mut ContainerBuilder) -> Vec<String> {
    container.get_compiler().get_log().to_vec()
}

fn assert_class(expected: &str, definition: &Definition) {
    assert_eq!(Some(expected.to_owned()), definition.class());
}

#[test]
fn testTheListenersBecomeAMapSortedByPriority() {
    let mut container = new_container();
    let definition = dispatcher(&mut container, EVENT_DISPATCHER);
    add_listener(&definition, "foo", "low", Some(-10));
    add_listener(&definition, "foo", "first", None);
    add_listener(&definition, "bar", "high", Some(10));
    add_listener(&definition, "foo", "second", None);

    process(&mut container);

    assert_class(CompiledEventDispatcher::CLASS, &definition);
    assert!(definition.method_calls().is_empty());

    let arguments = definition.arguments();

    let on_event = |id: &str| php_array![id, "onEvent"];
    let expected = php_array![
        "foo" => php_array![
            0 => php_array![on_event("first"), on_event("second")],
            -10 => php_array![on_event("low")],
        ],
        "bar" => php_array![10 => php_array![on_event("high")]],
    ];
    assert!(
        arguments
            .get(&Key::Int(0))
            .unwrap()
            .identical(&Value::from(expected)),
        "{arguments:?}"
    );
    let locator = ServiceLocatorArgument::from_value(arguments.get(&Key::Int(1)).unwrap()).unwrap();
    let ids: Vec<Key> = locator.values().keys().cloned().collect();
    assert_eq!(
        ["low", "first", "high", "second"].map(Key::from).to_vec(),
        ids
    );
}

#[test]
fn testAListenerThatIsNotAServiceLeavesTheDispatcherAlone() {
    let mut container = new_container();
    let definition = dispatcher(&mut container, EVENT_DISPATCHER);
    add_listener(&definition, "foo", "foo", None);
    call(
        &definition,
        "addListener",
        [Value::from("foo"), Value::from("strlen")],
    );

    process(&mut container);

    assert_class(EVENT_DISPATCHER, &definition);
    assert_eq!(2, definition.method_calls().len());
    assert!(definition.arguments().is_empty());
    assert_eq!(
        vec![format!(
            "{}: Not compiling the listeners of \"event_dispatcher\": one of them is not a lazy service.",
            CompileListenersPass::CLASS
        )],
        log(&mut container)
    );
}

#[test]
fn testACallOtherThanAddListenerLeavesTheDispatcherAlone() {
    for (method, argument) in [
        ("addSubscriber", Value::from(Reference::new("subscriber"))),
        ("setSomething", Value::from("value")),
    ] {
        let mut container = new_container();
        let definition = dispatcher(&mut container, EVENT_DISPATCHER);
        add_listener(&definition, "foo", "foo", None);
        call(&definition, method, [argument]);

        process(&mut container);

        assert_class(EVENT_DISPATCHER, &definition);
        assert_eq!(2, definition.method_calls().len());
        assert_eq!(
            vec![format!(
                "{}: Not compiling the listeners of \"event_dispatcher\": \"{method}()\" is called on it.",
                CompileListenersPass::CLASS
            )],
            log(&mut container)
        );
    }
}

#[test]
fn testADispatcherOfAnotherClassIsLeftAlone() {
    let mut container = new_container();
    let definition = dispatcher(&mut container, DECORATING_DISPATCHER);
    add_listener(&definition, "foo", "foo", None);

    process(&mut container);

    assert_class(DECORATING_DISPATCHER, &definition);
    assert_eq!(1, definition.method_calls().len());
}

#[test]
fn testTheListenersOfADecoratedDispatcherAreCompiledIntoTheDecoratedOne() {
    let mut container = new_container();
    let inner = container
        .register("event_dispatcher.inner", Some(EVENT_DISPATCHER))
        .unwrap();
    let definition = dispatcher(&mut container, DECORATING_DISPATCHER);
    definition.add_argument(Reference::new("event_dispatcher.inner"));
    definition.set_inner_service_id(Some("event_dispatcher.inner"));
    add_listener(&definition, "foo", "foo", None);

    process(&mut container);

    assert_class(DECORATING_DISPATCHER, &definition);
    assert!(definition.method_calls().is_empty());
    assert_class(CompiledEventDispatcher::CLASS, &inner);
    let expected = php_array!["foo" => php_array![0 => php_array![php_array!["foo", "onEvent"]]]];
    assert!(
        inner
            .arguments()
            .get(&Key::Int(0))
            .unwrap()
            .identical(&Value::from(expected))
    );
}

#[test]
fn testADecoratedDispatcherThatIsCalledIsLeftAlone() {
    let mut container = new_container();
    let inner = container
        .register("event_dispatcher.inner", Some(EVENT_DISPATCHER))
        .unwrap();
    call(&inner, "setSomething", [Value::from("value")]);
    let definition = dispatcher(&mut container, DECORATING_DISPATCHER);
    definition.set_inner_service_id(Some("event_dispatcher.inner"));
    add_listener(&definition, "foo", "foo", None);

    process(&mut container);

    assert_class(EVENT_DISPATCHER, &inner);
    assert_eq!(1, definition.method_calls().len());
    assert_eq!(
        vec![format!(
            "{}: Not compiling the listeners of \"event_dispatcher\": \"setSomething()\" is called on \"event_dispatcher.inner\".",
            CompileListenersPass::CLASS
        )],
        log(&mut container)
    );
}

#[test]
fn testADispatcherThatAlreadyHasArgumentsIsLeftAlone() {
    let mut container = new_container();
    let definition = dispatcher(&mut container, EVENT_DISPATCHER);
    definition.add_argument("something");
    add_listener(&definition, "foo", "foo", None);

    process(&mut container);

    assert_class(EVENT_DISPATCHER, &definition);
    assert_eq!(1, definition.method_calls().len());
}

#[test]
fn testADispatcherWithoutListenersIsLeftAlone() {
    let mut container = new_container();
    let definition = dispatcher(&mut container, EVENT_DISPATCHER);

    process(&mut container);

    assert_class(EVENT_DISPATCHER, &definition);
    assert!(definition.arguments().is_empty());
}
