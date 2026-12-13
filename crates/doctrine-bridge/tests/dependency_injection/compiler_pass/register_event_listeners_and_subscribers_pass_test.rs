//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\RegisterEventListenersAndSubscribersPassTest.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/RegisterEventListenersAndSubscribersPassTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::argument::Argument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};
use symfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterEventListenersAndSubscribersPass;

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
