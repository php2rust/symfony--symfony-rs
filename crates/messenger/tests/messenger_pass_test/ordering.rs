//! Upstream: symfony/messenger Tests/DependencyInjection/MessengerPassTest.php
//!
//! The order of the handlers and of the tagged middleware.

use symfony_deprecation_contracts::collect;

use super::{
    ContainerBuilder, H, IteratorArgument, Key, MESSAGE_BUS_INTERFACE, PhpArray, Reference, Value,
    argument, assert_handler_descriptor, attribute_passes, container_builder, descriptors,
    expect_runtime, fixture, handler_tag, handlers_mapping, here, list, map, messenger_pass, s,
};

const FOO: &str = "messenger.bus.foo";
const BAR: &str = "messenger.bus.bar";

fn priority(priority: i64) -> (&'static str, Value) {
    ("priority", Value::Int(priority))
}

/// `$container->register($id, DummyHandler::class)
/// ->addTag('messenger.message_handler', $tag)`.
fn handler(container: &mut ContainerBuilder, id: &str, tag: &[(&str, Value)]) {
    handler_tag(container, id, Some(&here("DummyHandler")), tag);
}

/// `$container->register($id, DummyHandlerWithTwoMethods::class)`, with a tag
/// for each method: its options come after `handles` and `method`.
fn two_methods(container: &mut ContainerBuilder, id: &str, tags: &[(&str, &[(&str, Value)])]) {
    let definition = container
        .register(id, Some(&here("DummyHandlerWithTwoMethods")))
        .unwrap();
    for (method, options) in tags {
        let mut tag = map(&[
            ("handles", s(&fixture("DummyMessage"))),
            ("method", s(method)),
        ]);
        tag.union(&map(options));
        definition.add_tag("messenger.message_handler", tag);
    }
}

/// `getHandlerIds($container, DummyMessage::class)`.
fn handler_ids(container: &ContainerBuilder) -> Vec<String> {
    descriptors(
        &handlers_mapping(container, "message_bus"),
        &fixture("DummyMessage"),
    )
    .iter()
    .map(|descriptor| {
        let id = |value: &Value| Reference::from_value(value).unwrap().to_string();
        let handler = id(&argument(container, descriptor, 0));
        if !handler.starts_with(".messenger.method_on_object_wrapper.") {
            return handler;
        }
        let Value::Array(callable) = argument(container, &handler, 0) else {
            panic!("not a callable");
        };
        let method = callable.get(&Key::Int(1)).and_then(Value::to_php_string);
        format!(
            "{}::{}",
            id(callable.get(&Key::Int(0)).unwrap()),
            method.unwrap().to_string_lossy()
        )
    })
    .collect()
}

fn assert_order(mut container: ContainerBuilder, ids: &[&str]) {
    messenger_pass(&mut container).unwrap();

    assert_eq!(ids, handler_ids(&container));
}

fn constraint_error(mut container: ContainerBuilder, message: &str) {
    expect_runtime(
        messenger_pass(&mut container),
        &message.replace("%s", &fixture("DummyMessage")),
    );
}

#[test]
fn testHandlersWithoutConstraintsKeepTheirOrderAndIds() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[priority(-5)]);
    two_methods(
        &mut container,
        "b",
        &[
            ("early", &[]),
            ("late", &[priority(5), ("from_transport", s("async"))]),
        ],
    );
    handler(&mut container, "c", &[("priority", Value::Null)]);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        vec!["b::late", "b::early", "c", "a"],
        handler_ids(&container)
    );
    for key in ["0:b:early:", "5:b:late:async"] {
        let hash = ContainerBuilder::hash(&s(&format!("{}:{key}", fixture("DummyMessage"))));
        assert!(
            container.has_definition(&format!(".messenger.method_on_object_wrapper.{hash}")),
            "{key}"
        );
    }
}

#[test]
fn testAHandlerWithoutPriorityCanRunBeforeAnother() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[priority(10)]);
    handler(&mut container, "b", &[("before", s("a"))]);
    handler(&mut container, "c", &[priority(5)]);

    assert_order(container, &["b", "a", "c"]);
}

#[test]
fn testAHandlerWithoutPriorityCanRunAfterAnother() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[("after", list(&["c"]))]);
    handler(&mut container, "b", &[priority(10)]);
    handler(&mut container, "c", &[priority(-5)]);

    assert_order(container, &["b", "c", "a"]);
}

#[test]
fn testConstraintsReorderHandlersOfTheSamePriority() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[priority(10)]);
    handler(&mut container, "b", &[priority(10), ("before", s("a"))]);

    assert_order(container, &["b", "a"]);
}

#[test]
fn testAConstraintContradictingAnExplicitPriorityIsReported() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[priority(10)]);
    handler(&mut container, "b", &[priority(0), ("before", s("a"))]);

    constraint_error(
        container,
        "Cannot order the handlers of \"%s\" on bus \"message_bus\": the priority of \"b\" (0) contradicts its \"before\" constraint on \"a\" (10): raise it to 10 or more, remove it, or drop the constraint.",
    );
}

#[test]
fn testAConstraintCanTargetAClass() {
    let mut container = container_builder("message_bus");
    two_methods(&mut container, "a", &[("early", &[])]);
    handler(
        &mut container,
        "b",
        &[("before", s(&here("DummyHandlerWithTwoMethods")))],
    );

    messenger_pass(&mut container).unwrap();

    assert_handler_descriptor(
        &container,
        &handlers_mapping(&container, "message_bus"),
        &fixture("DummyMessage"),
        &[H::Service("b"), H::Method("a", "early")],
        &[],
    );
}

#[test]
fn testAConstraintCanTargetAMethodOfAHandler() {
    let mut container = container_builder("message_bus");
    two_methods(
        &mut container,
        "multi",
        &[("early", &[priority(10)]), ("late", &[priority(-10)])],
    );
    handler(&mut container, "a", &[("after", s("multi::late"))]);

    assert_order(container, &["multi::early", "multi::late", "a"]);
}

#[test]
fn testAMethodTargetOnAKnownHandlerMustExist() {
    let mut container = container_builder("message_bus");
    two_methods(&mut container, "multi", &[("early", &[])]);
    handler(&mut container, "a", &[("before", s("multi::typo"))]);

    constraint_error(
        container,
        "Invalid \"before\" constraint on handler \"a\": \"multi\" does not handle \"%s\" on bus \"message_bus\" with method \"typo\".",
    );
}

#[test]
fn testAConstraintCanTargetAnAliasOfAHandler() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "debug.a", &[priority(10)]);
    container.set_alias("a", "debug.a").unwrap();
    container.set_alias("app.a", "a").unwrap();
    handler(&mut container, "b", &[("before", s("a"))]);
    handler(&mut container, "c", &[("before", s("app.a"))]);

    assert_order(container, &["b", "c", "debug.a"]);
}

#[test]
fn testAMethodTargetCanUseAnAliasOfAHandler() {
    let mut container = container_builder("message_bus");
    two_methods(
        &mut container,
        "multi",
        &[("early", &[priority(10)]), ("late", &[priority(-10)])],
    );
    container.set_alias("app.multi", "multi").unwrap();
    handler(&mut container, "a", &[("after", s("app.multi::late"))]);

    assert_order(container, &["multi::early", "multi::late", "a"]);
}

#[test]
fn testAMethodTargetOnAnAliasOfAKnownHandlerMustExist() {
    let mut container = container_builder("message_bus");
    two_methods(&mut container, "multi", &[("early", &[])]);
    container.set_alias("app.multi", "multi").unwrap();
    handler(&mut container, "a", &[("before", s("app.multi::typo"))]);

    constraint_error(
        container,
        "Invalid \"before\" constraint on handler \"a\": \"app.multi\" does not handle \"%s\" on bus \"message_bus\" with method \"typo\".",
    );
}

/// `$container->setAlias('old', $id)->setDeprecated(...)`.
fn deprecated_alias(container: &mut ContainerBuilder, id: &str) {
    container
        .set_alias("old", id)
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%alias_id%\" alias is deprecated.",
        )
        .unwrap();
}

fn deprecate(container: &ContainerBuilder, id: &str) {
    container
        .get_definition(id)
        .unwrap()
        .set_deprecated(
            "vendor/pkg",
            "1.0",
            "The \"%service_id%\" service is deprecated.",
        )
        .unwrap();
}

/// The deprecations that the pass triggers.
fn deprecations(container: &mut ContainerBuilder) -> Vec<String> {
    let (result, deprecations) = collect(|| messenger_pass(container));
    result.unwrap();
    deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect()
}

#[test]
fn testAConstraintTargetingADeprecatedAliasTriggersItsDeprecation() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[priority(10)]);
    deprecated_alias(&mut container, "a");
    handler(&mut container, "b", &[("before", s("old::__invoke"))]);

    assert_eq!(
        vec![
            "Since vendor/pkg 1.0: The \"old\" alias is deprecated. It is being referenced by the \"before\" constraint of the \"b\" service."
        ],
        deprecations(&mut container)
    );
    assert_eq!(vec!["b", "a"], handler_ids(&container));
}

#[test]
fn testAConstraintOfADeprecatedHandlerTargetingADeprecatedAliasTriggersNoDeprecation() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[priority(10)]);
    deprecated_alias(&mut container, "a");
    handler(&mut container, "b", &[("before", s("old"))]);
    deprecate(&container, "b");

    assert_eq!(0, deprecations(&mut container).len());
    assert_eq!(vec!["b", "a"], handler_ids(&container));
}

#[test]
fn testConstraintsTargetingAnAbsentHandlerAreIgnored() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[]);
    handler(
        &mut container,
        "b",
        &[
            ("after", s("not_installed")),
            ("before", s("absent::method")),
        ],
    );

    assert_order(container, &["a", "b"]);
}

#[test]
fn testBeforeAndAfterAreReadFromTheAttribute() {
    let mut container = container_builder("message_bus");
    handler(&mut container, "a", &[]);
    container
        .register("b", Some(&here("OrderedDummyHandler")))
        .unwrap()
        .set_autoconfigured(true);

    attribute_passes(&mut container);

    assert_order(container, &["b", "a"]);
}

/// `getContainerBuilderWithMiddleware($configuredIds)`.
fn with_middleware(configured_ids: &[&str]) -> ContainerBuilder {
    let mut container = container_builder(FOO);
    configure(&mut container, FOO, configured_ids);
    for (id, class) in [
        ("first", "App\\FirstMiddleware"),
        ("second", "App\\SecondMiddleware"),
        (
            "messenger.middleware.send_message",
            "App\\SendMessageMiddleware",
        ),
        ("messenger.middleware.chain", "App\\ChainMiddleware"),
        (
            "messenger.middleware.handle_message",
            "App\\HandleMessageMiddleware",
        ),
    ] {
        container.register(id, Some(class)).unwrap();
    }
    container
}

/// `$container->setParameter($busId.'.middleware', [['id' => $id], ...])`.
fn configure(container: &mut ContainerBuilder, bus_id: &str, ids: &[&str]) {
    container
        .set_parameter(
            &format!("{bus_id}.middleware"),
            Value::Array(PhpArray::list(
                ids.iter().map(|id| Value::Array(map(&[("id", s(id))]))),
            )),
        )
        .unwrap();
}

/// `getContainerBuilderWithTwoBuses()`.
fn with_two_buses() -> ContainerBuilder {
    let mut container = with_middleware(&["first"]);
    container
        .register(BAR, Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new())
        .set_argument(0, Value::Array(PhpArray::new()));
    configure(&mut container, BAR, &["second"]);
    container
}

/// `getBusMiddlewareIds($container, $busId)`.
fn middleware_ids(container: &ContainerBuilder, bus_id: &str) -> Vec<String> {
    IteratorArgument::from_value(&argument(container, bus_id, 0))
        .unwrap()
        .values()
        .values()
        .map(|value| Reference::from_value(value).unwrap().to_string())
        .collect()
}

/// `$container->register($id, UselessMiddleware::class)
/// ->addTag('messenger.middleware', $tag)...`.
fn tagged(container: &mut ContainerBuilder, id: &str, tags: &[&[(&str, Value)]]) {
    let definition = container
        .register(id, Some(&here("UselessMiddleware")))
        .unwrap();
    for tag in tags {
        definition.add_tag("messenger.middleware", map(tag));
    }
}

fn on(bus_id: &str) -> (&'static str, Value) {
    ("bus", s(bus_id))
}

fn assert_middleware(mut container: ContainerBuilder, expected: &[(&str, &[&str])]) {
    messenger_pass(&mut container).unwrap();

    for (bus_id, ids) in expected {
        assert_eq!(*ids, middleware_ids(&container, bus_id), "{bus_id}");
    }
}

#[test]
fn testTaggedMiddlewareIsAddedBeforeSendMessage() {
    let mut container = with_middleware(&["first", "send_message", "handle_message"]);
    tagged(&mut container, "tagged", &[&[on(FOO)]]);

    assert_middleware(
        container,
        &[(
            FOO,
            &[
                "first",
                "tagged",
                "messenger.middleware.send_message",
                "messenger.middleware.handle_message",
            ],
        )],
    );
}

#[test]
fn testTaggedMiddlewareIsAddedLastWhenTheBusHasNoSendMessageMiddleware() {
    let mut container = with_middleware(&["first"]);
    tagged(&mut container, "tagged", &[&[on(FOO)]]);

    assert_middleware(container, &[(FOO, &["first", "tagged"])]);
}

#[test]
fn testTaggedMiddlewareIsAddedBeforeChainAndHandleMessageWhenTheBusDoesNotSendMessages() {
    let mut container = with_middleware(&["first", "chain", "handle_message"]);
    tagged(&mut container, "tagged", &[&[on(FOO)]]);

    assert_middleware(
        container,
        &[(
            FOO,
            &[
                "first",
                "tagged",
                "messenger.middleware.chain",
                "messenger.middleware.handle_message",
            ],
        )],
    );
}

#[test]
fn testTaggedMiddlewareIsOrderedWithBeforeAndAfter() {
    let mut container = with_middleware(&["first", "second", "send_message", "handle_message"]);
    tagged(
        &mut container,
        "early",
        &[&[on(FOO), ("before", s("second"))]],
    );
    tagged(
        &mut container,
        "late",
        &[&[
            on(FOO),
            ("after", list(&["messenger.middleware.send_message"])),
        ]],
    );
    tagged(
        &mut container,
        "by_class",
        &[&[on(FOO), ("before", s("App\\FirstMiddleware"))]],
    );

    assert_middleware(
        container,
        &[(
            FOO,
            &[
                "by_class",
                "first",
                "early",
                "second",
                "messenger.middleware.send_message",
                "late",
                "messenger.middleware.handle_message",
            ],
        )],
    );
}

#[test]
fn testTaggedMiddlewareCanTargetAnAlias() {
    let mut container = with_middleware(&["first", "second"]);
    container.set_alias("app.second", "second").unwrap();
    tagged(&mut container, "tagged", &[&[on(FOO)]]);
    container.set_alias("app.tagged", "tagged").unwrap();
    container.set_alias("app.audit", "app.tagged").unwrap();
    tagged(
        &mut container,
        "early",
        &[&[on(FOO), ("before", s("app.second"))]],
    );
    tagged(
        &mut container,
        "earliest",
        &[&[on(FOO), ("before", s("app.audit"))]],
    );

    assert_middleware(
        container,
        &[(FOO, &["first", "early", "second", "earliest", "tagged"])],
    );
}

#[test]
fn testTaggedMiddlewareTargetingADeprecatedAliasTriggersItsDeprecation() {
    let mut container = with_middleware(&["first", "second"]);
    deprecated_alias(&mut container, "second");
    tagged(&mut container, "early", &[&[on(FOO), ("before", s("old"))]]);

    assert_eq!(
        vec![
            "Since vendor/pkg 1.0: The \"old\" alias is deprecated. It is being referenced by the \"before\" constraint of the \"early\" service."
        ],
        deprecations(&mut container)
    );
    assert_eq!(
        vec!["first", "early", "second"],
        middleware_ids(&container, FOO)
    );
}

#[test]
fn testDeprecatedTaggedMiddlewareTargetingADeprecatedAliasTriggersNoDeprecation() {
    let mut container = with_middleware(&["first", "second"]);
    deprecated_alias(&mut container, "second");
    tagged(&mut container, "early", &[&[on(FOO), ("before", s("old"))]]);
    deprecate(&container, "early");

    assert_eq!(0, deprecations(&mut container).len());
    assert_eq!(
        vec!["first", "early", "second"],
        middleware_ids(&container, FOO)
    );
}

#[test]
fn testMiddlewareCanBeTaggedForSeveralBuses() {
    let mut container = with_two_buses();
    tagged(
        &mut container,
        "tagged",
        &[&[on(FOO), ("before", s("first"))], &[on(BAR)]],
    );

    assert_middleware(
        container,
        &[(FOO, &["tagged", "first"]), (BAR, &["second", "tagged"])],
    );
}

#[test]
fn testMiddlewareTaggedForAllBusesIsAddedToEachBus() {
    let mut container = with_two_buses();
    tagged(&mut container, "tagged", &[&[on("*")]]);

    assert_middleware(
        container,
        &[(FOO, &["first", "tagged"]), (BAR, &["second", "tagged"])],
    );
}

#[test]
fn testATagForASpecificBusOverridesTheOneForAllBuses() {
    let mut container = with_two_buses();
    tagged(
        &mut container,
        "tagged",
        &[&[on("*")], &[on(FOO), ("before", s("first"))]],
    );

    assert_middleware(
        container,
        &[(FOO, &["tagged", "first"]), (BAR, &["second", "tagged"])],
    );
}

#[test]
fn testMiddlewareTaggedForAllBusesKeepsItsConfiguredPosition() {
    let mut container = with_two_buses();
    configure(&mut container, FOO, &["tagged", "first"]);
    tagged(&mut container, "tagged", &[&[on("*")]]);

    assert_middleware(
        container,
        &[(FOO, &["tagged", "first"]), (BAR, &["second", "tagged"])],
    );
}

#[test]
fn testMiddlewareTaggedForAllBusesIsIgnoredWithoutBuses() {
    let mut container = container_builder(FOO);
    tagged(&mut container, "tagged", &[&[on("*")]]);

    messenger_pass(&mut container).unwrap();

    assert_eq!(Value::Array(PhpArray::new()), argument(&container, FOO, 0));
}

fn expect_middleware_error(mut container: ContainerBuilder, message: &str) {
    expect_runtime(messenger_pass(&mut container), message);
}

#[test]
fn testTaggedMiddlewareRequiresABus() {
    let mut container = with_middleware(&["first"]);
    tagged(&mut container, "tagged", &[&[]]);

    expect_middleware_error(
        container,
        "Invalid middleware service \"tagged\": the \"messenger.middleware\" tag requires a \"bus\" attribute.",
    );
}

#[test]
fn testTaggedMiddlewareTargetingAnUnknownBusFails() {
    let mut container = with_middleware(&["first"]);
    tagged(&mut container, "tagged", &[&[on(BAR)]]);

    expect_middleware_error(
        container,
        "Invalid middleware service \"tagged\": bus \"messenger.bus.bar\" specified on the tag \"messenger.middleware\" does not exist (known ones are: \"messenger.bus.foo\").",
    );
}

#[test]
fn testMiddlewareCannotBeBothConfiguredAndTaggedForTheSameBus() {
    let container = with_middleware(&["first"]);
    container
        .get_definition("first")
        .unwrap()
        .add_tag("messenger.middleware", map(&[on(FOO)]));

    expect_middleware_error(
        container,
        "Invalid middleware service \"first\": it is both listed in the configuration of bus \"messenger.bus.foo\" and tagged \"messenger.middleware\" for it.",
    );
}

const TAGGED_AND_LISTED: &str = "Invalid middleware service \"tagged\": it is both listed in the configuration of bus \"messenger.bus.foo\" and tagged \"messenger.middleware\" for it.";

#[test]
fn testMiddlewareCannotBeTaggedForABusThatListsItThroughAnAlias() {
    let mut container = with_middleware(&["audit"]);
    tagged(&mut container, "tagged", &[&[on(FOO)]]);
    container.set_alias("audit", "tagged").unwrap();

    expect_middleware_error(container, TAGGED_AND_LISTED);
}

#[test]
fn testMiddlewareCannotBeTaggedForABusThatListsItThroughAChainOfAliases() {
    let mut container = with_middleware(&["audit"]);
    tagged(&mut container, "tagged", &[&[on(FOO)]]);
    container.set_alias("app.audit", "tagged").unwrap();
    container.set_alias("audit", "app.audit").unwrap();

    expect_middleware_error(container, TAGGED_AND_LISTED);
}

#[test]
fn testMiddlewareTaggedForAllBusesKeepsThePositionConfiguredThroughAnAlias() {
    let mut container = with_middleware(&["audit", "first"]);
    tagged(&mut container, "tagged", &[&[on("*")]]);
    container.set_alias("audit", "tagged").unwrap();

    assert_middleware(container, &[(FOO, &["audit", "first"])]);
}

#[test]
fn testMiddlewareCannotBeTaggedTwiceForTheSameBus() {
    let mut container = with_middleware(&["first"]);
    tagged(
        &mut container,
        "tagged",
        &[&[on(FOO)], &[on(FOO), ("before", s("first"))]],
    );

    expect_middleware_error(
        container,
        "Invalid middleware service \"tagged\": it is tagged \"messenger.middleware\" more than once for bus \"messenger.bus.foo\".",
    );
}

#[test]
fn testTaggedMiddlewareCyclesAreReported() {
    let mut container = with_middleware(&["first"]);
    tagged(&mut container, "a", &[&[on(FOO), ("before", s("b"))]]);
    tagged(&mut container, "b", &[&[on(FOO), ("before", s("a"))]]);

    expect_middleware_error(
        container,
        "Cannot order the middleware of bus \"messenger.bus.foo\": cycle detected in the \"before\"/\"after\" constraints: \"a\" -> \"b\" -> \"a\".",
    );
}
