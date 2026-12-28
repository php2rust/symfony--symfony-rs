//! Upstream: symfony/messenger Tests/DependencyInjection/MessengerPassTest.php
//!
//! The `transport` option of the handlers, the signatures that they
//! require, and what the pass tells the debug command.

use std::sync::{Arc, Mutex};

use php2rs_rustfony_messenger::command::{DebugCommand, DebugRouting};
use php2rs_rustfony_messenger::dependency_injection::MessengerPass;
use php2rs_rustfony_messenger::transport::sender::AsMessageMap;
use symfony_console::tester::command_tester::CommandTester;
use symfony_dependency_injection::Definition;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_deprecation_contracts::collect;

use super::{
    ContainerBuilder, H, IteratorArgument, Key, MESSAGE_BUS_INTERFACE, PhpArray, Value, argument,
    assert_handler_descriptor, bus, container_builder, expect_runtime, fixture, handler_tag,
    handlers_mapping, here, list, map, messenger_pass, receiver, reference, registry, s,
};

const SENDERS_LOCATOR: &str = "messenger.senders_locator";
const DEBUG: &str = "console.command.messenger_debug";
const DEBUG_COMMAND: &str = "Symfony\\Component\\Messenger\\Command\\DebugCommand";

type Senders<'a> = &'a [(&'a str, &'a [&'a str])];

/// `[$messageType => [$sender, ...], ...]`.
fn senders_map(senders: Senders<'_>) -> Value {
    let mut array = PhpArray::new();
    for (message_type, aliases) in senders {
        array.insert(Key::from(*message_type), list(aliases));
    }
    Value::Array(array)
}

/// `$container->register('messenger.senders_locator')->addArgument([...])`,
/// and a `messenger.transport.$name` receiver for each transport.
fn routed(senders: Senders<'_>, transports: &[&str]) -> ContainerBuilder {
    let mut container = container_builder("message_bus");
    container
        .register(SENDERS_LOCATOR, None)
        .unwrap()
        .add_argument(senders_map(senders));
    for transport in transports {
        transport_of(&mut container, transport, &[]);
    }
    container
}

fn transport_of(container: &mut ContainerBuilder, name: &str, options: &[(&str, Value)]) {
    let mut tag = map(&[("alias", s(name))]);
    tag.union(&map(options));
    receiver(
        container,
        &format!("messenger.transport.{name}"),
        &here("DummyReceiver"),
        tag,
    );
}

/// `$container->register(DummyHandler::class, DummyHandler::class)
/// ->addTag('messenger.message_handler', $tag)`.
fn dummy_handler(container: &mut ContainerBuilder, tag: &[(&str, Value)]) {
    handler_tag(
        container,
        &here("DummyHandler"),
        Some(&here("DummyHandler")),
        tag,
    );
}

fn missing_argument_type_handler(container: &mut ContainerBuilder, tag: &[(&str, Value)]) {
    handler_tag(
        container,
        &here("MissingArgumentTypeHandler"),
        Some(&here("MissingArgumentTypeHandler")),
        tag,
    );
}

fn transport(name: &str) -> (&'static str, Value) {
    ("transport", s(name))
}

fn sign() -> (&'static str, Value) {
    ("sign", Value::Bool(true))
}

fn assert_senders(mut container: ContainerBuilder, expected: Senders<'_>) {
    messenger_pass(&mut container).unwrap();

    assert_eq!(
        senders_map(expected),
        argument(&container, SENDERS_LOCATOR, 0)
    );
}

fn assert_bound_to_async(container: &ContainerBuilder) {
    let mapping = handlers_mapping(container, "message_bus");
    assert_eq!(1, mapping.len());
    assert_handler_descriptor(
        container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Method(&here("DummyHandler"), "__invoke")],
        &[map(&[("from_transport", s("async"))])],
    );
}

#[test]
fn testTransportViaTagAttributeRoutesTheMessageAndBindsTheHandler() {
    let mut container = routed(&[], &["async"]);
    dummy_handler(
        &mut container,
        &[transport("async"), ("method", s("__invoke"))],
    );

    messenger_pass(&mut container).unwrap();

    assert_bound_to_async(&container);
    assert_eq!(
        senders_map(&[(&fixture("DummyMessage"), &["async"])]),
        argument(&container, SENDERS_LOCATOR, 0)
    );
}

#[test]
fn testTransportViaTagAttributeIsMergedWithTheConfiguredRouting() {
    let (dummy, second) = (fixture("DummyMessage"), fixture("SecondMessage"));
    let mut container = routed(
        &[(&dummy, &["sync"]), (&second, &["audit"])],
        &["sync", "async"],
    );
    for (id, tag) in [
        ("app.first_handler", &[transport("async")][..]),
        (
            "app.second_handler",
            &[transport("sync"), ("from_transport", s("sync"))],
        ),
        ("app.third_handler", &[transport("async")]),
    ] {
        handler_tag(&mut container, id, Some(&here("DummyHandler")), tag);
    }

    assert_senders(
        container,
        &[(&dummy, &["sync", "async"]), (&second, &["audit"])],
    );
}

#[test]
fn testTransportViaTagAttributeIsNotAddedWhenTheTransportIsRoutedByServiceId() {
    let dummy = fixture("DummyMessage");
    let mut container = routed(&[(&dummy, &["messenger.transport.async"])], &["async"]);
    dummy_handler(
        &mut container,
        &[transport("async"), ("method", s("__invoke"))],
    );

    messenger_pass(&mut container).unwrap();

    assert_bound_to_async(&container);
    assert_eq!(
        senders_map(&[(&dummy, &["messenger.transport.async"])]),
        argument(&container, SENDERS_LOCATOR, 0)
    );
}

#[test]
fn testTransportViaTagAttributeIsAddedToTheAttributeRouting() {
    let message = fixture("DummyMessageWithAttribute");
    let mut container = routed(&[], &["audit"]);
    missing_argument_type_handler(
        &mut container,
        &[("handles", s(&message)), transport("audit")],
    );

    assert_senders(
        container,
        &[(&message, &["first_sender", "second_sender", "audit"])],
    );
}

/// The routing of the test, then the one of `DummyMessage` that the handler
/// adds to the transport `audit`.
fn assert_audited(message_type: &str, sender: &str, expected: &[&str]) {
    let mut container = routed(&[(message_type, &[sender])], &["audit"]);
    dummy_handler(&mut container, &[transport("audit")]);

    assert_senders(
        container,
        &[
            (message_type, &[sender]),
            (&fixture("DummyMessage"), expected),
        ],
    );
}

#[test]
fn testTransportViaTagAttributeIsAddedToTheNamespaceRouting() {
    assert_audited(&fixture("*"), "wild", &["wild", "audit"]);
}

#[test]
fn testTransportViaTagAttributeIsAddedToTheInterfaceRouting() {
    assert_audited(
        &fixture("DummyMessageInterface"),
        "async",
        &["async", "audit"],
    );
}

#[test]
fn testTransportViaTagAttributeIsAddedToTheFallbackRouting() {
    assert_audited("*", "fallback", &["fallback", "audit"]);
}

#[test]
fn testTransportViaTagAttributeIsNotAddedWhenAWildcardRoutesToTheTransportServiceId() {
    assert_audited(
        &fixture("*"),
        "messenger.transport.audit",
        &["messenger.transport.audit"],
    );
}

#[test]
fn testTransportViaTagAttributeIsNotCheckedWithoutReceiverLocator() {
    let mut container = routed(&[], &[]);
    container.remove_definition("messenger.receiver_locator");
    dummy_handler(&mut container, &[transport("async")]);

    assert_senders(container, &[(&fixture("DummyMessage"), &["async"])]);
}

/// `$container->register('console.command.messenger_debug',
/// DebugCommand::class)->addArgument([])`.
fn debug_command(container: &mut ContainerBuilder) -> Definition {
    let definition = container.register(DEBUG, Some(DEBUG_COMMAND)).unwrap();
    definition.add_argument(Value::Array(PhpArray::new()));
    definition
}

#[test]
fn testTransportViaTagAttributeIsAddedToTheDebugCommandRouting() {
    let dummy = fixture("DummyMessage");
    let mut container = routed(&[(&dummy, &["sync"])], &["sync", "async"]);
    dummy_handler(&mut container, &[transport("async")]);
    debug_command(&mut container);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        senders_map(&[(&dummy, &["sync"])]),
        argument(&container, DEBUG, 1)
    );
    assert_eq!(
        senders_map(&[(&dummy, &["async"])]),
        argument(&container, DEBUG, 5)
    );
}

fn expect_handler_error(mut container: ContainerBuilder, handler: &str, message: &str) {
    expect_runtime(
        messenger_pass(&mut container),
        &format!("Invalid handler service \"{}\": {message}", here(handler)),
    );
}

#[test]
fn testTransportViaTagAttributeConflictingWithFromTransport() {
    let mut container = routed(&[], &[]);
    dummy_handler(
        &mut container,
        &[transport("async"), ("from_transport", s("sync"))],
    );

    expect_handler_error(
        container,
        "DummyHandler",
        "the \"transport\" and \"from_transport\" options of the \"messenger.message_handler\" tag must have the same value, \"async\" and \"sync\" given.",
    );
}

#[test]
fn testTransportViaTagAttributeMustBeAConfiguredTransport() {
    let mut container = routed(&[], &["async", "audit"]);
    dummy_handler(&mut container, &[transport("unknown")]);

    expect_handler_error(
        container,
        "DummyHandler",
        "the \"transport\" option refers to \"unknown\", which is not a configured transport (known ones are: \"async\", \"audit\").",
    );
}

#[test]
fn testTransportViaTagAttributeCannotRouteEveryMessage() {
    let mut container = routed(&[], &["async"]);
    missing_argument_type_handler(&mut container, &[("handles", s("*")), transport("async")]);

    expect_handler_error(
        container,
        "MissingArgumentTypeHandler",
        "the \"transport\" option cannot be used with \"*\" as message type.",
    );
}

#[test]
fn testTransportViaTagAttributeNeedsTheSendersLocator() {
    let mut container = container_builder("message_bus");
    transport_of(&mut container, "async", &[]);
    dummy_handler(&mut container, &[transport("async")]);

    expect_handler_error(
        container,
        "DummyHandler",
        "the \"transport\" option needs the \"messenger.senders_locator\" service, which is not defined.",
    );
}

#[test]
fn testItSetsTheReceiverNamesOnTheShowMessagesCommand() {
    let mut container = container_builder("message_bus");
    container
        .register(
            "console.command.messenger_show",
            Some("Symfony\\Component\\Messenger\\Command\\ShowMessagesCommand"),
        )
        .unwrap()
        .set_arguments(PhpArray::list([
            reference("messenger.receiver_locator"),
            Value::Null,
            Value::Null,
        ]));
    for (class, alias) in [
        (super::AMQP_RECEIVER.to_owned(), "amqp"),
        (here("DummyReceiver"), "dummy"),
    ] {
        receiver(&mut container, &class, &class, map(&[("alias", s(alias))]));
    }

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&["amqp", "dummy"]),
        argument(&container, "console.command.messenger_show", 1)
    );
}

/// `$container->getDefinition('console.command.messenger_debug')
/// ->getArgument('$middleware')`.
fn debug_middleware(container: &ContainerBuilder) -> Value {
    container
        .get_definition(DEBUG)
        .unwrap()
        .argument("$middleware")
        .unwrap()
}

/// `[[$serviceId, $class], ...]`.
type MiddlewareIds<'a> = &'a [(&'a str, Option<&'a str>)];

/// `[$busId => [[$serviceId, $class], ...], ...]`.
fn middleware_by_bus(buses: &[(&str, MiddlewareIds<'_>)]) -> Value {
    let mut array = PhpArray::new();
    for (bus_id, middleware) in buses {
        let middleware = middleware
            .iter()
            .map(|(id, class)| Value::Array(PhpArray::list([s(id), class.map_or(Value::Null, s)])));
        array.insert(Key::from(*bus_id), Value::Array(PhpArray::list(middleware)));
    }
    Value::Array(array)
}

fn middleware_parameter(ids: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        ids.iter().map(|id| Value::Array(map(&[("id", s(id))]))),
    ))
}

#[test]
fn testItAddsMiddlewareToTheDebugCommand() {
    let useless = here("UselessMiddleware");
    let mut container = container_builder("messenger.bus.foo");
    bus(&mut container, "messenger.bus.bar");
    container
        .register("messenger.bus.baz", Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .set_argument(
            0,
            IteratorArgument::new(PhpArray::list([reference(&useless)])).to_value(),
        )
        .add_tag("messenger.bus", PhpArray::new());
    container
        .register("middleware_with_factory", Some(&useless))
        .unwrap()
        .set_abstract(true);
    container.register(&useless, Some(&useless)).unwrap();
    debug_command(&mut container);
    container
        .set_parameter(
            "messenger.bus.foo.middleware",
            middleware_parameter(&["middleware_with_factory", &useless]),
        )
        .unwrap();

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        middleware_by_bus(&[
            (
                "messenger.bus.foo",
                &[
                    (
                        "messenger.bus.foo.middleware.middleware_with_factory",
                        Some(&useless)
                    ),
                    (&useless, Some(&useless)),
                ]
            ),
            ("messenger.bus.bar", &[]),
            ("messenger.bus.baz", &[(&useless, Some(&useless))]),
        ]),
        debug_middleware(&container)
    );
}

#[test]
fn testItAddsTaggedIteratorMiddlewareToTheDebugCommand() {
    let useless = here("UselessMiddleware");
    let mut container = container_builder("messenger.bus.foo");
    container
        .get_definition("messenger.bus.foo")
        .unwrap()
        .set_argument(
            0,
            IteratorArgument::tagged("app.middleware", None, false, Vec::new(), true).to_value(),
        );
    for (id, priority) in [("second_middleware", -1), ("first_middleware", 1)] {
        container
            .register(id, Some(&useless))
            .unwrap()
            .add_tag("app.middleware", map(&[("priority", Value::Int(priority))]));
    }
    debug_command(&mut container);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        middleware_by_bus(&[(
            "messenger.bus.foo",
            &[
                ("first_middleware", Some(&useless)),
                ("second_middleware", Some(&useless)),
            ]
        )]),
        debug_middleware(&container)
    );
}

/// The arguments that the container gives to `new DebugCommand()`.
type ConstructorArguments = Arc<Mutex<Option<PhpArray>>>;

/// The fixture classes, and a `DebugCommand` that keeps its arguments.
fn registry_with_debug_command(given: &ConstructorArguments) -> Arc<ClassRegistry> {
    let mut classes = (*registry()).clone();
    let given = Arc::clone(given);
    let parameters = [
        "mapping",
        "sendersMap",
        "senderAliases",
        "attributeMessages",
        "failureTransports",
        "handlerTransports",
        "middleware",
    ]
    .iter()
    .map(|name| {
        ParameterMetadata::new(name, Some("array")).with_default(Value::Array(PhpArray::new()))
    })
    .collect();
    classes.add_class(
        ClassMetadata::class(DEBUG_COMMAND)
            .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
            .with_constructor(move |arguments| {
                *given.lock().unwrap() = Some(arguments.clone());
                Ok(Value::Array(arguments.clone()))
            }),
    );
    Arc::new(classes)
}

#[test]
fn testItAddsMiddlewareToTheDebugCommandWithoutSendersLocator() {
    let useless = here("UselessMiddleware");
    let given = ConstructorArguments::default();
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry_with_debug_command(&given));
    bus(&mut container, "message_bus");
    container.register(&useless, Some(&useless)).unwrap();
    container
        .set_parameter("message_bus.middleware", middleware_parameter(&[&useless]))
        .unwrap();
    debug_command(&mut container).set_public(true);
    container
        .add_compiler_pass(
            Pass::new(MessengerPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();

    container.compile(false).unwrap();

    container
        .get(
            DEBUG,
            symfony_dependency_injection::InvalidBehavior::Exception,
        )
        .unwrap();
    let arguments = given.lock().unwrap().take().unwrap();
    let middleware = arguments
        .get(&Key::from("middleware"))
        .or_else(|| arguments.get(&Key::Int(6)))
        .unwrap_or_else(|| panic!("no middleware in {arguments:?}"));
    assert_eq!(
        &middleware_by_bus(&[("message_bus", &[(&useless, Some(&useless))])]),
        middleware
    );

    let routing = DebugRouting {
        middleware: vec![(
            "message_bus".to_owned(),
            vec![(useless.clone(), Some(useless.clone()))],
        )],
        ..DebugRouting::default()
    };
    let mut tester = CommandTester::new(
        DebugCommand::command(
            vec![("message_bus".to_owned(), Vec::new())],
            routing,
            AsMessageMap::default(),
        )
        .unwrap(),
    );
    tester
        .execute(
            map(&[("--middleware", Value::Bool(true))]),
            crate::debug_command_test::undecorated(),
        )
        .unwrap();
    assert!(tester.get_display(true).unwrap().contains(&useless));
}

#[test]
fn testItStopsOnCircularMiddlewareParentsForTheDebugCommand() {
    let mut container = container_builder("messenger.bus.foo");
    container
        .get_definition("messenger.bus.foo")
        .unwrap()
        .set_argument(0, Value::Array(PhpArray::list([reference("middleware_a")])));
    for (id, parent) in [
        ("middleware_a", "middleware_b"),
        ("middleware_b", "middleware_a"),
    ] {
        container
            .set_definition(id, Definition::child(parent))
            .unwrap();
    }
    debug_command(&mut container);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        middleware_by_bus(&[("messenger.bus.foo", &[("middleware_a", None)])]),
        debug_middleware(&container)
    );
}

#[test]
fn testItAddsRoutingToTheDebugCommand() {
    let (message, command) = (fixture("DummyMessage"), fixture("DummyCommand"));
    let senders = [
        (command.as_str(), &["first_sender"][..]),
        (&fixture("*"), &["third_sender"]),
    ];
    let mut container = routed(&senders, &["first_sender", "second_sender", "third_sender"]);
    container
        .register(&message, Some(&message))
        .unwrap()
        .add_resource_tag(
            "messenger.message",
            map(&[("transport", list(&["second_sender"]))]),
        );
    container
        .register("app.dummy_command_message", Some(&command))
        .unwrap()
        .add_resource_tag(
            "messenger.message",
            map(&[("transport", s("third_sender"))]),
        );
    let failure_transports = Value::Array(map(&[
        ("first_sender", s("third_sender")),
        ("second_sender", s("third_sender")),
    ]));
    container
        .register(
            "messenger.failure.send_failed_message_to_failure_transport_listener",
            None,
        )
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::Null,
            Value::Null,
            failure_transports.clone(),
        ]));
    debug_command(&mut container);

    messenger_pass(&mut container).unwrap();

    assert_eq!(senders_map(&senders), argument(&container, DEBUG, 1));
    assert_eq!(
        Value::Array(map(&[
            ("first_sender", s("messenger.transport.first_sender")),
            ("second_sender", s("messenger.transport.second_sender")),
            ("third_sender", s("messenger.transport.third_sender")),
        ])),
        argument(&container, DEBUG, 2)
    );
    assert_eq!(
        senders_map(&[
            (&message, &["second_sender"]),
            (&command, &["third_sender"]),
        ]),
        argument(&container, DEBUG, 3)
    );
    assert_eq!(failure_transports, argument(&container, DEBUG, 4));
}

#[test]
fn testAHandlerThatRequiresASignatureCannotBeBoundToATransportThatDoesNotSignEveryMessage() {
    let mut container = routed(&[], &["async"]);
    dummy_handler(&mut container, &[transport("async"), sign()]);

    expect_handler_error(
        container,
        "DummyHandler",
        "it requires a signature, so the \"async\" transport that its \"transport\" option refers to must sign every message; set the \"sign\" option of that transport to true.",
    );
}

#[test]
fn testAHandlerThatRequiresASignatureCanBeBoundToATransportThatSignsEveryMessageOrHandlesThemInThisProcess()
 {
    let mut container = routed(&[], &[]);
    transport_of(&mut container, "async", &[sign()]);
    transport_of(
        &mut container,
        "sync",
        &[("is_consumable", Value::Bool(false))],
    );
    for name in ["async", "sync"] {
        handler_tag(
            &mut container,
            &format!("app.{name}_handler"),
            Some(&here("DummyHandler")),
            &[transport(name), sign()],
        );
    }

    assert_senders(container, &[(&fixture("DummyMessage"), &["async", "sync"])]);
}

/// The deprecation of the routing of `message` to `transport`.
fn assert_routing_is_deprecated(message: &str, transport: &str) {
    let message = fixture(message);
    let mut container = routed(&[(&message, &[transport])], &["async"]);
    dummy_handler(&mut container, &[sign()]);

    let (result, deprecations) = collect(|| messenger_pass(&mut container));

    result.unwrap();
    let deprecations: Vec<_> = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message))
        .collect();
    assert_eq!(
        vec![format!(
            "Since symfony/messenger 8.2: Routing message \"{message}\" to the \"{transport}\" transport is deprecated. A handler of this message requires a signature, but the transport does not sign every message. Set the \"sign\" option of the transport to true, or the handler will refuse these messages in 9.0."
        )],
        deprecations
    );
}

#[test]
fn testRoutingAMessageWhoseHandlerRequiresASignatureToATransportThatDoesNotSignEveryMessageIsDeprecated()
 {
    assert_routing_is_deprecated("DummyMessage", "async");
}

#[test]
fn testRoutingAChildOfAMessageWhoseHandlerRequiresASignatureToATransportThatDoesNotSignEveryMessageIsDeprecated()
 {
    assert_routing_is_deprecated("ChildDummyMessage", "messenger.transport.async");
}

#[test]
fn testRoutingAMessageWhoseHandlerRequiresASignatureToATransportThatSignsEveryMessageOrHandlesItInThisProcessOrThroughAWildcardIsNotDeprecated()
 {
    let message = fixture("DummyMessage");
    let mut container = routed(
        &[
            (&message, &["signed", "sync", "app.sender"]),
            (&fixture("*"), &["async"]),
            ("*", &["async"]),
        ],
        &["async"],
    );
    transport_of(&mut container, "signed", &[sign()]);
    transport_of(
        &mut container,
        "sync",
        &[("is_consumable", Value::Bool(false))],
    );
    dummy_handler(&mut container, &[sign()]);
    let command_handler = fixture("DummyCommandHandler");
    handler_tag(
        &mut container,
        &command_handler,
        Some(&command_handler),
        &[sign()],
    );

    let (result, deprecations) = collect(|| messenger_pass(&mut container));

    result.unwrap();
    assert_eq!(0, deprecations.len());
    let Value::Array(senders) = argument(&container, SENDERS_LOCATOR, 0) else {
        panic!("not a map");
    };
    assert_eq!(
        Some(&list(&["signed", "sync", "app.sender"])),
        senders.get(&Key::from(message.as_str()))
    );
}
