//! Upstream: symfony/messenger Tests/Command/DebugCommandTest.php

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_messenger::command::{BusMapping, DebugCommand, DebugRouting, HandlerMapping};
use php2rs_rustfony_messenger::transport::sender::{AsMessage, AsMessageMap};
use rstest::rstest;
use symfony_console::env::putenv;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

const SEND_MESSAGE: &str = "Symfony\\Component\\Messenger\\Middleware\\SendMessageMiddleware";
const HANDLE_MESSAGE: &str = "Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware";
const FIXTURES: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\";

fn fixture(class: &str) -> String {
    format!("{FIXTURES}{class}")
}

/// Declares the fixture classes (`Tests/Fixtures/*.php`) as reflection
/// reads them.
fn declare_fixtures() {
    class_table::declare_interface(&fixture("DummyMessageInterface"), &[]);
    for (name, parents, interfaces, doc_comment) in [
        ("DummyCommand", &[][..], &[][..], None),
        ("DummyCommandHandler", &[], &[], None),
        ("DummyQuery", &[], &[], None),
        ("DummyQueryHandler", &[], &[], None),
        ("MultipleBusesMessage", &[], &[], None),
        ("MultipleBusesMessageHandler", &[], &[], None),
        (
            "DummyMessageWithAttribute",
            &[],
            &["DummyMessageInterface"],
            None,
        ),
        (
            "DummyMessageWithParentWithAttribute",
            &["DummyMessageWithAttribute"],
            &["DummyMessageInterface"],
            None,
        ),
        (
            "DummyCommandWithDescription",
            &[],
            &[],
            Some(
                "/**\n * Used whenever a test needs to show a message with a class description.\n */",
            ),
        ),
        (
            "DummyCommandWithDescriptionHandler",
            &[],
            &[],
            Some(
                "/**\n * Used whenever a test needs to show a message handler with a class description.\n */",
            ),
        ),
        (
            "DummyCommandWithTagOnlyDocComment",
            &[],
            &[],
            Some("/** @internal */"),
        ),
        (
            "DummyCommandWithTagOnlyDocCommentHandler",
            &[],
            &[],
            Some("/** @internal */"),
        ),
    ] {
        let mut info = ClassInfo::new(&fixture(name));
        info.parents = parents.iter().map(|parent| fixture(parent)).collect();
        info.interfaces = interfaces.iter().map(|name| fixture(name)).collect();
        class_table::declare_with_source(
            info,
            ClassKind::Class,
            ClassSource {
                doc_comment: doc_comment.map(str::to_owned),
                ..ClassSource::default()
            },
        );
    }
}

/// The `#[AsMessage]` attributes of the fixture classes.
fn attributes() -> AsMessageMap {
    let as_message = |transports: &[&str]| {
        vec![AsMessage {
            transport: transports.iter().map(|&name| name.to_owned()).collect(),
            ..AsMessage::default()
        }]
    };
    AsMessageMap(vec![
        (
            fixture("DummyMessageWithAttribute"),
            as_message(&["first_sender", "second_sender"]),
        ),
        (
            fixture("DummyMessageWithParentWithAttribute"),
            as_message(&["third_sender"]),
        ),
    ])
}

fn tester(mapping: BusMapping, routing: DebugRouting) -> CommandTester {
    declare_fixtures();
    CommandTester::new(DebugCommand::command(mapping, routing, attributes()).unwrap())
}

/// `$tester->execute($input, ['decorated' => false])`, then
/// `getDisplay(true)`.
fn display(tester: &mut CommandTester, input: &[(&str, Value)]) -> String {
    let input = input
        .iter()
        .map(|(name, value)| (Key::from(*name), value.clone()))
        .collect();
    tester.execute(input, undecorated()).unwrap();
    tester.get_display(true).unwrap()
}

fn for_message(tester: &mut CommandTester, class: &str) -> String {
    display(tester, &[("--message", Value::from(class))])
}

/// A map of lists of names.
fn map(entries: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    entries
        .iter()
        .map(|(key, values)| {
            let values = values.iter().map(|&value| value.to_owned()).collect();
            ((*key).to_owned(), values)
        })
        .collect()
}

/// The service ids `messenger.transport.<alias>` of the transports.
fn sender_aliases(names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .map(|&name| (name.to_owned(), format!("messenger.transport.{name}")))
        .collect()
}

fn failures(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|&(name, failure)| (name.to_owned(), failure.to_owned()))
        .collect()
}

/// One bus that handles `DummyCommand` with `DummyCommandHandler`.
fn dummy_command_bus(bus: &str, options: &[(&str, &str)]) -> BusMapping {
    vec![(
        bus.to_owned(),
        vec![message(
            &fixture("DummyCommand"),
            vec![handler(&fixture("DummyCommandHandler"), options)],
        )],
    )]
}

fn empty_bus() -> BusMapping {
    vec![("command_bus".to_owned(), Vec::new())]
}

fn options(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

fn handler(class: &str, pairs: &[(&str, &str)]) -> HandlerMapping {
    (class.to_owned(), options(pairs))
}

fn message(class: &str, handlers: Vec<HandlerMapping>) -> (String, Vec<HandlerMapping>) {
    (class.to_owned(), handlers)
}

/// `setUp()` and `tearDown()`: `COLUMNS=120` for the test's duration.
struct Columns;

impl Columns {
    fn set() -> Self {
        putenv("COLUMNS", Some("120"));
        Self
    }
}

impl Drop for Columns {
    fn drop(&mut self) {
        putenv("COLUMNS", None);
    }
}

pub(crate) fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

fn bus_argument(bus: &str) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("bus", Value::from(bus));
    input
}

fn empty_buses() -> BusMapping {
    vec![
        ("command_bus".to_owned(), Vec::new()),
        ("query_bus".to_owned(), Vec::new()),
    ]
}

#[test]
fn testOutput() {
    let _columns = Columns::set();
    let multiple_buses_message_handler = fixture("MultipleBusesMessageHandler");
    let mut tester = tester(
        vec![
            (
                "command_bus".to_owned(),
                vec![
                    message(
                        &fixture("DummyCommand"),
                        vec![handler(
                            &fixture("DummyCommandHandler"),
                            &[("option1", "1"), ("option2", "2")],
                        )],
                    ),
                    message(
                        &fixture("DummyCommandWithDescription"),
                        vec![handler(&fixture("DummyCommandWithDescriptionHandler"), &[])],
                    ),
                    message(
                        &fixture("MultipleBusesMessage"),
                        vec![handler(
                            &multiple_buses_message_handler,
                            &[("alias", &multiple_buses_message_handler)],
                        )],
                    ),
                ],
            ),
            (
                "query_bus".to_owned(),
                vec![
                    message(
                        &fixture("DummyQuery"),
                        vec![handler(&fixture("DummyQueryHandler"), &[])],
                    ),
                    message(
                        &fixture("MultipleBusesMessage"),
                        vec![handler(
                            &multiple_buses_message_handler,
                            &[("alias", "legacy")],
                        )],
                    ),
                ],
            ),
        ],
        DebugRouting::default(),
    );

    tester.execute(PhpArray::new(), undecorated()).unwrap();

    assert_eq!(BLOCK0, tester.get_display(true).unwrap());

    tester
        .execute(bus_argument("query_bus"), undecorated())
        .unwrap();

    assert_eq!(BLOCK1, tester.get_display(true).unwrap());
}

#[test]
fn testOutputIgnoresTagOnlyDocComments() {
    let _columns = Columns::set();
    let mut tester = tester(
        vec![(
            "command_bus".to_owned(),
            vec![message(
                &fixture("DummyCommandWithTagOnlyDocComment"),
                vec![handler(
                    &fixture("DummyCommandWithTagOnlyDocCommentHandler"),
                    &[],
                )],
            )],
        )],
        DebugRouting::default(),
    );

    tester.execute(PhpArray::new(), undecorated()).unwrap();

    assert_eq!(BLOCK2, tester.get_display(true).unwrap());
}

#[test]
fn testOutputWithoutMessages() {
    let _columns = Columns::set();
    let mut tester = tester(empty_buses(), DebugRouting::default());

    tester.execute(PhpArray::new(), undecorated()).unwrap();

    assert_eq!(BLOCK3, tester.get_display(true).unwrap());
}

#[test]
fn testExceptionOnUnknownBusArgument() {
    let _columns = Columns::set();
    let mut tester = tester(empty_buses(), DebugRouting::default());

    let e = tester
        .execute(bus_argument("unknown_bus"), undecorated())
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!(
        "Bus \"unknown_bus\" does not exist. Known buses are \"command_bus\", \"query_bus\".",
        e.message()
    );
}

#[rstest]
#[case::bus("", &["command_bus", "query_bus"])]
#[case::message("--message=", &[
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommand",
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessageInterface",
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessageWithAttribute",
])]
fn testComplete(#[case] input: &str, #[case] expected_suggestions: &[&str]) {
    let _columns = Columns::set();
    declare_fixtures();
    let command = DebugCommand::command(
        vec![
            (
                "command_bus".to_owned(),
                vec![message(&fixture("DummyCommand"), Vec::new())],
            ),
            ("query_bus".to_owned(), Vec::new()),
        ],
        DebugRouting {
            senders_map: map(&[
                (&fixture("DummyMessageInterface"), &[]),
                ("*", &[]),
                ("App\\Message\\*", &[]),
            ]),
            attribute_messages: map(&[(&fixture("DummyMessageWithAttribute"), &[])]),
            ..DebugRouting::default()
        },
        attributes(),
    )
    .unwrap();
    let tester = CommandCompletionTester::new(command);
    assert_eq!(
        expected_suggestions,
        tester.complete(&[input]).unwrap().as_slice()
    );
}

#[test]
fn testOutputWithMarkup() {
    let _columns = Columns::set();
    let mut tester = tester(
        vec![(
            "bus<info>".to_owned(),
            vec![message(
                &fixture("DummyCommand"),
                vec![handler("handler<info>", &[("option", "val</error>")])],
            )],
        )],
        DebugRouting::default(),
    );

    tester.execute(PhpArray::new(), undecorated()).unwrap();
    let display = tester.get_display(true).unwrap();

    assert!(display.contains("bus<info>"), "{display}");
    assert!(
        display.contains("handled by handler<info> (when option=val</error>)"),
        "{display}"
    );
}

#[test]
fn testOutputWithMiddleware() {
    let _columns = Columns::set();
    let mut mapping = dummy_command_bus("command_bus", &[]);
    mapping.push(("query_bus".to_owned(), Vec::new()));
    let mut tester = tester(
        mapping,
        DebugRouting {
            middleware: vec![
                (
                    "command_bus".to_owned(),
                    vec![
                        middleware("command_bus.middleware.send_message", SEND_MESSAGE),
                        middleware("command_bus.middleware.handle_message", HANDLE_MESSAGE),
                    ],
                ),
                ("query_bus".to_owned(), Vec::new()),
            ],
            ..DebugRouting::default()
        },
    );

    let display = display(&mut tester, &[("--middleware", Value::Bool(true))]);
    let position = |text: &str| display.find(text).unwrap();

    assert!(display.contains("The following middleware are called, in this order:"));
    assert!(display.contains(SEND_MESSAGE));
    assert!(display.contains(HANDLE_MESSAGE));
    assert!(
        position("command_bus.middleware.send_message")
            < position("command_bus.middleware.handle_message")
    );
    assert!(
        position("command_bus.middleware.handle_message")
            < position("The following messages can be dispatched:")
    );
    assert!(display.contains("query_bus\n---------\n\n No middleware registered."));
}

fn middleware(id: &str, class: &str) -> (String, Option<String>) {
    (id.to_owned(), Some(class.to_owned()))
}

#[test]
fn testOutputWithMiddlewareForASpecificBus() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_buses(),
        DebugRouting {
            middleware: vec![
                (
                    "command_bus".to_owned(),
                    vec![middleware(
                        "command_bus.middleware.send_message",
                        SEND_MESSAGE,
                    )],
                ),
                (
                    "query_bus".to_owned(),
                    vec![middleware(
                        "query_bus.middleware.handle_message",
                        HANDLE_MESSAGE,
                    )],
                ),
            ],
            ..DebugRouting::default()
        },
    );

    let display = display(
        &mut tester,
        &[
            ("bus", Value::from("query_bus")),
            ("--middleware", Value::Bool(true)),
        ],
    );

    assert!(display.contains("query_bus.middleware.handle_message"));
    assert!(!display.contains("command_bus"));
}

#[test]
fn testOutputDoesNotIncludeMiddlewareByDefault() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            middleware: vec![(
                "command_bus".to_owned(),
                vec![middleware(
                    "command_bus.middleware.handle_message",
                    HANDLE_MESSAGE,
                )],
            )],
            ..DebugRouting::default()
        },
    );

    assert!(!display(&mut tester, &[]).contains("command_bus.middleware.handle_message"));
}

#[test]
fn testOutputIncludesRoutingInformationAndGlobalTransportRules() {
    let _columns = Columns::set();
    let mut mapping = dummy_command_bus("command_bus", &[]);
    mapping.extend(dummy_command_bus("event_bus", &[]));
    let mut tester = tester(
        mapping,
        DebugRouting {
            senders_map: map(&[
                (&fixture("DummyCommand"), &["messenger.transport.async"]),
                (
                    &fixture("DummyMessageInterface"),
                    &["messenger.transport.async"],
                ),
                ("App\\Message\\*", &["messenger.transport.async"]),
                ("*", &["messenger.transport.fallback"]),
            ]),
            sender_aliases: sender_aliases(&["async", "fallback", "unused"]),
            ..DebugRouting::default()
        },
    );

    let display = display(&mut tester, &[]);

    assert_eq!(2, display.matches("routed to async").count());
    assert_eq!(1, display.matches("Transports").count());
    assert!(display.contains(&format!(
        "{} (interface, matches implementers)",
        fixture("DummyMessageInterface")
    )));
    assert!(display.contains("App\\Message\\* (namespace)"));
    assert!(display.contains("* (fallback for messages with no other route)"));
    assert!(display.contains("unused"));
    assert!(display.contains("No routing rules."));
    assert!(!display.contains("[WARNING]"));
    assert_eq!(1, display.matches(CAVEAT).count());
}

const CAVEAT: &str = "TransportNamesStamp can override this routing at dispatch time.";

#[test]
fn testOutputForMessageResolvesHandlersAndRouting() {
    let _columns = Columns::set();
    let mut tester = tester(
        vec![(
            "command_bus".to_owned(),
            vec![message(
                &fixture("DummyMessageInterface"),
                vec![handler(&fixture("DummyCommandHandler"), &[])],
            )],
        )],
        DebugRouting {
            senders_map: map(&[
                (
                    &fixture("DummyMessageInterface"),
                    &["messenger.transport.configured"],
                ),
                (
                    &fixture("DummyCommand"),
                    &["messenger.transport.configured"],
                ),
            ]),
            sender_aliases: sender_aliases(&[
                "configured",
                "first_sender",
                "second_sender",
                "failed",
                "unrelated_failure",
            ]),
            attribute_messages: with_attribute(),
            failure_transports: failures(&[
                ("configured", "messenger.transport.failed"),
                ("first_sender", "messenger.transport.unrelated_failure"),
            ]),
            ..DebugRouting::default()
        },
    );

    let display = for_message(&mut tester, &fixture("DummyMessageWithAttribute"));

    assert!(display.contains(&fixture("DummyMessageWithAttribute")));
    assert!(display.contains(&format!("handled by {}", fixture("DummyCommandHandler"))));
    assert!(display.contains("routed to configured"));
    assert!(display.contains(&format!(
        "{} (interface, matches implementers)",
        fixture("DummyMessageInterface")
    )));
    assert!(!display.contains(&format!("{}\n", fixture("DummyCommand"))));
    for absent in [
        "routed to first_sender",
        "routed to second_sender",
        "first_sender",
        "second_sender",
        "unrelated_failure",
    ] {
        assert!(!display.contains(absent), "{absent}");
    }
    assert!(display.contains("failed messages are routed to failed"));
}

/// `DummyMessageWithAttribute` with its transports, as `MessengerPass`
/// finds it.
fn with_attribute() -> Vec<(String, Vec<String>)> {
    map(&[(
        &fixture("DummyMessageWithAttribute"),
        &["first_sender", "second_sender"],
    )])
}

/// The rule of `DummyMessageWithAttribute` that comes from its attribute.
fn attribute_rule() -> String {
    format!(
        "{} (from #[AsMessage])",
        fixture("DummyMessageWithAttribute")
    )
}

#[test]
fn testOutputIncludesEffectiveAttributeRoutingRule() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            sender_aliases: sender_aliases(&["first_sender", "second_sender"]),
            attribute_messages: with_attribute(),
            ..DebugRouting::default()
        },
    );

    let display = display(&mut tester, &[]);
    assert_eq!(2, display.matches(&attribute_rule()).count());
}

#[test]
fn testOutputIncludesFailureTransportRoutes() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            senders_map: map(&[(&fixture("DummyCommand"), &["messenger.transport.async"])]),
            sender_aliases: sender_aliases(&["async", "audit", "failed"]),
            failure_transports: failures(&[
                ("async", "messenger.transport.failed"),
                ("audit", "failed"),
                ("failed", "failed"),
            ]),
            ..DebugRouting::default()
        },
    );

    let display = display(&mut tester, &[]);

    assert_eq!(
        2,
        display
            .matches("failed messages are routed to failed")
            .count()
    );
    assert!(
        display.contains("audit\n    No routing rules.\n    failed messages are routed to failed")
    );
}

#[test]
fn testOutputForMessageIncludesOnlyEffectiveWildcardRule() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            senders_map: map(&[
                (&fixture("*"), &["messenger.transport.namespace"]),
                ("*", &["messenger.transport.fallback"]),
                (&fixture("DummyQuery"), &["messenger.transport.unrelated"]),
            ]),
            sender_aliases: sender_aliases(&["namespace", "fallback", "unrelated"]),
            ..DebugRouting::default()
        },
    );

    let display = for_message(&mut tester, &fixture("DummyCommand"));

    assert!(display.contains("routed to namespace"));
    assert!(display.contains(&format!("{} (namespace)", fixture("*"))));
    assert!(!display.contains("fallback"));
    assert!(!display.contains("unrelated"));
}

#[test]
fn testOutputForMessageIncludesOnlyEffectiveAttributeRules() {
    let _columns = Columns::set();
    let mut attribute_messages = with_attribute();
    attribute_messages.extend(map(&[
        (
            &fixture("DummyMessageWithParentWithAttribute"),
            &["third_sender"],
        ),
        (&fixture("DummyCommand"), &["unrelated"]),
    ]));
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            sender_aliases: sender_aliases(&[
                "first_sender",
                "second_sender",
                "third_sender",
                "unrelated",
            ]),
            attribute_messages,
            ..DebugRouting::default()
        },
    );

    let class = fixture("DummyMessageWithParentWithAttribute");
    let display = for_message(&mut tester, &class);

    assert_eq!(2, display.matches(&attribute_rule()).count());
    assert_eq!(2, display.matches(&class).count());
    assert!(!display.contains("unrelated"));
}

#[test]
fn testOutputForMessageAcceptsALeadingBackslash() {
    let _columns = Columns::set();
    let mut tester = tester(
        dummy_command_bus("command_bus", &[]),
        DebugRouting {
            senders_map: map(&[(&fixture("DummyCommand"), &["messenger.transport.async"])]),
            sender_aliases: sender_aliases(&["async"]),
            ..DebugRouting::default()
        },
    );

    let display = for_message(&mut tester, &format!("\\{}", fixture("DummyCommand")));

    assert!(display.contains(&format!("handled by {}", fixture("DummyCommandHandler"))));
    assert!(display.contains("routed to async"));
    assert!(!display.contains("not routed"));
}

#[test]
fn testOutputForMessageResolvesAttributeRulesOfUnregisteredMessages() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            sender_aliases: sender_aliases(&["first_sender", "second_sender"]),
            ..DebugRouting::default()
        },
    );

    let display = for_message(&mut tester, &fixture("DummyMessageWithAttribute"));

    assert!(display.contains("routed to first_sender"));
    assert!(display.contains("routed to second_sender"));
    assert_eq!(2, display.matches(&attribute_rule()).count());
    assert!(!display.contains("No routing rules apply to this message."));
}

#[test]
fn testOutputKeepsTheAttributeAnnotationWhenAHandlerDeclaresATransport() {
    let _columns = Columns::set();
    let class = fixture("DummyMessageWithAttribute");
    let mut tester = tester(
        vec![(
            "command_bus".to_owned(),
            vec![message(
                &class,
                vec![handler(
                    &fixture("DummyCommandHandler"),
                    &[("from_transport", "audit")],
                )],
            )],
        )],
        DebugRouting {
            sender_aliases: sender_aliases(&["first_sender", "second_sender", "audit"]),
            attribute_messages: with_attribute(),
            handler_transports: map(&[(&class, &["audit"])]),
            ..DebugRouting::default()
        },
    );
    let handler_rule = format!("{class} (from #[AsMessageHandler])");

    let of_message = for_message(&mut tester, &class);

    assert_eq!(2, of_message.matches(&attribute_rule()).count());
    assert_eq!(1, of_message.matches(&handler_rule).count());
    assert!(of_message.contains("audit"));

    let of_all = display(&mut tester, &[]);

    assert_eq!(2, of_all.matches(&attribute_rule()).count());
    assert_eq!(1, of_all.matches(&handler_rule).count());
}

#[test]
fn testOutputDoesNotListAttributeRuleOverriddenByConfigurationUsingSameTransport() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            senders_map: map(&[(&fixture("DummyMessageInterface"), &["first_sender"])]),
            sender_aliases: sender_aliases(&["first_sender", "second_sender"]),
            attribute_messages: with_attribute(),
            ..DebugRouting::default()
        },
    );

    assert!(!display(&mut tester, &[]).contains(&attribute_rule()));
}

#[test]
fn testOutputForUnroutedMessageIncludesStampCaveat() {
    let _columns = Columns::set();
    let mut tester = tester(empty_bus(), DebugRouting::default());

    let display = for_message(&mut tester, &fixture("DummyCommand"));

    assert!(display.contains("not routed"));
    assert!(display.contains(CAVEAT));
    assert!(display.contains("No transports are configured."));
}

#[test]
fn testOutputForUnroutedMessageDoesNotListUnrelatedTransports() {
    let _columns = Columns::set();
    let mut tester = tester(
        empty_bus(),
        DebugRouting {
            senders_map: map(&[(&fixture("DummyQuery"), &["messenger.transport.async"])]),
            sender_aliases: sender_aliases(&["async"]),
            ..DebugRouting::default()
        },
    );

    let display = for_message(&mut tester, &fixture("DummyCommand"));

    assert!(display.contains("not routed"));
    assert!(display.contains("No routing rules apply to this message."));
    assert!(!display.contains("async"));
}

#[test]
fn testOutputWarnsAboutHandlersBoundToAnUnknownTransport() {
    let _columns = Columns::set();
    let dummy_command_handler = fixture("DummyCommandHandler");
    let mut tester = tester(
        vec![(
            "command_bus".to_owned(),
            vec![message(
                &fixture("DummyCommand"),
                vec![
                    handler(&dummy_command_handler, &[("from_transport", "ghost")]),
                    handler(&dummy_command_handler, &[("from_transport", "async")]),
                ],
            )],
        )],
        DebugRouting {
            senders_map: map(&[(&fixture("DummyCommand"), &["messenger.transport.async"])]),
            sender_aliases: sender_aliases(&["async"]),
            ..DebugRouting::default()
        },
    );

    let display = display(&mut tester, &[]);

    assert!(display.contains("transport \"ghost\" is not configured"));
    assert_eq!(1, display.matches("is not configured").count());
}

#[test]
fn testOutputDoesNotWarnAboutBoundHandlersWithoutConfiguredTransports() {
    let _columns = Columns::set();
    let mut tester = tester(
        dummy_command_bus("command_bus", &[("from_transport", "ghost")]),
        DebugRouting::default(),
    );

    assert!(!display(&mut tester, &[]).contains("is not configured"));
}

const BLOCK0: &str = "\nMessenger\n=========\n\ncommand_bus\n-----------\n\n The following messages can be dispatched:\n\n ----------------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommand                                                    \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandHandler (when option1=1, option2=2)  \n                                                                                                             \n  Used whenever a test needs to show a message with a class description.                                     \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithDescription                                     \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithDescriptionHandler               \n                 Used whenever a test needs to show a message handler with a class description.              \n                                                                                                             \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessage                                            \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessageHandler                      \n                                                                                                             \n ----------------------------------------------------------------------------------------------------------- \n\nquery_bus\n---------\n\n The following messages can be dispatched:\n\n ----------------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQuery                                                      \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQueryHandler                                \n                                                                                                             \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessage                                            \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessageHandler (when alias=legacy)  \n                                                                                                             \n ----------------------------------------------------------------------------------------------------------- \n\n";

const BLOCK1: &str = "\nMessenger\n=========\n\nquery_bus\n---------\n\n The following messages can be dispatched:\n\n ----------------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQuery                                                      \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQueryHandler                                \n                                                                                                             \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessage                                            \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessageHandler (when alias=legacy)  \n                                                                                                             \n ----------------------------------------------------------------------------------------------------------- \n\n";

const BLOCK2: &str = "\nMessenger\n=========\n\ncommand_bus\n-----------\n\n The following messages can be dispatched:\n\n ---------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithTagOnlyDocComment                        \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithTagOnlyDocCommentHandler  \n                                                                                                      \n ---------------------------------------------------------------------------------------------------- \n\n";

const BLOCK3: &str = "\nMessenger\n=========\n\ncommand_bus\n-----------\n\n [WARNING] No handled message found in bus \"command_bus\".                                                               \n\nquery_bus\n---------\n\n [WARNING] No handled message found in bus \"query_bus\".                                                                 \n\n";
