//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\RegisterEventListenersAndSubscribersPassTest.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/RegisterEventListenersAndSubscribersPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterEventListenersAndSubscribersPass;
use rstest::{fixture, rstest};
use symfony_dependency_injection::argument::Argument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

/// `ContainerAwareEventManager::class`.
const CONTAINER_AWARE_EVENT_MANAGER: &str = "Symfony\\Bridge\\Doctrine\\ContainerAwareEventManager";

/// `ServiceLocator::class`.
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

/// `process($container)`.
fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterEventListenersAndSubscribersPass::new(
        "doctrine.connections",
        "doctrine.dbal.%s_connection.event_manager",
        "doctrine",
    )
    .process(container)
}

/// `createBuilder($multipleConnections)`.
fn create_builder(multiple_connections: bool) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();

    let mut connections = php_array!["default" => "doctrine.dbal.default_connection"];

    container
        .register(
            "doctrine.dbal.default_connection.event_manager",
            Some(CONTAINER_AWARE_EVENT_MANAGER),
        )
        .unwrap()
        .add_argument(Reference::new("service_container"));
    container
        .register("doctrine.dbal.default_connection", Some("stdClass"))
        .unwrap();

    if multiple_connections {
        container
            .register(
                "doctrine.dbal.second_connection.event_manager",
                Some(CONTAINER_AWARE_EVENT_MANAGER),
            )
            .unwrap()
            .add_argument(Reference::new("service_container"));
        container
            .register("doctrine.dbal.second_connection", Some("stdClass"))
            .unwrap();
        connections.insert("second", Value::from("doctrine.dbal.second_connection"));
    }

    container
        .set_parameter("doctrine.connections", Value::from(connections))
        .unwrap();

    container
}

#[fixture]
fn container() -> ContainerBuilder {
    create_builder(false)
}

/// `[[$event], $id]`.
fn listener(event: &str, id: &str) -> Value {
    Value::from(php_array![php_array![event], id])
}

/// The service locator argument `$ids`: `[$id => new
/// ServiceClosureArgument(new Reference($id))]`, compared as PHPUnit's
/// `assertEquals()` does (by value, not identity).
fn assert_locator_argument(ids: &[&str], locator: &Definition) {
    let argument = locator.argument(0).unwrap();
    let mut actual = Vec::new();
    for (key, value) in argument.as_array().unwrap().iter() {
        let Some(Argument::ServiceClosure(closure)) = Argument::from_value(value) else {
            panic!("not a ServiceClosureArgument: {value:?}");
        };
        let references: Vec<String> = closure
            .values()
            .values()
            .map(|r| Reference::from_value(r).unwrap().id().to_owned())
            .collect();
        actual.push((
            String::from_utf8_lossy(&key.bytes()).into_owned(),
            references,
        ));
    }
    let expected: Vec<(String, Vec<String>)> = ids
        .iter()
        .map(|id| ((*id).to_owned(), vec![(*id).to_owned()]))
        .collect();
    assert_eq!(expected, actual);
}

/// The definition of the service locator of `event_manager`.
fn locator_definition(container: &ContainerBuilder, event_manager: &Definition) -> Definition {
    let locator = event_manager.argument(0).unwrap();
    let id = Reference::from_value(&locator).unwrap().id().to_owned();
    container.get_definition(&id).unwrap()
}

/// `$definition->addTag('doctrine.event_listener', $attributes)`.
fn tag(definition: &Definition, attributes: PhpArray) {
    definition.add_tag("doctrine.event_listener", attributes);
}

#[rstest]
fn testExceptionOnAbstractTaggedListener(mut container: ContainerBuilder) {
    let abstract_definition = Definition::new(Some("stdClass"), PhpArray::new());
    abstract_definition.set_abstract(true);
    tag(&abstract_definition, php_array!["event" => "test"]);

    container.set_definition("a", abstract_definition).unwrap();

    let error = process(&mut container).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::InvalidArgument),
        "{error}"
    );
}

#[rstest]
fn testProcessEventListenersWithPriorities(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "bar"]);
    tag(&a, php_array!["event" => "foo", "priority" => -5]);
    tag(&a, php_array!["event" => "foo_bar", "priority" => 3]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo"]);
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(&c, php_array!["event" => "foo_bar", "priority" => 4]);

    process(&mut container).unwrap();
    let event_manager_def = container
        .get_definition("doctrine.dbal.default_connection.event_manager")
        .unwrap();

    assert_eq!(
        Value::from(PhpArray::list([
            listener("foo_bar", "c"),
            listener("foo_bar", "a"),
            listener("bar", "a"),
            listener("foo", "b"),
            listener("foo", "a"),
        ])),
        event_manager_def.argument(1).unwrap()
    );
    assert_eq!(PhpArray::new(), event_manager_def.method_calls());

    let service_locator_def = locator_definition(&container, &event_manager_def);
    assert_eq!(
        Some(SERVICE_LOCATOR),
        service_locator_def.class().as_deref()
    );
    assert_locator_argument(&["c", "a", "b"], &service_locator_def);
}

#[test]
fn testProcessEventListenersWithMultipleConnections() {
    let mut container = create_builder(true);

    container
        .set_parameter("connection_param", "second")
        .unwrap();

    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "onFlush"]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(
        &b,
        php_array!["event" => "onFlush", "connection" => "default"],
    );
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(
        &c,
        php_array!["event" => "onFlush", "connection" => "second"],
    );
    let d = container.register("d", Some("stdClass")).unwrap();
    tag(
        &d,
        php_array!["event" => "onFlush", "connection" => "%connection_param%"],
    );

    process(&mut container).unwrap();

    let event_manager_def = container
        .get_definition("doctrine.dbal.default_connection.event_manager")
        .unwrap();

    // first connection
    assert_eq!(
        Value::from(PhpArray::list([
            listener("onFlush", "a"),
            listener("onFlush", "b")
        ])),
        event_manager_def.argument(1).unwrap()
    );
    assert_eq!(PhpArray::new(), event_manager_def.method_calls());

    let service_locator_def = locator_definition(&container, &event_manager_def);
    assert_eq!(
        Some(SERVICE_LOCATOR),
        service_locator_def.class().as_deref()
    );
    assert_locator_argument(&["a", "b"], &service_locator_def);

    // second connection
    let second_event_manager_def = container
        .get_definition("doctrine.dbal.second_connection.event_manager")
        .unwrap();
    assert_eq!(
        Value::from(PhpArray::list([
            listener("onFlush", "a"),
            listener("onFlush", "c"),
            listener("onFlush", "d"),
        ])),
        second_event_manager_def.argument(1).unwrap()
    );
    assert_eq!(PhpArray::new(), second_event_manager_def.method_calls());

    let service_locator_def = locator_definition(&container, &second_event_manager_def);
    assert_eq!(
        Some(SERVICE_LOCATOR),
        service_locator_def.class().as_deref()
    );
    assert_locator_argument(&["a", "c", "d"], &service_locator_def);
}

#[rstest]
fn testSubscribersAreSkippedIfListenerDefinedForSameDefinition(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "bar", "priority" => 3]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "bar"]);
    tag(&b, php_array!["event" => "foo", "priority" => -5]);
    b.add_tag("doctrine.event_subscriber", PhpArray::new());
    process(&mut container).unwrap();

    let event_manager_def = container
        .get_definition("doctrine.dbal.default_connection.event_manager")
        .unwrap();

    assert_eq!(
        Value::from(PhpArray::list([
            listener("bar", "a"),
            listener("bar", "b"),
            listener("foo", "b"),
        ])),
        event_manager_def.argument(1).unwrap()
    );
}

/// `[[[$event], $id], ...]`.
fn listeners(listeners: &[(&str, &str)]) -> Value {
    Value::from(PhpArray::list(
        listeners.iter().map(|(event, id)| listener(event, id)),
    ))
}

/// The second argument of the event manager of `connection`.
fn event_manager_listeners(container: &ContainerBuilder, connection: &str) -> Value {
    container
        .get_definition(&format!(
            "doctrine.dbal.{connection}_connection.event_manager"
        ))
        .unwrap()
        .argument(1)
        .unwrap()
}

#[rstest]
fn testListenerWithoutPriorityIsPlacedByItsConstraints(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo", "priority" => 10]);
    let x = container.register("x", Some("stdClass")).unwrap();
    tag(&x, php_array!["event" => "bar", "priority" => 5]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo"]);
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(&c, php_array!["event" => "foo", "before" => "a"]);
    let e = container.register("e", Some("stdClass")).unwrap();
    tag(
        &e,
        php_array!["event" => "foo", "priority" => Value::Null, "after" => php_array!["f"]],
    );
    let f = container.register("f", Some("stdClass")).unwrap();
    tag(&f, php_array!["event" => "foo", "priority" => -5]);

    process(&mut container).unwrap();

    assert_eq!(
        listeners(&[
            ("foo", "c"),
            ("bar", "x"),
            ("foo", "a"),
            ("foo", "b"),
            ("foo", "f"),
            ("foo", "e")
        ]),
        event_manager_listeners(&container, "default")
    );
}

#[rstest]
fn testConstraintsReorderListenersSharingAPriority(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo", "priority" => 5]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(
        &b,
        php_array!["event" => "foo", "priority" => 5, "before" => "a"],
    );
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(&c, php_array!["event" => "foo"]);

    process(&mut container).unwrap();

    assert_eq!(
        listeners(&[("foo", "b"), ("foo", "a"), ("foo", "c")]),
        event_manager_listeners(&container, "default")
    );
}

#[rstest]
fn testConstraintCrossingAPriorityThrows(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo", "priority" => 10]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(
        &b,
        php_array!["event" => "foo", "priority" => 0, "before" => "a"],
    );

    let error = process(&mut container).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::InvalidArgument),
        "{error}"
    );
    assert_eq!(
        "Cannot order the listeners of event \"foo\" on connection \"default\": the priority of \"b\" (0) contradicts its \"before\" constraint on \"a\" (10): raise it to 10 or more, remove it, or drop the constraint.",
        error.message()
    );
}

#[rstest]
fn testConstraintTargetingAClass(mut container: ContainerBuilder) {
    let a = container.register("a", Some("ArrayObject")).unwrap();
    tag(&a, php_array!["event" => "foo"]);
    container
        .register("b.parent", Some("ArrayIterator"))
        .unwrap()
        .set_abstract(true);
    let b = Definition::child("b.parent");
    tag(&b, php_array!["event" => "foo"]);
    container.set_definition("b", b).unwrap();
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(
        &c,
        php_array!["event" => "foo", "before" => php_array!["ArrayObject", "ArrayIterator"]],
    );

    process(&mut container).unwrap();

    assert_eq!(
        listeners(&[("foo", "c"), ("foo", "a"), ("foo", "b")]),
        event_manager_listeners(&container, "default")
    );
}

#[rstest]
fn testConstraintTargetingAnAlias(mut container: ContainerBuilder) {
    let a = container.register("debug.a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo", "priority" => 8]);
    container.set_alias("a", "debug.a").unwrap();
    container.set_alias("app.a", "a").unwrap();
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo", "before" => "a"]);
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(&c, php_array!["event" => "foo", "before" => "app.a"]);

    process(&mut container).unwrap();

    assert_eq!(
        listeners(&[("foo", "b"), ("foo", "c"), ("foo", "debug.a")]),
        event_manager_listeners(&container, "default")
    );
}

#[rstest]
fn testConstraintTargetingADeprecatedAliasTriggersItsDeprecation(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo", "priority" => 8]);
    container
        .set_alias("old", "a")
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%alias_id%\" alias is deprecated.",
        )
        .unwrap();
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo", "before" => "old"]);

    let ((), deprecations) =
        symfony_deprecation_contracts::collect(|| process(&mut container).unwrap());
    let messages: Vec<String> = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect();
    assert_eq!(vec!["Since vendor/pkg 1.0: The \"old\" alias is deprecated. It is being referenced by the \"before\" constraint of the \"b\" service.".to_owned()], messages);

    assert_eq!(
        listeners(&[("foo", "b"), ("foo", "a")]),
        event_manager_listeners(&container, "default")
    );
}

#[rstest]
fn testConstraintOfADeprecatedListenerTargetingADeprecatedAliasTriggersNoDeprecation(
    mut container: ContainerBuilder,
) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo"]);
    container
        .set_alias("old", "a")
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%alias_id%\" alias is deprecated.",
        )
        .unwrap();
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo", "before" => "old"]);
    b.set_deprecated(
        "vendor/pkg",
        "1.0",
        "The \"%service_id%\" service is deprecated.",
    )
    .unwrap();

    let ((), deprecations) =
        symfony_deprecation_contracts::collect(|| process(&mut container).unwrap());
    let messages: Vec<String> = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect();
    assert_eq!(Vec::<String>::new(), messages);

    assert_eq!(
        listeners(&[("foo", "b"), ("foo", "a")]),
        event_manager_listeners(&container, "default")
    );
}

#[rstest]
fn testConstraintOnAbsentTargetIsIgnored(mut container: ContainerBuilder) {
    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo"]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(
        &b,
        php_array!["event" => "foo", "before" => "missing", "after" => "App\\Missing"],
    );
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(&c, php_array!["event" => "bar"]);

    process(&mut container).unwrap();

    assert_eq!(
        listeners(&[("foo", "a"), ("foo", "b"), ("bar", "c")]),
        event_manager_listeners(&container, "default")
    );
}

#[test]
fn testConstraintsAreScopedPerConnectionAndEvent() {
    let mut container = create_builder(true);

    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo"]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo", "connection" => "second"]);
    tag(&b, php_array!["event" => "bar"]);
    let c = container.register("c", Some("stdClass")).unwrap();
    tag(&c, php_array!["event" => "foo", "before" => "b"]);
    tag(&c, php_array!["event" => "bar"]);

    process(&mut container).unwrap();

    assert_eq!(
        listeners(&[("foo", "a"), ("bar", "b"), ("foo", "c"), ("bar", "c")]),
        event_manager_listeners(&container, "default")
    );
    assert_eq!(
        listeners(&[
            ("foo", "a"),
            ("foo", "c"),
            ("bar", "b"),
            ("foo", "b"),
            ("bar", "c")
        ]),
        event_manager_listeners(&container, "second")
    );
}

#[rstest]
fn testConstraintsReorderAddEventListenerCalls(mut container: ContainerBuilder) {
    container
        .register(
            "doctrine.dbal.default_connection.event_manager",
            Some("Doctrine\\Common\\EventManager"),
        )
        .unwrap();

    let a = container.register("a", Some("stdClass")).unwrap();
    tag(&a, php_array!["event" => "foo"]);
    let x = container.register("x", Some("stdClass")).unwrap();
    tag(&x, php_array!["event" => "bar"]);
    let b = container.register("b", Some("stdClass")).unwrap();
    tag(&b, php_array!["event" => "foo", "before" => "a"]);

    process(&mut container).unwrap();

    let calls: Vec<(Value, String)> = container
        .get_definition("doctrine.dbal.default_connection.event_manager")
        .unwrap()
        .method_calls()
        .values()
        .map(|call| {
            let call: Vec<&Value> = call.as_array().unwrap().values().collect();
            let arguments: Vec<&Value> = call[1].as_array().unwrap().values().collect();
            assert_eq!(&Value::from("addEventListener"), call[0]);
            (
                arguments[0].clone(),
                Reference::from_value(arguments[1]).unwrap().id().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        vec![
            (Value::from(php_array!["foo"]), "b".to_owned()),
            (Value::from(php_array!["bar"]), "x".to_owned()),
            (Value::from(php_array!["foo"]), "a".to_owned()),
        ],
        calls
    );
}

#[test]
fn testListenersWithoutConstraintsKeepTheirOrder() {
    let mut without_constraints = create_builder(true);
    let mut with_noop_constraints = create_builder(true);

    for (noop, container) in [
        (false, &mut without_constraints),
        (true, &mut with_noop_constraints),
    ] {
        let a = container.register("a", Some("stdClass")).unwrap();
        tag(&a, php_array!["event" => "foo", "priority" => Value::Null]);
        tag(
            &a,
            php_array!["event" => "bar", "priority" => -5, "connection" => "second"],
        );
        let b = container.register("b", Some("stdClass")).unwrap();
        tag(&b, php_array!["event" => "foo", "priority" => 5]);
        let mut c_tag = php_array!["event" => "foo", "connection" => "default"];
        let mut d_tag = php_array!["event" => "bar", "priority" => 3];
        if noop {
            c_tag.insert("before", Value::Array(PhpArray::new()));
            c_tag.insert("after", Value::from("missing"));
            d_tag.insert("before", Value::from("a"));
        }
        tag(&container.register("c", Some("stdClass")).unwrap(), c_tag);
        tag(&container.register("d", Some("stdClass")).unwrap(), d_tag);

        process(container).unwrap();
    }

    assert_eq!(
        listeners(&[("foo", "b"), ("bar", "d"), ("foo", "a"), ("foo", "c")]),
        event_manager_listeners(&without_constraints, "default")
    );
    assert_eq!(
        listeners(&[("foo", "b"), ("bar", "d"), ("foo", "a"), ("bar", "a")]),
        event_manager_listeners(&without_constraints, "second")
    );

    let locator_id = |container: &ContainerBuilder, connection: &str| {
        let definition = container
            .get_definition(&format!(
                "doctrine.dbal.{connection}_connection.event_manager"
            ))
            .unwrap();
        let locator = definition.argument(0).unwrap();
        Reference::from_value(&locator).unwrap().id().to_owned()
    };
    for connection in ["default", "second"] {
        assert_eq!(
            (
                event_manager_listeners(&without_constraints, connection),
                locator_id(&without_constraints, connection)
            ),
            (
                event_manager_listeners(&with_noop_constraints, connection),
                locator_id(&with_noop_constraints, connection)
            )
        );
    }
}

#[test]
fn testProcessNoTaggedServices() {
    let mut container = create_builder(true);

    process(&mut container).unwrap();

    assert_eq!(
        PhpArray::new(),
        container
            .get_definition("doctrine.dbal.default_connection.event_manager")
            .unwrap()
            .method_calls()
    );

    assert_eq!(
        PhpArray::new(),
        container
            .get_definition("doctrine.dbal.second_connection.event_manager")
            .unwrap()
            .method_calls()
    );
}
