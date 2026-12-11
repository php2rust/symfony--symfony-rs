//! Upstream: symfony/messenger Tests/Command/FailedMessagesRetryCommandTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Object, PhpArray, Value};
use symfony_console::command::command::Command;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, EventSubscriber};
use symfony_messenger::Envelope;
use symfony_messenger::command::{
    FailedMessagesRetryCommand, FailureTransports, RetryOptions, SIGALRM, SIGTERM,
};
use symfony_messenger::container::ServiceMap;
use symfony_messenger::event_listener::SendFailedMessageToFailureTransportListener;
use symfony_messenger::exception::Result;
use symfony_messenger::message_bus::{MessageBus, MessageBusInterface};
use symfony_messenger::stamp::{SentToFailureTransportStamp, Stamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::SenderInterface;

use crate::failed_messages_show_command_test::{
    MockReceiver, assert_called_with, input, locator, with_id,
};
use crate::support::{MockSender, std_class};

/// `createMock(MessageBusInterface::class)` whose `dispatch()` returns
/// `new Envelope(new \stdClass())`.
#[derive(Default)]
struct MockBus {
    dispatched: AtomicUsize,
}

impl MessageBusInterface for MockBus {
    fn dispatch(&self, _message: Object, _stamps: Vec<Stamp>) -> Result<Envelope> {
        self.dispatched.fetch_add(1, Ordering::SeqCst);
        Ok(Envelope::new(std_class(), Vec::new()))
    }
}

fn dispatcher() -> Arc<EventDispatcher> {
    Arc::new(EventDispatcher::new())
}

fn command(
    global: &str,
    transports: FailureTransports,
    bus: Arc<dyn MessageBusInterface>,
    dispatcher: &Arc<EventDispatcher>,
) -> Command {
    FailedMessagesRetryCommand::command(
        Some(global.to_owned()),
        transports,
        bus,
        Arc::clone(dispatcher) as Arc<dyn EventDispatcherInterface>,
        RetryOptions::default(),
    )
    .unwrap()
}

/// `new MessageBus()`.
fn message_bus() -> Arc<dyn MessageBusInterface> {
    Arc::new(MessageBus::new(Vec::new()))
}

fn ids(ids: &[Value]) -> Value {
    Value::Array(PhpArray::list(ids.iter().cloned()))
}

/// `->method('find')->willReturnCallback()` over `$series`.
fn series(series: Vec<(Value, Envelope)>) -> MockReceiver {
    let series = Mutex::new(series.into_iter());
    MockReceiver {
        find: Box::new(move |id| {
            let (expected, answer) = series
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .next()
                .unwrap();
            assert!(id.identical(&expected), "{id:?}");
            Some(answer)
        }),
        ..MockReceiver::stub()
    }
}

fn force_run(global: &str, transport: Option<&str>) {
    let receiver = Arc::new(series(vec![
        (Value::Int(10), Envelope::new(std_class(), Vec::new())),
        (Value::Int(12), Envelope::new(std_class(), Vec::new())),
    ]));

    let dispatcher = dispatcher();
    let bus = Arc::new(MockBus::default());

    let mut tester = CommandTester::new(command(
        global,
        locator(&[("failure_receiver", &receiver)]),
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        &dispatcher,
    ));
    let mut entries = vec![
        ("id", ids(&[Value::Int(10), Value::Int(12)])),
        ("--force", Value::Bool(true)),
    ];
    if let Some(transport) = transport {
        entries.push(("--transport", Value::from(transport)));
    }
    tester
        .execute(input(&entries), ExecuteOptions::default())
        .unwrap();

    assert_eq!(2, receiver.finds().len());
    // message will eventually be ack'ed in Worker
    assert_eq!(2, receiver.acked());
    // the bus should be called in the worker
    assert_eq!(2, bus.dispatched.load(Ordering::SeqCst));
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
    if transport.is_none() {
        assert!(
            !display.contains("Available failure transports are:"),
            "{display}"
        );
    }
}

#[test]
fn testBasicRunWithServiceLocator() {
    force_run("failure_receiver", None);
}

#[test]
fn testBasicRunWithServiceLocatorMultipleFailedTransportsDefined() {
    let receiver = Arc::new(MockReceiver::listing(Vec::new()));

    let dispatcher = dispatcher();

    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[
            ("failure_receiver", &receiver),
            ("failure_receiver_2", &receiver),
            ("failure_receiver_3", &receiver),
        ]),
        message_bus(),
        &dispatcher,
    ));
    tester.set_inputs(["0"]);
    tester
        .execute(
            input(&[("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    let expected_lading_message = "> Available failure transports are: failure_receiver, failure_receiver_2, failure_receiver_3";
    let display = tester.get_display(false).unwrap();
    assert!(display.contains(expected_lading_message), "{display}");
}

#[test]
fn testBasicRunWithServiceLocatorWithSpecificFailureTransport() {
    force_run("failure_receiver", Some("failure_receiver"));
}

#[test]
fn testCompletingTransport() {
    let receiver = Arc::new(MockReceiver::stub());

    let tester = CommandCompletionTester::new(command(
        "failure_receiver",
        locator(&[
            ("global_receiver", &receiver),
            ("failure_receiver", &receiver),
        ]),
        message_bus(),
        &dispatcher(),
    ));

    let suggestions = tester.complete(&["--transport"]).unwrap();
    assert_eq!(
        ["global_receiver", "failure_receiver"],
        suggestions.as_slice()
    );
}

#[test]
fn testCompleteId() {
    let receiver = Arc::new(MockReceiver::listing(vec![
        with_id("2ab50dfa1fbf"),
        with_id("78c2da843723"),
    ]));

    let tester = CommandCompletionTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        message_bus(),
        &dispatcher(),
    ));

    let suggestions = tester.complete(&[""]).unwrap();

    assert_eq!(vec![Some(50)], receiver.alls());
    assert_eq!(["2ab50dfa1fbf", "78c2da843723"], suggestions.as_slice());
}

#[test]
fn testCompleteIdWithSpecifiedTransport() {
    let receiver = Arc::new(MockReceiver::listing(vec![
        with_id("2ab50dfa1fbf"),
        with_id("78c2da843723"),
    ]));

    let tester = CommandCompletionTester::new(command(
        "failure_receiver",
        locator(&[("another_receiver", &receiver)]),
        message_bus(),
        &dispatcher(),
    ));

    let suggestions = tester
        .complete(&["--transport", "another_receiver", " "])
        .unwrap();

    assert_eq!(vec![Some(50)], receiver.alls());
    assert_eq!(["2ab50dfa1fbf", "78c2da843723"], suggestions.as_slice());
}

/// `new Envelope(new \stdClass(), [new TransportMessageIdStamp('some_id')])`.
fn some_id() -> Envelope {
    Envelope::new(
        std_class(),
        vec![Arc::new(TransportMessageIdStamp::new(Value::from(
            "some_id",
        )))],
    )
}

/// Runs `['id' => ['some_id']]` with the answer `retry`, capturing the
/// error output: the standard and the error output.
fn retry_some_id() -> (String, String) {
    let receiver = Arc::new(MockReceiver::finding(Some(some_id())));

    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        message_bus(),
        &dispatcher(),
    ));
    tester.set_inputs(["retry"]);
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&[("id", ids(&[Value::from("some_id")]))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_called_with(&[Value::from("some_id")], &receiver.finds());
    (
        tester.get_display(false).unwrap(),
        tester.get_error_output(false).unwrap(),
    )
}

#[test]
fn testSuccessMessageGoesToStdout() {
    let (stdout, stderr) = retry_some_id();

    assert!(stdout.contains("All done!"), "{stdout}");
    assert!(!stderr.contains("All done!"), "{stderr}");
}

#[test]
fn testCommentsGoToStderr() {
    let (stdout, stderr) = retry_some_id();

    assert!(
        stderr.contains("Quit this command with CONTROL-C"),
        "{stderr}"
    );
    assert!(
        !stdout.contains("Quit this command with CONTROL-C"),
        "{stdout}"
    );
}

#[test]
fn testPendingMessageCountGoesToStdout() {
    let receiver = Arc::new(MockReceiver {
        count: Some(5),
        ..MockReceiver::stub()
    });

    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        message_bus(),
        &dispatcher(),
    ));
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&[("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    let stdout = tester.get_display(false).unwrap();
    let stderr = tester.get_error_output(false).unwrap();

    assert!(stdout.contains("There are"), "{stdout}");
    assert!(stdout.contains('5'), "{stdout}");
    assert!(stdout.contains("messages pending"), "{stdout}");
    assert!(!stderr.contains("messages pending"), "{stderr}");
}

#[test]
fn testSkipRunWithServiceLocator() {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::wrap(
        std_class(),
        vec![Arc::new(SentToFailureTransportStamp::new(
            "original_receiver",
        ))],
    ))));

    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        message_bus(),
        &dispatcher(),
    ));
    tester.set_inputs(["skip"]);

    tester
        .execute(
            input(&[("id", ids(&[Value::from("10")]))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.finds().len());
    assert_eq!(0, receiver.acked());
    assert_eq!(1, receiver.rejected());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
}

#[test]
fn testSkipRequeuesMessageWithoutOriginalTransportInFailureTransport() {
    let message = std_class();

    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        Arc::clone(&message),
        Vec::new(),
    ))));

    let sender = Arc::new(MockSender::default());
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set(
        "failure_receiver",
        Arc::clone(&sender) as Arc<dyn SenderInterface>,
    );

    let dispatcher = dispatcher();
    dispatcher
        .add_subscriber(Arc::new(SendFailedMessageToFailureTransportListener::new(
            Arc::new(senders),
            None,
            Vec::new(),
        )) as Arc<dyn EventSubscriber>)
        .unwrap();

    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        message_bus(),
        &dispatcher,
    ));
    tester.set_inputs(["skip"]);

    tester
        .execute(
            input(&[("id", ids(&[Value::from("10")]))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.finds().len());
    assert_eq!(0, receiver.acked());
    assert_eq!(1, receiver.rejected());
    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&message, sent[0].get_message()));
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
}

#[test]
fn testRunStopsWhenSignalWasReceivedBeforeTheWorkerWasCreated() {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        Vec::new(),
    ))));
    let bus = Arc::new(MockBus::default());

    let mut command = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        &dispatcher(),
    );

    assert_eq!(
        None,
        command
            .handler_mut::<FailedMessagesRetryCommand>()
            .unwrap()
            .handle_signal(SIGTERM)
            .unwrap()
    );

    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("id", ids(&[Value::Int(10), Value::Int(12)])),
                ("--force", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(0, receiver.acked());
    assert_eq!(0, bus.dispatched.load(Ordering::SeqCst));
    let display = tester.get_display(false).unwrap();
    assert!(!display.contains("[OK]"), "{display}");
}

#[test]
fn testRunIgnoresKeepaliveSignalReceivedBeforeTheWorkerWasCreated() {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        Vec::new(),
    ))));
    let bus = Arc::new(MockBus::default());

    let mut command = command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        &dispatcher(),
    );

    assert_eq!(
        None,
        command
            .handler_mut::<FailedMessagesRetryCommand>()
            .unwrap()
            .handle_signal(SIGALRM)
            .unwrap()
    );

    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("id", ids(&[Value::Int(10)])),
                ("--force", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(1, receiver.acked());
    assert_eq!(1, bus.dispatched.load(Ordering::SeqCst));
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
}
