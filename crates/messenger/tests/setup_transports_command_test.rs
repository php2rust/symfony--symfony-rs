//! Upstream: symfony/messenger Tests/Command/SetupTransportsCommandTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::command::{InboxLocator, SetupTransportsCommand};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::{Result, thrown};
use php2rs_rustfony_messenger::inbox::InboxInterface;
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface;
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use php2rs_rustfony_messenger::transport::{SetupableTransportInterface, TransportInterface};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// `createStub(TransportInterface::class)`, or of
/// `SetupableTransportInterface` with `setupable`; `setup()` throws
/// `fails` when given.
#[derive(Default)]
struct StubTransport {
    setupable: bool,
    fails: Option<&'static str>,
    setups: AtomicUsize,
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

    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        self.setupable
            .then_some(self as &dyn SetupableTransportInterface)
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

impl SetupableTransportInterface for StubTransport {
    fn setup(&self) -> Result<()> {
        self.setups.fetch_add(1, Ordering::SeqCst);
        match self.fails {
            Some(message) => Err(thrown("RuntimeException", message)),
            None => Ok(()),
        }
    }
}

impl TransportInterface for StubTransport {}

fn setupable() -> Arc<StubTransport> {
    Arc::new(StubTransport {
        setupable: true,
        ..StubTransport::default()
    })
}

/// `new ServiceLocator([...])`.
fn locator(transports: &[(&str, &Arc<StubTransport>)]) -> Arc<ServiceMap<dyn TransportInterface>> {
    let mut map = ServiceMap::default();
    for (name, transport) in transports {
        map.set(*name, Arc::clone(transport) as Arc<dyn TransportInterface>);
    }
    Arc::new(map)
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn transport_argument(name: &str) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("transport", Value::from(name));
    input
}

#[test]
fn testReceiverNames() {
    let command = SetupTransportsCommand::command(
        locator(&[
            ("amqp", &setupable()),
            ("other_transport", &Arc::new(StubTransport::default())),
        ]),
        names(&["amqp", "other_transport"]),
        None,
    )
    .unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();
    let display = tester.get_display(false).unwrap();

    assert!(
        display.contains("The \"amqp\" transport was set up successfully."),
        "{display}"
    );
    assert!(
        display.contains("The \"other_transport\" transport does not support setup."),
        "{display}"
    );
}

#[test]
fn testReceiverNameArgument() {
    let command = SetupTransportsCommand::command(
        locator(&[("amqp", &setupable())]),
        names(&["amqp", "other_transport"]),
        None,
    )
    .unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(transport_argument("amqp"), ExecuteOptions::default())
        .unwrap();
    let display = tester.get_display(false).unwrap();

    assert!(
        display.contains("The \"amqp\" transport was set up successfully."),
        "{display}"
    );
}

#[test]
fn testReceiverNameArgumentNotFound() {
    let command =
        SetupTransportsCommand::command(locator(&[]), names(&["amqp", "other_transport"]), None)
            .unwrap();
    let mut tester = CommandTester::new(command);

    let e = tester
        .execute(transport_argument("not_found"), ExecuteOptions::default())
        .unwrap_err();
    assert_eq!("RuntimeException", e.class());
    assert_eq!("The \"not_found\" transport does not exist.", e.message());
}

#[test]
fn testThrowsExceptionOnTransportSetup() {
    // mock a setupable-transport, that throws
    let amqp_transport = Arc::new(StubTransport {
        setupable: true,
        fails: Some("Server not found"),
        ..StubTransport::default()
    });

    let command = SetupTransportsCommand::command(
        locator(&[("amqp", &amqp_transport)]),
        names(&["amqp"]),
        None,
    )
    .unwrap();
    let mut tester = CommandTester::new(command);

    let e = tester
        .execute(transport_argument("amqp"), ExecuteOptions::default())
        .unwrap_err();
    assert_eq!(1, amqp_transport.setups.load(Ordering::SeqCst));
    assert_eq!("RuntimeException", e.class());
    assert_eq!(
        "An error occurred while setting up the \"amqp\" transport: Server not found",
        e.message()
    );
}

/// `createMock(SetupableTransportInterface::class)`, as the inbox of a
/// transport.
impl InboxInterface for StubTransport {
    fn record(&self, _consumer: &str, _message_id: &str) -> Result<bool> {
        unreachable!("not called by the command")
    }

    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        ReceiverInterface::as_setupable(self)
    }

    fn forget(&self, _consumer: &str, _message_id: &str) -> Result<()> {
        unreachable!("not called by the command")
    }
}

fn inbox_locator(name: &str, inbox: &Arc<StubTransport>) -> InboxLocator {
    let mut map: ServiceMap<dyn InboxInterface> = ServiceMap::default();
    map.set(name, Arc::clone(inbox) as Arc<dyn InboxInterface>);
    Arc::new(map)
}

#[test]
fn testInboxesAreSetUpWithTheirTransport() {
    let inbox = setupable();

    let command = SetupTransportsCommand::command(
        locator(&[
            ("orders", &Arc::new(StubTransport::default())),
            ("invoices", &setupable()),
        ]),
        names(&["orders", "invoices"]),
        Some(inbox_locator("orders", &inbox)),
    )
    .unwrap();
    let mut tester = CommandTester::new(command);
    tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();
    let display = tester.get_display(false).unwrap();

    assert_eq!(1, inbox.setups.load(Ordering::SeqCst));
    for expected in [
        "The \"orders\" transport does not support setup.",
        "The inbox of the \"orders\" transport was set up successfully.",
        "The \"invoices\" transport was set up successfully.",
    ] {
        assert!(display.contains(expected), "{display}");
    }
    assert!(
        !display.contains("The inbox of the \"invoices\" transport"),
        "{display}"
    );
}

#[test]
fn testThrowsExceptionOnInboxSetup() {
    let inbox = Arc::new(StubTransport {
        setupable: true,
        fails: Some("Table is locked"),
        ..StubTransport::default()
    });

    let command = SetupTransportsCommand::command(
        locator(&[("orders", &setupable())]),
        names(&["orders"]),
        Some(inbox_locator("orders", &inbox)),
    )
    .unwrap();
    let mut tester = CommandTester::new(command);

    let e = tester
        .execute(transport_argument("orders"), ExecuteOptions::default())
        .unwrap_err();
    assert_eq!(1, inbox.setups.load(Ordering::SeqCst));
    assert_eq!("RuntimeException", e.class());
    assert_eq!(
        "An error occurred while setting up the inbox of the \"orders\" transport: Table is locked",
        e.message()
    );
}

#[test]
fn testComplete() {
    // provideCompletionSuggestions()
    let cases: [(&str, &[&str], &[&str]); 1] = [("transport", &[""], &["amqp", "other_transport"])];
    for (name, input, expected_suggestions) in cases {
        let command = SetupTransportsCommand::command(
            Arc::new(ServiceMap::default()),
            names(&["amqp", "other_transport"]),
            None,
        )
        .unwrap();
        let tester = CommandCompletionTester::new(command);
        let suggestions = tester.complete(input).unwrap();
        assert_eq!(expected_suggestions, suggestions.as_slice(), "{name}");
    }
}
