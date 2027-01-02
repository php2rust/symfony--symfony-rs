//! Upstream: symfony/messenger Tests/Command/ConsumeMessagesCommandTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::command::{
    ConsumeMessagesCommand, ConsumeOptions, SIGALRM, SIGINT, SIGQUIT, SIGTERM,
};
use php2rs_rustfony_messenger::container::{ContainerInterface, ServiceMap};
use php2rs_rustfony_messenger::cooldown::{CooldownStatus, CooldownStrategyInterface};
use php2rs_rustfony_messenger::event::WorkerRunningEvent;
use php2rs_rustfony_messenger::event_listener::ResetServicesListener;
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, thrown,
};
use php2rs_rustfony_messenger::stamp::{BusNameStamp, Stamp};
use php2rs_rustfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use php2rs_rustfony_messenger::{
    Envelope, MessageBus, MessageBusInterface, RoutableMessageBus, RoutableMessageBusInterface,
};
use psr_log::{LoggerInterface, context};
use rstest::rstest;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::signalable_command_interface::SignalableCommandInterface;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::ServicesResetter;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface, Listener, ListenerIntrospectionInterface,
};

use crate::dummy_receiver::DummyReceiver;
use crate::failed_messages_retry_command_test::{SignalingBus, exit_codes};
use crate::failed_messages_show_command_test::run_by_symfony_cli;
use crate::support::{RecordingBus, RecordingLogger, std_class};

/// `createMock(ReceiverInterface::class)` whose `get()` returns the same
/// envelopes each time and counts the calls.
struct StubReceiver {
    envelopes: Vec<Envelope>,
    gets: AtomicUsize,
}

impl StubReceiver {
    fn new(envelopes: Vec<Envelope>) -> Arc<Self> {
        Arc::new(Self {
            envelopes,
            gets: AtomicUsize::new(0),
        })
    }

    fn gets(&self) -> usize {
        self.gets.load(Ordering::SeqCst)
    }
}

impl ReceiverInterface for StubReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        Ok(self.envelopes.clone())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

/// `createMock(MessageBusInterface::class)` (or `RoutableMessageBus`):
/// counts the dispatches and returns the envelope.
#[derive(Default)]
struct MockBus {
    dispatched: AtomicUsize,
    /// `willReturnCallback(fn ($envelope) => $envelope)`; without it the
    /// PHPUnit double cannot make a return value of the final class
    /// `Envelope` and `dispatch()` throws.
    returns_envelope: bool,
}

impl MockBus {
    fn dispatched(&self) -> usize {
        self.dispatched.load(Ordering::SeqCst)
    }

    fn returning_envelope() -> Self {
        Self {
            returns_envelope: true,
            ..Self::default()
        }
    }
}

impl MessageBusInterface for MockBus {
    fn dispatch(&self, message: Object, _stamps: Vec<Stamp>) -> Result<Envelope> {
        self.dispatched.fetch_add(1, Ordering::SeqCst);
        if !self.returns_envelope {
            return Err(MessengerException::new(
                ExceptionClass::Runtime,
                "Return value of the test double cannot be generated: Envelope is final",
            )
            .into());
        }
        Ok(match message.downcast_ref::<Envelope>() {
            Some(envelope) => envelope.clone(),
            None => Envelope::new(message, Vec::new()),
        })
    }
}

impl RoutableMessageBusInterface for MockBus {
    fn get_message_bus(&self, _bus_name: &str) -> Result<Arc<dyn MessageBusInterface>> {
        Ok(Arc::new(Self::default()))
    }
}

/// `new Envelope(new \stdClass(), [new BusNameStamp('dummy-bus')])`.
fn dummy_bus_envelope() -> Envelope {
    Envelope::new(std_class(), vec![Arc::new(BusNameStamp::new("dummy-bus"))])
}

/// `new Container()` with receivers set.
fn receivers(receivers: &[(&str, Receiver)]) -> Arc<dyn ContainerInterface<dyn ReceiverInterface>> {
    let mut map: ServiceMap<dyn ReceiverInterface> = ServiceMap::default();
    for (name, receiver) in receivers {
        map.set(*name, Arc::clone(receiver));
    }
    Arc::new(map)
}

/// `new RoutableMessageBus($busLocator)` with buses set.
fn routable(
    buses: &[(&str, Arc<dyn MessageBusInterface>)],
) -> Arc<dyn RoutableMessageBusInterface> {
    let mut map: ServiceMap<dyn MessageBusInterface> = ServiceMap::default();
    for (name, bus) in buses {
        map.set(*name, Arc::clone(bus));
    }
    Arc::new(RoutableMessageBus::new(Arc::new(map), None))
}

fn dispatcher() -> Arc<dyn EventDispatcherInterface> {
    Arc::new(EventDispatcher::new())
}

/// `$application->addCommand($command); $application->get('messenger:consume')`.
fn in_application(
    bus: Arc<dyn RoutableMessageBusInterface>,
    receivers: Arc<dyn ContainerInterface<dyn ReceiverInterface>>,
    dispatcher: Arc<dyn EventDispatcherInterface>,
    options: ConsumeOptions,
) -> SharedCommand {
    let command = ConsumeMessagesCommand::command(bus, receivers, dispatcher, options).unwrap();
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application.add_command(command).unwrap();
    application.get("messenger:consume").unwrap()
}

fn input(entries: &[(&str, Value)]) -> PhpArray {
    let mut input = PhpArray::new();
    for (key, value) in entries {
        input.insert(*key, value.clone());
    }
    input
}

fn names(names: &[&str]) -> Value {
    Value::Array(PhpArray::list(names.iter().map(|name| Value::from(*name))))
}

fn receiver_names(names: &[&str]) -> ConsumeOptions {
    ConsumeOptions {
        receiver_names: names.iter().map(|name| (*name).to_owned()).collect(),
        ..ConsumeOptions::default()
    }
}

#[test]
fn testConfigurationWithDefaultReceiver() {
    let command = ConsumeMessagesCommand::command(
        routable(&[]),
        receivers(&[]),
        dispatcher(),
        receiver_names(&["amqp"]),
    )
    .unwrap();
    let input_argument = command.get_definition().get_argument("receivers").unwrap();
    assert!(!input_argument.is_required());
    assert!(names(&["amqp"]).identical(input_argument.get_default()));
    assert!(command.get_definition().has_option("concurrency"));
    assert!(!command.get_definition().has_option("parallel-limit"));
}

/// `testBasicRun` and `testRunWithBusOption`: one envelope, one
/// dispatch. The display.
fn basic_run(envelope: Envelope, bus_option: bool) -> String {
    let receiver = StubReceiver::new(vec![envelope]);
    let bus = Arc::new(MockBus::default());

    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        )]),
        receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command);
    let mut entries = vec![
        ("receivers", names(&["dummy-receiver"])),
        ("--limit", Value::Int(1)),
    ];
    if bus_option {
        entries.push(("--bus", Value::from("dummy-bus")));
    }
    tester
        .execute(input(&entries), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, receiver.gets());
    assert_eq!(1, bus.dispatched());
    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("[OK] Consuming messages from transport \"dummy-receiver\""),
        "{display}"
    );
    display
}

#[test]
fn testBasicRun() {
    run_by_symfony_cli();
    let display = basic_run(dummy_bus_envelope(), false);

    let words: Vec<&str> = display
        .lines()
        .map(|line| {
            let line = line.trim_start();
            line.strip_prefix("//").unwrap_or(line)
        })
        .flat_map(str::split_whitespace)
        .collect();
    assert!(
        words
            .join(" ")
            .contains("via the symfony console messenger:stop-workers"),
        "{display}"
    );
}

#[test]
fn testRunWithBusOption() {
    let _ = basic_run(Envelope::new(std_class(), Vec::new()), true);
}

#[test]
fn testRunWithResetServicesOption() {
    for should_reset in [true, false] {
        let envelope = Envelope::new(std_class(), Vec::new());

        let receiver = DummyReceiver::new(vec![
            Some(vec![envelope.clone()]),
            Some(Vec::new()),
            Some(vec![envelope.clone(), envelope]),
        ])
        .resettable()
        .shared();
        let msg_count = 3;

        let bus = Arc::new(MockBus::default());

        let services_resetter = Arc::new(ServicesResetter::new(
            RewindableGenerator::from_pairs(vec![(
                Value::Int(0),
                Value::Object(Arc::clone(&receiver) as Object),
            )]),
            vec![("0".to_owned(), vec!["reset".into()])],
            None,
        ));

        let command = in_application(
            Arc::clone(&bus) as Arc<dyn RoutableMessageBusInterface>,
            receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
            dispatcher(),
            ConsumeOptions {
                reset_services_listener: Some(Arc::new(ResetServicesListener::new(
                    services_resetter,
                ))),
                ..ConsumeOptions::default()
            },
        );
        let mut tester = CommandTester::new(command);
        let mut entries = vec![
            ("receivers", names(&["dummy-receiver"])),
            // do not sleep too long
            ("--sleep", Value::from("0.001")),
            ("--limit", Value::Int(msg_count)),
        ];
        if !should_reset {
            entries.push(("--no-reset", Value::Null));
        }
        tester
            .execute(input(&entries), ExecuteOptions::default())
            .unwrap();

        assert_eq!(3, bus.dispatched());
        assert_eq!(
            should_reset,
            receiver.has_been_reset(),
            "$receiver->reset() should have been called"
        );
        assert_eq!(0, tester.get_status_code().unwrap());
        let display = tester.get_display(false).unwrap();
        assert!(
            display.contains("[OK] Consuming messages from transport \"dummy-receiver\""),
            "{display}"
        );
    }
}

/// `createStub(ContainerInterface::class)` that has every receiver.
struct AnyReceiver(Receiver);

impl ContainerInterface<dyn ReceiverInterface> for AnyReceiver {
    fn has(&self, _id: &str) -> bool {
        true
    }

    fn get(&self, _id: &str) -> Option<Receiver> {
        Some(Arc::clone(&self.0))
    }
}

#[test]
fn testRunTwiceInTheSameProcess() {
    let receiver = StubReceiver::new(vec![Envelope::new(std_class(), Vec::new())]);

    let bus = Arc::new(MockBus::returning_envelope());

    let event_dispatcher = Arc::new(EventDispatcher::new());
    let reset_services_listener =
        Arc::new(ResetServicesListener::new(Arc::new(ServicesResetter::new(
            RewindableGenerator::from_pairs(Vec::new()),
            Vec::new(),
            None,
        ))));
    let command = in_application(
        Arc::clone(&bus) as Arc<dyn RoutableMessageBusInterface>,
        Arc::new(AnyReceiver(receiver)),
        Arc::clone(&event_dispatcher) as Arc<dyn EventDispatcherInterface>,
        ConsumeOptions {
            reset_services_listener: Some(reset_services_listener),
            ..ConsumeOptions::default()
        },
    );
    let mut tester = CommandTester::new(command);

    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--limit", Value::Int(1)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, bus.dispatched());
    assert!(
        event_dispatcher
            .get_all_listeners()
            .iter()
            .all(|(_, listeners)| listeners.is_empty())
    );

    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--limit", Value::Int(2)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(3, bus.dispatched());
}

#[test]
#[expect(clippy::too_many_lines, reason = "the cases of the provider")]
fn testRunWithInvalidOption() {
    let cases = [
        (
            "Zero message limit",
            "--limit",
            "0",
            "Option \"limit\" must be a positive integer, \"0\" passed.",
        ),
        (
            "Non-numeric message limit",
            "--limit",
            "whatever",
            "Option \"limit\" must be a positive integer, \"whatever\" passed.",
        ),
        (
            "Zero second time limit",
            "--time-limit",
            "0",
            "Option \"time-limit\" must be a positive integer, \"0\" passed.",
        ),
        (
            "Non-numeric time limit",
            "--time-limit",
            "whatever",
            "Option \"time-limit\" must be a positive integer, \"whatever\" passed.",
        ),
        (
            "Negative reset interval",
            "--no-reset",
            "-1",
            "Option \"no-reset\" must be a positive integer, \"-1\" passed.",
        ),
        (
            "Zero concurrency",
            "--concurrency",
            "0",
            "Option \"concurrency\" must be a positive integer, \"0\" passed.",
        ),
        (
            "Negative concurrency",
            "--concurrency",
            "-1",
            "Option \"concurrency\" must be a positive integer, \"-1\" passed.",
        ),
        (
            "Non-numeric concurrency",
            "--concurrency",
            "abc",
            "Option \"concurrency\" must be a positive integer, \"abc\" passed.",
        ),
        (
            "Zero fetch size",
            "--fetch-size",
            "0",
            "Option \"fetch-size\" must be a positive integer, \"0\" passed.",
        ),
        (
            "Negative fetch size",
            "--fetch-size",
            "-1",
            "Option \"fetch-size\" must be a positive integer, \"-1\" passed.",
        ),
        (
            "Non-numeric fetch size",
            "--fetch-size",
            "abc",
            "Option \"fetch-size\" must be a positive integer, \"abc\" passed.",
        ),
        (
            "Fractional fetch size",
            "--fetch-size",
            "1.5",
            "Option \"fetch-size\" must be a positive integer, \"1.5\" passed.",
        ),
        (
            "Fetch size in scientific notation",
            "--fetch-size",
            "1e2",
            "Option \"fetch-size\" must be a positive integer, \"1e2\" passed.",
        ),
    ];
    for (name, option, value, expected_message) in cases {
        let command = in_application(
            routable(&[]),
            receivers(&[("dummy-receiver", StubReceiver::new(Vec::new()) as Receiver)]),
            dispatcher(),
            ConsumeOptions::default(),
        );
        let mut tester = CommandTester::new(command);

        let e = tester
            .execute(
                input(&[
                    ("receivers", names(&["dummy-receiver"])),
                    (option, Value::from(value)),
                ]),
                ExecuteOptions::default(),
            )
            .unwrap_err();
        assert_eq!(
            "Symfony\\Component\\Console\\Exception\\InvalidOptionException",
            e.class(),
            "{name}"
        );
        assert_eq!(expected_message, e.message(), "{name}");
    }
}

#[test]
fn testRunWithFetchSizeOption() {
    let receiver = DummyReceiver::of(vec![vec![dummy_bus_envelope()]]).shared();

    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::new(MessageBus::new(Vec::new())) as Arc<dyn MessageBusInterface>,
        )]),
        receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--fetch-size", Value::from("8")),
                ("--limit", Value::Int(1)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(vec![8], receiver.get_fetch_sizes());
}

/// A dispatcher whose listener stops the running worker.
fn stopping_dispatcher() -> Arc<EventDispatcher> {
    let event_dispatcher = Arc::new(EventDispatcher::new());
    event_dispatcher
        .add_listener(
            WorkerRunningEvent::CLASS,
            Listener::closure(|event, _, _| {
                if let Some(event) = event.downcast_mut::<WorkerRunningEvent>() {
                    event.get_worker().stop();
                }
                Ok(())
            }),
            0,
        )
        .unwrap();
    event_dispatcher
}

#[test]
fn testRunWithoutReceiverInNonInteractiveMode() {
    let event_dispatcher = stopping_dispatcher();

    let command = in_application(
        routable(&[]),
        receivers(&[]),
        event_dispatcher,
        receiver_names(&["dummy-receiver", "another-receiver"]),
    );
    let mut tester = CommandTester::new(command);

    let e = tester
        .execute(
            PhpArray::new(),
            ExecuteOptions {
                interactive: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!("Please pass at least one receiver.", e.message());
}

#[test]
fn testRunWithTimeLimit() {
    let receiver = StubReceiver::new(vec![dummy_bus_envelope()]);

    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::new(MessageBus::new(Vec::new())) as Arc<dyn MessageBusInterface>,
        )]),
        receivers(&[("dummy-receiver", receiver as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--time-limit", Value::Int(1)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("[OK] Consuming messages from transport \"dummy-receiver\""),
        "{display}"
    );
}

#[test]
fn testRunStopsWhenSignalWasReceivedBeforeTheWorkerWasCreated() {
    let receiver = StubReceiver::new(vec![dummy_bus_envelope()]);

    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::new(MessageBus::new(Vec::new())) as Arc<dyn MessageBusInterface>,
        )]),
        receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command.clone());

    let handle_signal = |signal| {
        command
            .lock()
            .handler::<ConsumeMessagesCommand>()
            .unwrap()
            .handle_signal(signal, Some(0))
            .unwrap()
    };
    assert_eq!(None, handle_signal(SIGTERM));

    let run = input(&[
        ("receivers", names(&["dummy-receiver"])),
        ("--limit", Value::Int(1)),
    ]);
    tester
        .execute(run.clone(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(0, receiver.gets());

    assert_eq!(None, handle_signal(SIGALRM));

    tester.execute(run, ExecuteOptions::default()).unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(1, receiver.gets());
}

/// `provideMemoryLimits()`.
#[rstest]
#[case::decimal_below_one_megabyte("0.5M", 524_288)]
#[case::decimal_with_a_lowercase_unit("0.75m", 786_432)]
#[case::decimal_above_one_megabyte("1.5M", 1_572_864)]
#[case::octal("010K", 8_192)]
#[case::hexadecimal("0x10K", 16_384)]
fn testRunWithMemoryLimit(#[case] memory_limit: &str, #[case] expected_bytes: i64) {
    let receiver = StubReceiver::new(vec![dummy_bus_envelope()]);

    let bus = Arc::new(MockBus::default());

    let logger = Arc::new(RecordingLogger::default());
    let command = in_application(
        routable(&[("dummy-bus", bus as Arc<dyn MessageBusInterface>)]),
        receivers(&[("dummy-receiver", receiver as Receiver)]),
        dispatcher(),
        ConsumeOptions {
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            ..ConsumeOptions::default()
        },
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--memory-limit", Value::from(memory_limit)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("[OK] Consuming messages from transport \"dummy-receiver\""),
        "{display}"
    );
    assert!(
        display.contains(&format!(
            "The worker will automatically exit once it has exceeded {memory_limit} of memory"
        )),
        "{display}"
    );

    let records = logger.records();
    let expected = context([("limit", Value::Int(expected_bytes))]);
    assert!(records[2].2.contains(&expected[0]), "{records:?}");
}

/// Receivers that each give one envelope for the bus `dummy-bus`.
fn dummy_receivers(names: &[&str]) -> Arc<dyn ContainerInterface<dyn ReceiverInterface>> {
    let receivers: Vec<(&str, Receiver)> = names
        .iter()
        .map(|name| {
            (
                *name,
                StubReceiver::new(vec![dummy_bus_envelope()]) as Receiver,
            )
        })
        .collect();
    self::receivers(&receivers)
}

/// `--all`, maybe with `--exclude-receivers`, and `--limit 2`: two
/// dispatches.
fn run_all(receiver_names: &[&str], excluded: Option<&[&str]>, expected: &str) {
    let bus = Arc::new(MockBus::default());

    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        )]),
        dummy_receivers(receiver_names),
        dispatcher(),
        self::receiver_names(receiver_names),
    );
    let mut tester = CommandTester::new(command);
    let mut entries = vec![("--all", Value::Bool(true))];
    if let Some(excluded) = excluded {
        entries.push(("--exclude-receivers", names(excluded)));
    }
    entries.push(("--limit", Value::Int(2)));
    tester
        .execute(input(&entries), ExecuteOptions::default())
        .unwrap();

    assert_eq!(2, bus.dispatched());
    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(display.contains(expected), "{display}");
}

#[test]
fn testRunWithAllOption() {
    run_all(
        &["dummy-receiver1", "dummy-receiver2"],
        None,
        "[OK] Consuming messages from transports \"dummy-receiver1, dummy-receiver2\"",
    );
}

#[test]
fn testComplete() {
    let cases: [(&str, &[&str], &[&str]); 4] = [
        ("receiver", &[""], &["async", "async_high", "failed"]),
        (
            "receiver (value)",
            &["async"],
            &["async", "async_high", "failed"],
        ),
        (
            "receiver (no repeat)",
            &["async", ""],
            &["async_high", "failed"],
        ),
        ("option --bus", &["--bus", ""], &["messenger.bus.default"]),
    ];
    for (name, input, expected_suggestions) in cases {
        let command = ConsumeMessagesCommand::command(
            routable(&[]),
            receivers(&[]),
            dispatcher(),
            ConsumeOptions {
                receiver_names: vec![
                    "async".to_owned(),
                    "async_high".to_owned(),
                    "failed".to_owned(),
                ],
                bus_ids: vec!["messenger.bus.default".to_owned()],
                ..ConsumeOptions::default()
            },
        )
        .unwrap();
        let tester = CommandCompletionTester::new(command);
        let suggestions = tester.complete(input).unwrap();
        assert_eq!(expected_suggestions, suggestions.as_slice(), "{name}");
    }
}

/// One run with `capture_stderr_separately`: the standard and the error
/// output.
fn run_capturing() -> (String, String) {
    let receiver = StubReceiver::new(vec![dummy_bus_envelope()]);
    let bus = Arc::new(MockBus::default());

    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        )]),
        receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command);
    tester.set_capture_stderr_separately(true);
    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--limit", Value::Int(1)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(1, receiver.gets());
    assert_eq!(1, bus.dispatched());
    (
        tester.get_display(false).unwrap(),
        tester.get_error_output(false).unwrap(),
    )
}

#[test]
fn testSuccessMessageGoesToStdout() {
    let (stdout, stderr) = run_capturing();

    assert!(
        stdout.contains("Consuming messages from transport"),
        "{stdout}"
    );
    assert!(
        !stderr.contains("Consuming messages from transport"),
        "{stderr}"
    );
}

#[test]
fn testCommentsGoToStderr() {
    let (stdout, stderr) = run_capturing();

    assert!(
        !stdout.contains("Quit the worker with CONTROL-C"),
        "{stdout}"
    );
    assert!(
        stderr.contains("Quit the worker with CONTROL-C"),
        "{stderr}"
    );
}

#[test]
fn testRunWithExcludeReceiversOption() {
    // Only 2 messages should be dispatched (receiver1 and receiver3, receiver2 is excluded)
    run_all(
        &["dummy-receiver1", "dummy-receiver2", "dummy-receiver3"],
        Some(&["dummy-receiver2"]),
        "[OK] Consuming messages from transports \"dummy-receiver1, dummy-receiver3\"",
    );
}

#[test]
fn testRunWithExcludeReceiversMultipleQueues() {
    // Only 2 messages should be dispatched (receiver1 and receiver4, receiver2 and receiver3 are excluded)
    run_all(
        &[
            "dummy-receiver1",
            "dummy-receiver2",
            "dummy-receiver3",
            "dummy-receiver4",
        ],
        Some(&["dummy-receiver2", "dummy-receiver3"]),
        "[OK] Consuming messages from transports \"dummy-receiver1, dummy-receiver4\"",
    );
}

#[test]
fn testExcludeReceiverssWithoutAllOptionThrowsException() {
    let command = in_application(
        routable(&[]),
        receivers(&[("dummy-receiver", StubReceiver::new(Vec::new()) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command);

    let e = tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--exclude-receivers", names(&["dummy-receiver"])),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\InvalidOptionException",
        e.class()
    );
    assert_eq!(
        "The \"--exclude-receivers\" option can only be used with the \"--all\" option.",
        e.message()
    );
}

#[test]
fn testExcludeReceiversWithAllQueuesExcludedThrowsException() {
    let command = in_application(
        routable(&[]),
        receivers(&[
            ("dummy-receiver1", StubReceiver::new(Vec::new()) as Receiver),
            ("dummy-receiver2", StubReceiver::new(Vec::new()) as Receiver),
        ]),
        dispatcher(),
        receiver_names(&["dummy-receiver1", "dummy-receiver2"]),
    );
    let mut tester = CommandTester::new(command);

    let e = tester
        .execute(
            input(&[
                ("--all", Value::Bool(true)),
                (
                    "--exclude-receivers",
                    names(&["dummy-receiver1", "dummy-receiver2"]),
                ),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!(
        "All transports/receivers have been excluded, please specify at least one to consume from.",
        e.message()
    );
}

#[test]
fn testCaseInsensitiveReceiverMatching() {
    let cases: [(&[&str], &[&str], &[&str]); 5] = [
        (
            &["one", "one_second", "second", "pone"],
            &["one.*"],
            &["one", "one_second"],
        ),
        (&["one", "one_second", "second"], &["one"], &["one"]),
        (
            &["one", "one_second", "second", "SECOND"],
            &["(?i)second"],
            &["second", "SECOND"],
        ),
        (
            &["one", "one_second", "second", "SECOND", "ssecond"],
            &["one", "one.*", "second.*"],
            &["one", "one_second", "second"],
        ),
        (&["pone"], &[".*one"], &["pone"]),
    ];
    for (receiver_names, receivers, expected_receivers) in cases {
        let receiver = StubReceiver::new(vec![dummy_bus_envelope()]) as Receiver;
        let locator: Vec<(&str, Receiver)> = receiver_names
            .iter()
            .map(|name| (*name, Arc::clone(&receiver)))
            .collect();

        let command = in_application(
            routable(&[(
                "dummy-bus",
                Arc::new(MockBus::default()) as Arc<dyn MessageBusInterface>,
            )]),
            self::receivers(&locator),
            dispatcher(),
            self::receiver_names(receiver_names),
        );
        let mut tester = CommandTester::new(command);
        tester
            .execute(
                input(&[("receivers", names(receivers)), ("--limit", Value::Int(1))]),
                ExecuteOptions::default(),
            )
            .unwrap();

        assert_eq!(0, tester.get_status_code().unwrap());
        let expected = format!(
            "[OK] Consuming messages from {} \"{}\"",
            if expected_receivers.len() == 1 {
                "transport"
            } else {
                "transports"
            },
            expected_receivers.join(", ")
        );
        let display = tester.get_display(false).unwrap();
        assert!(display.contains(&expected), "{display}");
    }
}

#[rstest]
#[case(&["typo"], "typo")]
#[case(&["one", "typo"], "typo")]
#[case(&["typo", "one"], "typo")]
#[case(&["o.*", "typo"], "typo")]
#[case(&["one", "three.*"], "three.*")]
fn testRunWithReceiversThatDoNotExist(
    #[case] receiver_arguments: &[&str],
    #[case] unknown_receiver: &str,
) {
    let receiver = StubReceiver::new(vec![]) as Receiver;
    let command = in_application(
        routable(&[]),
        receivers(&[("one", Arc::clone(&receiver)), ("two", receiver)]),
        stopping_dispatcher(),
        receiver_names(&["one", "two"]),
    );

    let e = CommandTester::new(command)
        .execute(
            input(&[("receivers", names(receiver_arguments))]),
            ExecuteOptions::default(),
        )
        .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert!(
        e.message().contains(&format!(
            "The receiver \"{unknown_receiver}\" does not exist. Valid receivers are: one, two."
        )),
        "{}",
        e.message()
    );
}

#[test]
fn testRunWithReceiversThatAreNotInTheReceiverNames() {
    let receiver = StubReceiver::new(vec![dummy_bus_envelope()]) as Receiver;
    let command = in_application(
        routable(&[(
            "dummy-bus",
            Arc::new(MockBus::default()) as Arc<dyn MessageBusInterface>,
        )]),
        receivers(&[
            ("one", Arc::clone(&receiver)),
            ("two", Arc::clone(&receiver)),
            ("other", receiver),
        ]),
        dispatcher(),
        receiver_names(&["one", "two"]),
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("receivers", names(&["other", "t.*", "one"])),
                ("--limit", Value::Int(1)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("[OK] Consuming messages from transports \"other, two, one\""),
        "{display}"
    );
}

/// `createMock(CooldownStrategyInterface::class)`: records its calls.
#[derive(Default)]
struct RecordingCooldownStrategy {
    checks: Mutex<Vec<String>>,
    failures: Mutex<Vec<(String, bool, Throwable)>>,
}

impl CooldownStrategyInterface for RecordingCooldownStrategy {
    fn check_status(&self, transport_name: &str) -> Result<CooldownStatus> {
        self.checks.lock().unwrap().push(transport_name.to_owned());
        Ok(CooldownStatus::inactive())
    }

    fn record_success(&self, _transport_name: &str, _envelope: &Envelope) -> Result<()> {
        panic!("recordSuccess() was not expected to be called")
    }

    fn record_failure(
        &self,
        transport_name: &str,
        envelope: Option<&Envelope>,
        throwable: &Throwable,
    ) -> Result<()> {
        self.failures.lock().unwrap().push((
            transport_name.to_owned(),
            envelope.is_some(),
            Arc::clone(throwable),
        ));
        Ok(())
    }
}

#[test]
fn testRunUsesTheCooldownStrategyOfTheReceiver() {
    let receiver = DummyReceiver::of(vec![vec![dummy_bus_envelope()]]).shared();
    let exception = thrown("RuntimeException", "Failure.");
    let bus = Arc::new(RecordingBus {
        throws: Some(Arc::clone(&exception)),
        ..RecordingBus::default()
    });
    let cooldown_strategy = Arc::new(RecordingCooldownStrategy::default());
    let mut cooldown_strategies: ServiceMap<dyn CooldownStrategyInterface> = ServiceMap::default();
    cooldown_strategies.set("dummy-receiver", Arc::clone(&cooldown_strategy) as _);

    let command = in_application(
        routable(&[("dummy-bus", bus as _)]),
        receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
        dispatcher(),
        ConsumeOptions {
            cooldown_strategy_locator: Some(Arc::new(cooldown_strategies)),
            ..ConsumeOptions::default()
        },
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--limit", Value::Int(1)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(1, receiver.get_reject_count());
    assert_eq!(
        vec!["dummy-receiver".to_owned()],
        *cooldown_strategy.checks.lock().unwrap()
    );
    let failures = cooldown_strategy.failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!("dummy-receiver", failures[0].0);
    assert!(failures[0].1);
    assert!(Arc::ptr_eq(&exception, &failures[0].2));
}

#[test]
fn testParallelExecutionRequiresConfiguredConsoleEntryPoint() {
    let command = in_application(
        routable(&[]),
        receivers(&[("dummy-receiver", StubReceiver::new(Vec::new()) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );

    let e = CommandTester::new(command)
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--concurrency", Value::Int(2)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Console\\Exception\\RuntimeException",
        e.class()
    );
    assert_eq!(
        "Parallel message execution requires the console entry point to be configured.",
        e.message()
    );
}

#[test]
fn testRunWithStopWhenEmptyOption() {
    let receiver = DummyReceiver::of(vec![
        vec![dummy_bus_envelope()],
        vec![dummy_bus_envelope()],
        Vec::new(),
    ])
    .shared();

    let command = in_application(
        routable(&[("dummy-bus", Arc::new(MessageBus::new(Vec::new())) as _)]),
        receivers(&[("dummy-receiver", Arc::clone(&receiver) as Receiver)]),
        dispatcher(),
        ConsumeOptions::default(),
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input(&[
                ("receivers", names(&["dummy-receiver"])),
                ("--stop-when-empty", Value::Bool(true)),
            ]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(2, receiver.get_acknowledge_count());
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("exit once it has found no message left in the"),
        "{display}"
    );
}

#[test]
fn testHandleSignalWithoutRunningWorker() {
    let command = ConsumeMessagesCommand::command(
        routable(&[]),
        receivers(&[]),
        dispatcher(),
        ConsumeOptions::default(),
    )
    .unwrap();

    assert_eq!(None, command.handle_signal(SIGTERM, Some(0)).unwrap());
}

/// Consumes one message with a bus that runs `$onMessage`: the exit code
/// of the command.
fn run_signaled(
    on_message: impl Fn(&dyn SignalableCommandInterface, &php2rs_rustfony_messenger::Worker)
    + Send
    + Sync
    + 'static,
) -> i64 {
    let receiver = DummyReceiver::of(vec![vec![dummy_bus_envelope()]]).shared();
    let bus = SignalingBus::new(on_message);
    let mut tester = bus.tester(
        ConsumeMessagesCommand::command(
            routable(&[("dummy-bus", Arc::clone(&bus) as _)]),
            receivers(&[("dummy-receiver", receiver as Receiver)]),
            bus.dispatcher(),
            ConsumeOptions::default(),
        )
        .unwrap(),
        "messenger:consume",
    );
    tester
        .execute(
            input(&[("receivers", names(&["dummy-receiver"]))]),
            ExecuteOptions::default(),
        )
        .unwrap()
}

#[test]
fn testFirstSignalStopsTheWorkerGracefully() {
    let status = run_signaled(|command, _| {
        assert_eq!(vec![None], exit_codes(command, &[(SIGTERM, Some(0))]));
    });

    assert_eq!(0, status);
}

#[test]
fn testSecondSignalForcesTheWorkerToQuit() {
    run_signaled(|command, _| {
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
fn testOnlySigintReceivedWhileStoppingForcesTheWorkerToQuit() {
    run_signaled(|command, _| {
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
    let status = run_signaled(|command, worker| {
        worker.stop();
        assert_eq!(vec![None], exit_codes(command, &[(SIGINT, Some(0))]));
    });

    assert_eq!(0, status);
}
