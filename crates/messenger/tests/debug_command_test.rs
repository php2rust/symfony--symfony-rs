//! Upstream: symfony/messenger Tests/Command/DebugCommandTest.php

use std::collections::HashMap;

use php_value::{PhpArray, Value};
use symfony_console::env::putenv;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_messenger::command::{BusMapping, ClassDocComments, DebugCommand, HandlerMapping};

const FIXTURES: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\";

fn fixture(class: &str) -> String {
    format!("{FIXTURES}{class}")
}

/// The doc comments of the fixture classes (`Tests/Fixtures/*.php`), as
/// reflection reads them.
fn doc_comments() -> ClassDocComments {
    HashMap::from([
        (
            fixture("DummyCommandWithDescription"),
            "/**\n * Used whenever a test needs to show a message with a class description.\n */"
                .to_owned(),
        ),
        (
            fixture("DummyCommandWithDescriptionHandler"),
            "/**\n * Used whenever a test needs to show a message handler with a class description.\n */"
                .to_owned(),
        ),
        (
            fixture("DummyCommandWithTagOnlyDocComment"),
            "/** @internal */".to_owned(),
        ),
        (
            fixture("DummyCommandWithTagOnlyDocCommentHandler"),
            "/** @internal */".to_owned(),
        ),
    ])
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

fn undecorated() -> ExecuteOptions {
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
    let command = DebugCommand::command(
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
        doc_comments(),
    )
    .unwrap();

    let mut tester = CommandTester::new(command);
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
    let command = DebugCommand::command(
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
        doc_comments(),
    )
    .unwrap();

    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), undecorated()).unwrap();

    assert_eq!(BLOCK2, tester.get_display(true).unwrap());
}

#[test]
fn testOutputWithoutMessages() {
    let _columns = Columns::set();
    let command = DebugCommand::command(empty_buses(), doc_comments()).unwrap();

    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), undecorated()).unwrap();

    assert_eq!(BLOCK3, tester.get_display(true).unwrap());
}

#[test]
fn testExceptionOnUnknownBusArgument() {
    let _columns = Columns::set();
    let command = DebugCommand::command(empty_buses(), doc_comments()).unwrap();

    let mut tester = CommandTester::new(command);
    let e = tester
        .execute(bus_argument("unknown_bus"), undecorated())
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!(
        "Bus \"unknown_bus\" does not exist. Known buses are \"command_bus\", \"query_bus\".",
        e.message()
    );
}

#[test]
fn testComplete() {
    let _columns = Columns::set();
    // provideCompletionSuggestions()
    let cases: [(&str, &[&str], &[&str]); 1] = [("bus", &[""], &["command_bus", "query_bus"])];
    for (name, input, expected_suggestions) in cases {
        let command = DebugCommand::command(empty_buses(), doc_comments()).unwrap();
        let tester = CommandCompletionTester::new(command);
        assert_eq!(
            expected_suggestions,
            tester.complete(input).unwrap().as_slice(),
            "{name}"
        );
    }
}

#[test]
fn testOutputWithMarkup() {
    let _columns = Columns::set();
    let command = DebugCommand::command(
        vec![(
            "bus<info>".to_owned(),
            vec![message(
                &fixture("DummyCommand"),
                vec![handler("handler<info>", &[("option", "val</error>")])],
            )],
        )],
        doc_comments(),
    )
    .unwrap();

    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), undecorated()).unwrap();
    let display = tester.get_display(true).unwrap();

    assert!(display.contains("bus<info>"), "{display}");
    assert!(
        display.contains("handled by handler<info> (when option=val</error>)"),
        "{display}"
    );
}

const BLOCK0: &str = "\nMessenger\n=========\n\ncommand_bus\n-----------\n\n The following messages can be dispatched:\n\n ----------------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommand                                                    \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandHandler (when option1=1, option2=2)  \n                                                                                                             \n  Used whenever a test needs to show a message with a class description.                                     \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithDescription                                     \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithDescriptionHandler               \n                 Used whenever a test needs to show a message handler with a class description.              \n                                                                                                             \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessage                                            \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessageHandler                      \n                                                                                                             \n ----------------------------------------------------------------------------------------------------------- \n\nquery_bus\n---------\n\n The following messages can be dispatched:\n\n ----------------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQuery                                                      \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQueryHandler                                \n                                                                                                             \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessage                                            \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessageHandler (when alias=legacy)  \n                                                                                                             \n ----------------------------------------------------------------------------------------------------------- \n\n";

const BLOCK1: &str = "\nMessenger\n=========\n\nquery_bus\n---------\n\n The following messages can be dispatched:\n\n ----------------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQuery                                                      \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyQueryHandler                                \n                                                                                                             \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessage                                            \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\MultipleBusesMessageHandler (when alias=legacy)  \n                                                                                                             \n ----------------------------------------------------------------------------------------------------------- \n\n";

const BLOCK2: &str = "\nMessenger\n=========\n\ncommand_bus\n-----------\n\n The following messages can be dispatched:\n\n ---------------------------------------------------------------------------------------------------- \n  Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithTagOnlyDocComment                        \n      handled by Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandWithTagOnlyDocCommentHandler  \n                                                                                                      \n ---------------------------------------------------------------------------------------------------- \n\n";

const BLOCK3: &str = "\nMessenger\n=========\n\ncommand_bus\n-----------\n\n [WARNING] No handled message found in bus \"command_bus\".                                                               \n\nquery_bus\n---------\n\n [WARNING] No handled message found in bus \"query_bus\".                                                                 \n\n";
