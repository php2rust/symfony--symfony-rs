//! Upstream: symfony/messenger Tests/Command/FailedMessagesRetryCommandTest.php

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::command::{
    FailedMessagesRetryCommand, FailureTransports, RetryOptions, SIGALRM, SIGINT, SIGQUIT, SIGTERM,
};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::WorkerStartedEvent;
use php2rs_rustfony_messenger::event_listener::SendFailedMessageToFailureTransportListener;
use php2rs_rustfony_messenger::exception::{MessengerException, Result, thrown};
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::message_bus::{MessageBus, MessageBusInterface};
use php2rs_rustfony_messenger::middleware::{
    DecodeFailedMessageMiddleware, FailedMessageProcessingMiddleware, HandleMessageMiddleware,
    Middleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    ConsumedByWorkerStamp, ReceivedStamp, RedeliveryStamp, SentToFailureTransportStamp, Stamp,
    TransportMessageIdStamp, TrustStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::{
    ListableReceiverInterface, ReceiverInterface,
};
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use php2rs_rustfony_messenger::worker::Worker;
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_console::application::Application;
use symfony_console::command::command::Command;
use symfony_console::command::signalable_command_interface::SignalableCommandInterface;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface, EventSubscriber, Listener,
};

use crate::failed_messages_show_command_test::{
    IDS_AND_FILTER, INVALID_ARGUMENT_EXCEPTION, MockReceiver, RUNTIME_EXCEPTION, another_class,
    assert_called_with, holding, input, listed, locator, run_by_symfony_cli, thrown_by, with_id,
};
use crate::harness::message_text;
use crate::support::{
    DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, MockSender, RecordingBus, dummy_message, senders_map,
    std_class,
};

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
            display.contains(
                "To retry all the messages, run symfony console messenger:consume failure_receiver"
            ),
            "{display}"
        );
        assert!(
            !display.contains("Available failure transports are:"),
            "{display}"
        );
    }
}

#[test]
fn testBasicRunWithServiceLocator() {
    run_by_symfony_cli();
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

const CANNOT_REQUEUE: &str = "Cannot requeue the skipped message";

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

    let (_, message) = thrown_by(&mut tester, &[("id", ids(&[Value::from("10")]))]);

    assert_eq!(1, receiver.finds().len());
    assert_eq!(0, receiver.acked());
    assert_eq!(0, receiver.rejected());
    assert!(message.contains(CANNOT_REQUEUE), "{message}");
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
            .handle_signal(SIGTERM, Some(0))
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
            .handle_signal(SIGALRM, Some(0))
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

/// `['id' => [...], '--force' => true, ...]`.
fn forced(id_list: &[&str], redispatch: bool) -> PhpArray {
    let id_list: Vec<Value> = id_list.iter().map(|id| Value::from(*id)).collect();
    let mut entries = vec![("id", ids(&id_list)), ("--force", Value::Bool(true))];
    if redispatch {
        entries.push(("--redispatch", Value::Bool(true)));
    }
    input(&entries)
}

fn failed_id() -> Stamp {
    Arc::new(TransportMessageIdStamp::new(Value::from("failed-id")))
}

/// Runs `['id' => ['failed-id'], '--force' => true]` on a transport that
/// finds `$envelope`, and expects its success.
fn retry(envelope: Envelope, bus: Arc<dyn MessageBusInterface>, redispatch: bool) {
    let receiver = Arc::new(MockReceiver::finding(Some(envelope)));
    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        bus,
        &dispatcher(),
    ));
    tester
        .execute(
            forced(&["failed-id"], redispatch),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.acked());
    assert_eq!(0, receiver.rejected());
    assert_called_with(&[Value::from("failed-id")], &receiver.finds());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
}

#[test]
fn testRedispatchRunWithServiceLocator() {
    let message = std_class();
    let redelivery_stamp: Stamp = Arc::new(RedeliveryStamp::new(2, None));
    let bus = Arc::new(RecordingBus::default());

    retry(
        Envelope::new(
            Arc::clone(&message),
            vec![
                Arc::new(ReceivedStamp::new("async")),
                Arc::new(ConsumedByWorkerStamp::new()),
                Arc::new(SentToFailureTransportStamp::new("async")),
                failed_id(),
                Arc::clone(&redelivery_stamp),
            ],
        ),
        Arc::clone(&bus) as _,
        true,
    );

    let dispatched = bus.one();
    assert!(Arc::ptr_eq(&message, dispatched.get_message()));
    for class in [
        ReceivedStamp::CLASS,
        ConsumedByWorkerStamp::CLASS,
        SentToFailureTransportStamp::CLASS,
        TransportMessageIdStamp::CLASS,
    ] {
        assert!(dispatched.last(class).is_none(), "{class}");
    }
    assert!(crate::support::same_stamp(
        &redelivery_stamp,
        &dispatched.last(RedeliveryStamp::CLASS).unwrap()
    ));
}

/// A `DummyMessage('a')` that failed to decode, in the failure transport.
fn undecoded(serializer: &Arc<dyn SerializerInterface>) -> Envelope {
    let encoded = serializer
        .encode(&Envelope::new(
            crate::php_serializer_test::dummy_message("a"),
            Vec::new(),
        ))
        .unwrap();

    MessengerException::wrap_decoding_failure(encoded, "Could not decode.").with([
        Arc::new(SentToFailureTransportStamp::new("async")) as Stamp,
        failed_id(),
    ])
}

fn php_serializer() -> Arc<dyn SerializerInterface> {
    crate::signing_serializer_test::load();
    Arc::new(PhpSerializer::new())
}

/// The middleware that decode a failure and process it again.
fn decoding(
    serializer: &Arc<dyn SerializerInterface>,
    failure_transport_names: Option<&[&str]>,
) -> Vec<Middleware> {
    let names = failure_transport_names.map(|names| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    });
    let mut serializers: ServiceMap<dyn SerializerInterface> = ServiceMap::default();
    serializers.set("async", Arc::clone(serializer));
    vec![
        Arc::new(
            DecodeFailedMessageMiddleware::new(Arc::new(serializers))
                .with_failure_transport_names(names.clone()),
        ),
        Arc::new(FailedMessageProcessingMiddleware::new(names)),
    ]
}

/// `new SendMessageMiddleware(new SendersLocator([DummyMessage::class =>
/// ['async']], ...))`.
pub(crate) fn sending_to(transport: &Arc<InMemoryTransport>) -> Middleware {
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("async", Arc::clone(transport) as Arc<dyn SenderInterface>);
    Arc::new(SendMessageMiddleware::new(
        Arc::new(SendersLocator::new(
            senders_map(&[(DUMMY_MESSAGE, &["async"])]),
            Arc::new(senders),
        )),
        None,
        true,
    ))
}

#[test]
fn testRedispatchDecodesADecodingFailureWithTheSerializerOfItsOriginalTransport() {
    for names in [None, Some(&["failure_receiver"][..])] {
        let serializer = php_serializer();
        let transport = Arc::new(InMemoryTransport::new(None, None));
        let mut middleware = decoding(&serializer, names);
        middleware.push(sending_to(&transport));

        retry(
            undecoded(&serializer),
            Arc::new(MessageBus::new(middleware)),
            true,
        );

        let sent = transport.get_sent().unwrap();
        assert_eq!(1, sent.len());
        assert_eq!("a", message_text(sent[0].get_message()));
        assert_eq!(0, sent[0].all_of(SentToFailureTransportStamp::CLASS).len());
    }
}

#[test]
fn testRedispatchDecodesADecodingFailureOnARestrictedBus() {
    let serializer = php_serializer();
    let transport = Arc::new(InMemoryTransport::new(None, None));
    let mut middleware = decoding(&serializer, Some(&["failure_receiver"]));
    middleware.push(sending_to(&transport));

    retry(
        undecoded(&serializer),
        Arc::new(
            MessageBus::new(middleware)
                .with_message_types(vec![DUMMY_MESSAGE_INTERFACE.to_owned()]),
        ),
        true,
    );

    let sent = transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert_eq!("a", message_text(sent[0].get_message()));
}

#[test]
fn testRetryRunsTheHandlersOfTheOriginalTransportOfADecodingFailure() {
    for names in [None, Some(&["failure_receiver"][..])] {
        let serializer = php_serializer();
        let outcomes: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen = Arc::clone(&outcomes);
        let handler = HandlerDescriptor::closure(
            move |args| {
                let Some(Value::Object(message)) = args.first() else {
                    panic!("no message");
                };
                seen.lock().unwrap().push(message_text(message));
                Ok(Value::Null)
            },
            input(&[("from_transport", Value::from("async"))]),
        );
        let mut middleware = decoding(&serializer, names);
        middleware.push(Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                DUMMY_MESSAGE.to_owned(),
                vec![handler],
            )])),
            false,
            None,
        )));

        retry(
            undecoded(&serializer),
            Arc::new(MessageBus::new(middleware)),
            false,
        );

        assert_eq!(vec!["a".to_owned()], *outcomes.lock().unwrap());
    }
}

#[test]
fn testRedispatchKeepsTheMessageWhenTheBusThrows() {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        vec![
            Arc::new(SentToFailureTransportStamp::new("async")),
            failed_id(),
        ],
    ))));
    let bus = RecordingBus {
        throws: Some(thrown("RuntimeException", "Transport is down")),
        ..RecordingBus::default()
    };
    let mut tester = CommandTester::new(command(
        "failure_receiver",
        locator(&[("failure_receiver", &receiver)]),
        Arc::new(bus),
        &dispatcher(),
    ));
    tester
        .execute(
            forced(&["failed-id", "other-id"], true),
            ExecuteOptions::default(),
        )
        .unwrap();

    // every id is still attempted, and the run does not report success
    assert_eq!(2, receiver.finds().len());
    assert_eq!(0, receiver.acked());
    assert_eq!(0, receiver.rejected());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Transport is down"), "{display}");
    assert!(!display.contains("[OK] All done!"), "{display}");
}

/// `createFailedEnvelope($id, $failedAt)`.
fn create_failed_envelope(id: i64, failed_at: &str) -> Envelope {
    listed(std_class(), id, Some(failed_at))
}

/// Runs the command, forced, on a transport that holds `$envelopes`, and
/// expects it to retry `$expectedIds`.
fn retry_filtered(
    envelopes: Vec<Envelope>,
    expected_ids: &[i64],
    clock: Option<Arc<dyn PsrClockInterface>>,
    options: &[(&str, &str)],
) {
    let receiver = Arc::new(holding(envelopes, expected_ids));
    let bus = Arc::new(MockBus::default());
    let mut tester = CommandTester::new(
        FailedMessagesRetryCommand::command(
            Some("failure_receiver".to_owned()),
            locator(&[("failure_receiver", &receiver)]),
            Arc::clone(&bus) as _,
            dispatcher(),
            RetryOptions {
                clock,
                ..RetryOptions::default()
            },
        )
        .unwrap(),
    );
    let mut options: Vec<(&str, Value)> = options
        .iter()
        .map(|(name, value)| (*name, Value::from(*value)))
        .collect();
    options.push(("--force", Value::Bool(true)));
    tester
        .execute(input(&options), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.alls().len());
    assert_eq!(expected_ids.len(), receiver.finds().len());
    assert_eq!(expected_ids.len(), receiver.acked());
    assert_eq!(expected_ids.len(), bus.dispatched.load(Ordering::SeqCst));
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
}

#[test]
fn testRetryMessagesFilteredByClass() {
    retry_filtered(
        vec![
            listed(std_class(), 10, None),
            listed(another_class(), 20, None),
            listed(std_class(), 30, None),
        ],
        &[10, 30],
        None,
        &[("--class-filter", "stdClass")],
    );
}

#[test]
fn testRetryMessagesFilteredByFailureTime() {
    retry_filtered(
        vec![
            create_failed_envelope(10, "2024-05-01 10:00:00"),
            create_failed_envelope(20, "2024-05-02 10:00:00"),
            create_failed_envelope(30, "2024-05-03 10:00:00"),
        ],
        &[20],
        None,
        &[
            ("--failed-after", "2024-05-02 00:00:00"),
            ("--failed-before", "2024-05-02 23:59:59"),
        ],
    );
}

#[test]
fn testRetryMessagesFilteredByRelativeFailureTime() {
    retry_filtered(
        vec![
            create_failed_envelope(10, "-1 year"),
            create_failed_envelope(20, "-1 minute"),
        ],
        &[20],
        None,
        &[("--failed-after", "-1 hour")],
    );
}

#[test]
fn testRetryMessagesFilteredByRelativeFailureTimeFollowsTheClock() {
    retry_filtered(
        vec![
            create_failed_envelope(10, "2024-05-02 10:00:00 UTC"),
            create_failed_envelope(20, "2024-05-02 11:30:00 UTC"),
        ],
        &[20],
        Some(Arc::new(
            MockClock::new("2024-05-02 12:00:00 UTC", None).unwrap(),
        )),
        &[("--failed-after", "-1 hour")],
    );
}

#[test]
fn testRetryMessagesFilteredByClassAndFailureTime() {
    retry_filtered(
        vec![
            create_failed_envelope(10, "2024-05-02 10:00:00"),
            listed(another_class(), 20, Some("2024-05-02 11:00:00")),
            create_failed_envelope(30, "2024-05-05 10:00:00"),
        ],
        &[10],
        None,
        &[
            ("--class-filter", "stdClass"),
            ("--failed-before", "2024-05-03 00:00:00"),
        ],
    );
}

#[test]
fn testRetryExcludesMessagesWithoutRedeliveryStampWhenFilteringByFailureTime() {
    retry_filtered(
        vec![
            listed(std_class(), 10, None),
            create_failed_envelope(20, "2024-05-02 10:00:00"),
        ],
        &[20],
        None,
        &[("--failed-after", "2024-05-01 00:00:00")],
    );
}

#[test]
fn testRetryIncludesMessagesWithoutRedeliveryStampWhenFilteringByClassOnly() {
    retry_filtered(
        vec![
            listed(std_class(), 10, None),
            create_failed_envelope(20, "2024-05-02 10:00:00"),
        ],
        &[10, 20],
        None,
        &[("--class-filter", "stdClass")],
    );
}

/// What the command throws with `$options`.
fn thrown_with(receiver: MockReceiver, options: &[(&str, Value)]) -> (String, String) {
    thrown_by(
        &mut CommandTester::new(command(
            "failure_receiver",
            locator(&[("failure_receiver", &Arc::new(receiver))]),
            message_bus(),
            &dispatcher(),
        )),
        options,
    )
}

#[test]
fn testRetryWithIdsAndFilterThrows() {
    assert_eq!(
        (RUNTIME_EXCEPTION.to_owned(), IDS_AND_FILTER.to_owned()),
        thrown_with(
            MockReceiver::stub(),
            &[
                ("id", ids(&[Value::Int(10)])),
                ("--class-filter", Value::from("stdClass")),
            ],
        )
    );
}

#[test]
fn testRetryWithFilterMatchingNothingThrows() {
    assert_eq!(
        (
            RUNTIME_EXCEPTION.to_owned(),
            "No failed messages were found with this filter.".to_owned()
        ),
        thrown_with(
            MockReceiver::listing(vec![create_failed_envelope(10, "2024-05-02 10:00:00")]),
            &[
                ("--failed-after", Value::from("2024-06-01 00:00:00")),
                ("--force", Value::Bool(true)),
            ],
        )
    );
}

#[test]
fn testRetryWithFilterOnNonListableReceiverThrows() {
    assert_eq!(
        (
            RUNTIME_EXCEPTION.to_owned(),
            "The \"failure_receiver\" receiver does not support filtering messages.".to_owned()
        ),
        thrown_with(
            MockReceiver {
                listable: false,
                ..MockReceiver::stub()
            },
            &[
                ("--class-filter", Value::from("stdClass")),
                ("--force", Value::Bool(true)),
            ],
        )
    );
}

#[test]
fn testRetryWithUnparsableFailureTimeThrows() {
    assert_eq!(
        (
            INVALID_ARGUMENT_EXCEPTION.to_owned(),
            "The value of the \"--failed-after\" option is not a valid date: \"not a date\"."
                .to_owned()
        ),
        thrown_with(
            MockReceiver::stub(),
            &[("--failed-after", Value::from("not a date"))],
        )
    );
}

#[test]
fn testHandleSignalWithoutRunningWorker() {
    let command = command(
        "failure_receiver",
        Arc::new(ServiceMap::default()),
        message_bus(),
        &dispatcher(),
    );

    assert_eq!(None, command.handle_signal(SIGTERM, Some(0)).unwrap());
}

type Signals = Arc<dyn SignalableCommandInterface>;

/// A bus whose `dispatch()` runs `$onMessage($command, $worker)`.
pub(crate) struct SignalingBus<F> {
    pub(crate) command: Mutex<Option<Signals>>,
    pub(crate) worker: Arc<Mutex<Option<Worker>>>,
    pub(crate) on_message: F,
}

impl<F: Fn(&dyn SignalableCommandInterface, &Worker) + Send + Sync> SignalingBus<F> {
    pub(crate) fn new(on_message: F) -> Arc<Self> {
        Arc::new(Self {
            command: Mutex::new(None),
            worker: Arc::default(),
            on_message,
        })
    }

    /// The dispatcher that tells the bus which worker started.
    pub(crate) fn dispatcher(&self) -> Arc<EventDispatcher> {
        let dispatcher = dispatcher();
        let worker = Arc::clone(&self.worker);
        dispatcher
            .add_listener(
                WorkerStartedEvent::CLASS,
                Listener::closure(move |event, _, _| {
                    if let Some(event) = event.downcast_ref::<WorkerStartedEvent>() {
                        *worker.lock().unwrap() = Some(event.get_worker().clone());
                    }
                    Ok(())
                }),
                0,
            )
            .unwrap();
        dispatcher
    }

    /// The command in an application, which signals reach.
    pub(crate) fn tester(&self, command: Command, name: &str) -> CommandTester {
        *self.command.lock().unwrap() = command.signalable();
        let mut application = Application::default();
        application.add_command(command).unwrap();
        CommandTester::new(application.get(name).unwrap())
    }
}

impl<F: Fn(&dyn SignalableCommandInterface, &Worker) + Send + Sync> MessageBusInterface
    for SignalingBus<F>
{
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let command = self.command.lock().unwrap().clone().unwrap();
        let worker = self.worker.lock().unwrap().clone().unwrap();
        (self.on_message)(&*command, &worker);
        Ok(Envelope::wrap(message, stamps))
    }
}

/// Runs the command on `$ids` with a bus that runs `$onMessage`: the
/// display.
fn run_signaled(
    id_list: &[&str],
    on_message: impl Fn(&dyn SignalableCommandInterface, &Worker) + Send + Sync + 'static,
) -> String {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        vec![
            Arc::new(SentToFailureTransportStamp::new("async")),
            failed_id(),
        ],
    ))));
    let bus = SignalingBus::new(on_message);
    let mut tester = bus.tester(
        command(
            "failure_receiver",
            locator(&[("failure_receiver", &receiver)]),
            Arc::clone(&bus) as _,
            &bus.dispatcher(),
        ),
        "messenger:failed:retry",
    );
    tester
        .execute(forced(id_list, false), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.finds().len());
    tester.get_display(false).unwrap()
}

/// `$exitCodes`, of `handleSignal()` with each signal and previous exit
/// code.
pub(crate) fn exit_codes(
    command: &dyn SignalableCommandInterface,
    signals: &[(i64, Option<i64>)],
) -> Vec<Option<i64>> {
    signals
        .iter()
        .map(|(signal, previous)| command.handle_signal(*signal, *previous).unwrap())
        .collect()
}

#[test]
fn testFirstSignalStopsRetryingTheRemainingMessages() {
    let display = run_signaled(&["failed-id", "other-id"], |command, _| {
        assert_eq!(vec![None], exit_codes(command, &[(SIGTERM, Some(0))]));
    });

    assert!(!display.contains("[OK] All done!"), "{display}");
}

#[test]
fn testSecondSignalForcesTheQuit() {
    run_signaled(&["failed-id"], |command, _| {
        assert_eq!(
            vec![None, Some(128 + SIGINT), Some(3), None],
            exit_codes(
                command,
                &[
                    (SIGTERM, Some(0)),
                    (SIGINT, Some(0)),
                    (SIGINT, Some(3)),
                    (SIGINT, None),
                ],
            )
        );
    });
}

#[test]
fn testOnlySigintReceivedWhileStoppingForcesTheQuit() {
    run_signaled(&["failed-id"], |command, _| {
        assert_eq!(
            vec![None, None, None, None, None, Some(128 + SIGINT)],
            exit_codes(
                command,
                &[SIGALRM, SIGINT, SIGTERM, SIGQUIT, SIGALRM, SIGINT]
                    .map(|signal| (signal, Some(0))),
            )
        );
    });
}

#[test]
fn testSignalStaysGracefulWhenTheWorkerWasStoppedWithoutASignal() {
    let display = run_signaled(&["failed-id"], |command, worker| {
        worker.stop();
        assert_eq!(vec![None], exit_codes(command, &[(SIGINT, Some(0))]));
    });

    assert!(!display.contains("[OK] All done!"), "{display}");
}

/// `skip($envelope)`: the envelope that the failure transport holds once
/// the given one, as received from it, is skipped.
fn skip(stamps: Vec<Stamp>) -> Envelope {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        stamps,
    ))));
    let failure_transport = Arc::new(InMemoryTransport::new(None, None));
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("failure_receiver", Arc::clone(&failure_transport) as _);
    let dispatcher = dispatcher();
    crate::harness::subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(Arc::new(senders), None, Vec::new()),
    );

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
    assert_eq!(0, tester.get_status_code().unwrap());

    let mut skipped = failure_transport.get(None).unwrap();
    assert_eq!(1, skipped.len());
    skipped.remove(0)
}

#[test]
fn testSkipDoesNotTrustAMessageThatWasNotVerified() {
    assert!(!TrustStamp::is_envelope_trusted(&skip(Vec::new())));
    assert!(!TrustStamp::is_envelope_trusted(&skip(vec![Arc::new(
        TrustStamp::untrusted()
    )])));
}

#[test]
fn testSkipKeepsAVerifiedMessageTrusted() {
    assert!(TrustStamp::is_envelope_trusted(&skip(vec![Arc::new(
        TrustStamp::trusted()
    )])));
}

/// A command that retries the messages of `receiver` with the listener that
/// sends a skipped message back.
fn skipping(
    receiver: Arc<dyn ReceiverInterface>,
    senders: ServiceMap<dyn SenderInterface>,
    failure_transports: &[(&str, &str)],
) -> CommandTester {
    let dispatcher = dispatcher();
    crate::harness::subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(
            Arc::new(senders),
            None,
            failure_transports
                .iter()
                .map(|(name, failed)| ((*name).to_owned(), (*failed).to_owned()))
                .collect(),
        ),
    );
    let mut receivers: ServiceMap<dyn ReceiverInterface> = ServiceMap::default();
    receivers.set("failed", receiver);
    CommandTester::new(command(
        "failed",
        Arc::new(receivers),
        message_bus(),
        &dispatcher,
    ))
}

fn failed_by(transport: &str) -> Stamp {
    Arc::new(SentToFailureTransportStamp::new(transport))
}

#[test]
fn testSkipKeepsTheOriginalWhenNoSenderCanRequeueIt() {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        vec![failed_by("removed")],
    ))));

    let mut tester = skipping(Arc::clone(&receiver) as _, ServiceMap::default(), &[]);
    tester.set_inputs(["skip"]);

    let (class, message) = thrown_by(&mut tester, &[("id", ids(&[Value::from("10")]))]);

    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\RuntimeException",
        class
    );
    assert!(message.contains(CANNOT_REQUEUE), "{message}");
    assert_eq!(0, receiver.acked());
    assert_eq!(0, receiver.rejected());
}

#[test]
fn testSkipRequeuesMessageWhoseOriginalTransportDoesNotExistAnymore() {
    let receiver = Arc::new(MockReceiver::finding(Some(Envelope::new(
        std_class(),
        vec![failed_by("old_name")],
    ))));

    let sender = Arc::new(MockSender::default());
    let other_sender = Arc::new(MockSender::default());
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("other", Arc::clone(&other_sender) as _);
    senders.set("new_name", Arc::clone(&sender) as _);

    let mut tester = skipping(
        Arc::clone(&receiver) as _,
        senders,
        &[("other", "other_failed"), ("new_name", "failed")],
    );
    tester.set_inputs(["skip"]);

    tester
        .execute(
            input(&[("id", ids(&[Value::from("10")]))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.finds().len());
    assert_eq!(1, receiver.rejected());
    assert_eq!(0, other_sender.sent().len());
    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(
        "old_name",
        sent[0]
            .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            .unwrap()
            .get_original_receiver_name()
    );
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("[OK]"), "{display}");
}

/// The failure transport of
/// `testInteractiveRunAsksOnlyOnceForSkippedMessages`: each message it
/// gets has a new id.
#[derive(Default)]
struct RequeuingTransport {
    envelopes: Mutex<Vec<(i64, Envelope)>>,
    last_id: AtomicI64,
}

impl RequeuingTransport {
    fn envelopes(&self) -> MutexGuard<'_, Vec<(i64, Envelope)>> {
        self.envelopes.lock().unwrap()
    }
}

impl SenderInterface for RequeuingTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let id = self.last_id.fetch_add(1, Ordering::SeqCst) + 1;
        let envelope = envelope.with_stamp(TransportMessageIdStamp::new(Value::Int(id)));
        self.envelopes().push((id, envelope.clone()));
        Ok(envelope)
    }

    fn class(&self) -> String {
        "SenderInterface@anonymous".to_owned()
    }
}

impl ReceiverInterface for RequeuingTransport {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.reject(envelope)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        let id = crate::harness::transport_id(envelope).unwrap();
        self.envelopes()
            .retain(|(other, _)| !id.identical(&Value::Int(*other)));
        Ok(())
    }

    fn as_listable_receiver(&self) -> Option<&dyn ListableReceiverInterface> {
        Some(self)
    }
}

impl ListableReceiverInterface for RequeuingTransport {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        let limit = limit.map_or(usize::MAX, |limit| usize::try_from(limit).unwrap());
        Ok(self
            .envelopes()
            .iter()
            .take(limit)
            .map(|(_, envelope)| envelope.clone())
            .collect())
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        Ok(self
            .envelopes()
            .iter()
            .find(|(other, _)| id.identical(&Value::Int(*other)))
            .map(|(_, envelope)| envelope.clone()))
    }
}

#[test]
fn testInteractiveRunAsksOnlyOnceForSkippedMessages() {
    let transport = Arc::new(RequeuingTransport::default());
    for message in ["first", "second", "third"] {
        transport
            .send(Envelope::new(
                dummy_message(message),
                vec![failed_by("async")],
            ))
            .unwrap();
    }

    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("async", Arc::clone(&transport) as _);
    let mut tester = skipping(Arc::clone(&transport) as _, senders, &[]);

    for questions in [3, 2] {
        tester.set_inputs(["skip", "delete", "skip", "delete"]);
        tester
            .execute(input(&[]), ExecuteOptions::default())
            .unwrap();

        let display = tester.get_display(false).unwrap();
        assert_eq!(
            questions,
            display.matches("Please select an action").count(),
            "{display}"
        );
    }

    let left: Vec<_> = transport
        .envelopes()
        .iter()
        .map(|(_, envelope)| message_text(envelope.get_message()))
        .collect();
    assert_eq!(vec!["first"], left);
}
