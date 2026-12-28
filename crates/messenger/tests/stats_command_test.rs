//! Upstream: symfony/messenger Tests/Command/StatsCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::command::StatsCommand;
use php2rs_rustfony_messenger::container::ContainerInterface;
use php2rs_rustfony_messenger::exception::Result;
use php2rs_rustfony_messenger::transport::TransportInterface;
use php2rs_rustfony_messenger::transport::receiver::{
    MessageCountAwareInterface, ReceiverInterface,
};
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// `createStub(MessageCountAwareInterface::class)` answering `count`, or
/// `createStub(TransportInterface::class)` without one.
struct StubTransport {
    count: Option<i64>,
}

impl ReceiverInterface for StubTransport {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        self.count
            .is_some()
            .then_some(self as &dyn MessageCountAwareInterface)
    }
}

impl MessageCountAwareInterface for StubTransport {
    fn get_message_count(&self) -> Result<i64> {
        Ok(self.count.unwrap_or_default())
    }
}

impl SenderInterface for StubTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        Ok(envelope)
    }

    fn class(&self) -> String {
        "MockObject_TransportInterface".to_owned()
    }
}

impl TransportInterface for StubTransport {}

type Has = Box<dyn Fn(&str) -> bool + Send + Sync>;
type Get = Box<dyn Fn(&str) -> Arc<dyn TransportInterface> + Send + Sync>;

/// `createStub(ServiceLocator::class)` with `has` and `get` callbacks.
struct StubLocator {
    has: Has,
    get: Get,
}

impl ContainerInterface<dyn TransportInterface> for StubLocator {
    fn has(&self, id: &str) -> bool {
        (self.has)(id)
    }

    fn get(&self, id: &str) -> Option<Arc<dyn TransportInterface>> {
        Some((self.get)(id))
    }
}

fn transport(count: Option<i64>) -> Arc<dyn TransportInterface> {
    Arc::new(StubTransport { count })
}

fn names(names: &[&[u8]]) -> Vec<PhpString> {
    names.iter().map(|name| PhpString::from(*name)).collect()
}

/// `setUp()`'s command.
fn command() -> symfony_console::command::command::Command {
    let message_countable_transport = transport(Some(6));
    let simple_transport = transport(None);

    // mock a service locator
    let service_locator = StubLocator {
        get: Box::new(move |transport_name| {
            if ["message_countable", "another_message_countable"].contains(&transport_name) {
                return Arc::clone(&message_countable_transport);
            }

            Arc::clone(&simple_transport)
        }),
        has: Box::new(|transport_name| {
            ["message_countable", "simple", "another_message_countable"].contains(&transport_name)
        }),
    };

    StatsCommand::command(
        Arc::new(service_locator),
        names(&[
            b"message_countable",
            b"simple",
            b"another_message_countable",
            b"unexisting",
        ]),
    )
    .unwrap()
}

fn input(transport_names: &[&str], format: Option<&str>) -> PhpArray {
    let mut input = PhpArray::new();
    if !transport_names.is_empty() {
        input.insert(
            "transport_names",
            Value::Array(PhpArray::list(
                transport_names.iter().map(|n| Value::from(*n)),
            )),
        );
    }
    if let Some(format) = format {
        input.insert("--format", Value::from(format));
    }
    input
}

fn display(transport_names: &[&str], format: Option<&str>) -> String {
    let mut tester = CommandTester::new(command());
    tester
        .execute(input(transport_names, format), ExecuteOptions::default())
        .unwrap();
    tester.get_display(false).unwrap()
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn testWithoutArgument() {
    let display = display(&[], None);

    assert!(
        display.contains("[WARNING] The \"unexisting\" transport does not exist."),
        "{display}"
    );
    assert!(
        display.contains("message_countable           6"),
        "{display}"
    );
    assert!(
        display.contains("another_message_countable   6"),
        "{display}"
    );
    assert!(
        display.contains(
            "! [NOTE] Unable to get message count for the following transports: \"simple\"."
        ),
        "{display}"
    );
}

#[test]
fn testWithoutArgumentJsonFormat() {
    let display = display(&[], Some("json"));

    assert_eq!(
        json(
            r#"{
    "transports": {
        "message_countable": {"count": 6},
        "another_message_countable": {"count": 6}
    },
    "uncountable_transports": [
        "simple"
    ]
}"#
        ),
        json(&display)
    );
}

#[test]
fn testWithOneExistingMessageCountableTransport() {
    let display = display(&["message_countable"], None);

    assert!(
        !display.contains("[WARNING] The \"unexisting\" transport does not exist."),
        "{display}"
    );
    assert!(display.contains("message_countable   6"), "{display}");
    assert!(!display.contains("another_message_countable"), "{display}");
    assert!(
        !display.contains(
            " ! [NOTE] Unable to get message count for the following transports: \"simple\"."
        ),
        "{display}"
    );
}

#[test]
fn testWithOneExistingMessageCountableTransportJsonFormat() {
    let display = display(&["message_countable"], Some("json"));

    assert_eq!(
        json(
            r#"{
    "transports": {
        "message_countable": {"count": 6}
    }
}"#
        ),
        json(&display)
    );
}

#[test]
fn testWithMultipleExistingMessageCountableTransport() {
    let display = display(&["message_countable", "another_message_countable"], None);

    assert!(
        !display.contains("[WARNING] The \"unexisting\" transport does not exist."),
        "{display}"
    );
    assert!(
        display.contains("message_countable           6"),
        "{display}"
    );
    assert!(
        display.contains("another_message_countable   6"),
        "{display}"
    );
    assert!(
        !display.contains(
            "! [NOTE] Unable to get message count for the following transports: \"simple\"."
        ),
        "{display}"
    );
}

#[test]
fn testWithMultipleExistingMessageCountableTransportJsonFormat() {
    let display = display(
        &["message_countable", "another_message_countable"],
        Some("json"),
    );

    assert_eq!(
        json(
            r#"{
    "transports": {
        "message_countable": {"count": 6},
        "another_message_countable": {"count": 6}
    }
}"#
        ),
        json(&display)
    );
}

#[test]
fn testWithNotMessageCountableTransport() {
    let display = display(&["simple"], None);

    assert!(
        !display.contains("[WARNING] The \"unexisting\" transport does not exist."),
        "{display}"
    );
    assert!(!display.contains("message_countable"), "{display}");
    assert!(!display.contains("another_message_countable"), "{display}");
    assert!(
        display.contains(
            "! [NOTE] Unable to get message count for the following transports: \"simple\"."
        ),
        "{display}"
    );
}

#[test]
fn testWithNotExistingTransport() {
    let display = display(&["unexisting"], None);

    assert!(
        display.contains("[WARNING] The \"unexisting\" transport does not exist."),
        "{display}"
    );
    assert!(!display.contains("message_countable"), "{display}");
    assert!(!display.contains("another_message_countable"), "{display}");
    assert!(
        !display.contains(
            "! [NOTE] Unable to get message count for the following transports: \"simple\"."
        ),
        "{display}"
    );
}

#[test]
fn testTableOutputGoesToStdout() {
    let mut tester = CommandTester::new(command());
    tester.set_capture_stderr_separately(true);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(stdout.contains("Transport"), "{stdout}");
    assert!(stdout.contains("message_countable"), "{stdout}");

    assert!(stderr.contains("[WARNING]"), "{stderr}");
    assert!(stderr.contains("[NOTE]"), "{stderr}");
    assert!(!stderr.contains("Transport"), "{stderr}");
}

#[test]
fn testWarningsGoToStderrWithSpecificTransport() {
    let mut tester = CommandTester::new(command());
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&["message_countable"], None),
            ExecuteOptions::default(),
        )
        .unwrap();

    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(stdout.contains("message_countable"), "{stdout}");
    assert!(!stderr.contains("[WARNING]"), "{stderr}");
    assert!(!stderr.contains("Transport"), "{stderr}");
}

/// A locator whose `has()` is always true and whose `get()` gives a
/// transport that counts 3 messages.
fn countable_locator() -> Arc<StubLocator> {
    let message_countable_transport = transport(Some(3));
    Arc::new(StubLocator {
        get: Box::new(move |_| Arc::clone(&message_countable_transport)),
        has: Box::new(|_| true),
    })
}

#[test]
fn testWithMarkupInTransportNameJsonFormat() {
    let command = StatsCommand::command(countable_locator(), names(&[b"transport<info>"])).unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[], Some("json")),
            ExecuteOptions {
                decorated: Some(true),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    let display = tester.get_display(false).unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let data = json(&display);
    assert_eq!(
        serde_json::json!({"count": 3}),
        data["transports"]["transport<info>"]
    );
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

#[test]
fn testWithMarkupInTransportNameTextFormat() {
    let command = StatsCommand::command(countable_locator(), names(&[b"transport<info>"])).unwrap();
    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), undecorated()).unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("transport<info>"), "{display}");
}

#[test]
fn testWithMarkupInTransportNameTextFormatWarningAndNote() {
    let simple_transport = transport(None);
    let service_locator = StubLocator {
        get: Box::new(move |_| Arc::clone(&simple_transport)),
        has: Box::new(|transport_name| transport_name == "uncountable<info>"),
    };

    let command = StatsCommand::command(
        Arc::new(service_locator),
        names(&[b"missing<info>", b"uncountable<info>"]),
    )
    .unwrap();
    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), undecorated()).unwrap();
    let display = tester.get_display(false).unwrap();

    assert!(
        display.contains("[WARNING] The \"missing<info>\" transport does not exist."),
        "{display}"
    );
    assert!(display.contains("\"uncountable<info>\"."), "{display}");
}

#[test]
fn testWithInvalidUtf8InTransportNameJsonFormat() {
    let command = StatsCommand::command(countable_locator(), names(&[b"transport\xFF"])).unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(input(&[], Some("json")), undecorated())
        .unwrap();

    assert_eq!(
        serde_json::json!({"transports": {"transport\u{FFFD}": {"count": 3}}}),
        json(&tester.get_display(false).unwrap())
    );
}
