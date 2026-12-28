//! The worker with cooldown strategies.
//!
//! Upstream: symfony/messenger Tests/WorkerTest.php

use php2rs_rustfony_messenger::cooldown::{
    CooldownStatus, CooldownStrategyInterface, MultiplierCooldownStrategy,
};
use php2rs_rustfony_messenger::event::WorkerTransportCoolingDownEvent;
use php2rs_rustfony_messenger::stamp::SentForRetryStamp;
use symfony_clock::SharedClock;

use super::*;

const START: &str = "2026-10-14 10:00:00+00:00";

fn at(time: &str) -> String {
    format!("2026-10-14 {time}.000000+00:00")
}

/// `new MultiplierCooldownStrategy($threshold, $delay, 2, 60000, 0, null, $clock)`.
fn multiplier(
    threshold: i64,
    delay: i64,
    clock: &Arc<MockClock>,
) -> Arc<dyn CooldownStrategyInterface> {
    Arc::new(
        MultiplierCooldownStrategy::new(threshold, delay, 2.0, 60000, 0.0)
            .unwrap()
            .with_clock(Arc::clone(clock) as SharedClock),
    )
}

/// `$cooldownEvents`: the transports and the ends of their cooldowns.
type CooldownEvents = Arc<Mutex<Vec<(String, Option<String>)>>>;

fn cooldown_events(dispatcher: &EventDispatcher) -> CooldownEvents {
    let events = CooldownEvents::default();
    let seen = Arc::clone(&events);
    listen(
        dispatcher,
        WorkerTransportCoolingDownEvent::CLASS,
        move |event: &mut WorkerTransportCoolingDownEvent| {
            seen.lock().unwrap().push((
                event.get_transport_name().to_owned(),
                event
                    .get_status()
                    .get_end()
                    .map(|end| end.format("Y-m-d H:i:s.uP")),
            ));
        },
    );
    events
}

fn assert_events(expected: &[(&str, &str)], events: &CooldownEvents) {
    let expected: Vec<_> = expected
        .iter()
        .map(|(name, end)| ((*name).to_owned(), Some(at(end))))
        .collect();
    assert_eq!(expected, *events.lock().unwrap());
}

/// The bus that fails for the message "fails".
fn failing_bus(exception: Throwable) -> Arc<dyn MessageBusInterface> {
    bus(move |envelope| {
        if "fails" == text_of(envelope.get_message()) {
            return Err(Arc::clone(&exception));
        }
        Ok(envelope)
    })
}

fn failure() -> Throwable {
    thrown("RuntimeException", "Failure.")
}

fn refused() -> Throwable {
    MessengerException::new(ExceptionClass::Transport, "Connection refused.").into()
}

struct Setup<'a> {
    receivers: &'a [(&'a str, &'a Arc<DummyReceiver>)],
    bus: Arc<dyn MessageBusInterface>,
    dispatcher: Option<&'a Arc<EventDispatcher>>,
    logger: Option<&'a Arc<RecordingLogger>>,
    clock: &'a Arc<MockClock>,
    cooldown: (&'a str, Arc<dyn CooldownStrategyInterface>),
}

fn worker(setup: Setup<'_>) -> Worker {
    Worker::new(
        named(setup.receivers),
        setup.bus,
        WorkerOptions {
            event_dispatcher: setup.dispatcher.and_then(as_dispatcher),
            logger: setup
                .logger
                .map(|logger| Arc::clone(logger) as Arc<dyn LoggerInterface>),
            clock: as_clock(setup.clock),
            cooldown_strategies: vec![(setup.cooldown.0.to_owned(), setup.cooldown.1)],
            ..WorkerOptions::default()
        },
    )
}

#[test]
fn testWorkerKeepsConsumingOtherTransportsWhileOneCoolsDown() {
    let failing = DummyReceiver::of(vec![
        vec![envelope("fails")],
        vec![envelope("fails")],
        vec![envelope("succeeds")],
    ])
    .shared();
    let other =
        DummyReceiver::of(vec![vec![envelope("other 1")], vec![envelope("other 2")]]).shared();
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(5));
    let events = cooldown_events(&dispatcher);
    let clock = clock_at(START);

    worker(Setup {
        receivers: &[("failing", &failing), ("other", &other)],
        bus: failing_bus(failure()),
        dispatcher: Some(&dispatcher),
        logger: None,
        clock: &clock,
        cooldown: ("failing", multiplier(1, 10000, &clock)),
    })
    .run(&options(|o| o.sleep = 20_000_000))
    .unwrap();

    // the failing transport is fetched again as soon as each cooldown ends, not after the 20s of the sleep option,
    // and the second cooldown lasts twice as long as the first
    assert_eq!(at("10:00:30"), now_text(&clock));
    assert_eq!(3, failing.get_fetch_sizes().len());
    assert_eq!(2, failing.get_reject_count());
    assert_eq!(1, failing.get_acknowledge_count());
    assert_eq!(2, other.get_acknowledge_count());
    assert_events(&[("failing", "10:00:10"), ("failing", "10:00:30")], &events);
}

#[derive(Debug, PartialEq)]
enum Call {
    CheckStatus(String),
    RecordSuccess(String, String),
    /// The transport, the message, `SentForRetryStamp::$isSent` and whether
    /// it is the exception of the bus.
    RecordFailure(String, String, Option<bool>, bool),
}

/// The strategy of `testWorkerReportsOutcomesToTheCooldownStrategy`.
struct RecordingStrategy {
    exception: Throwable,
    calls: Mutex<Vec<Call>>,
}

impl CooldownStrategyInterface for RecordingStrategy {
    fn check_status(&self, transport_name: &str) -> Result<CooldownStatus> {
        self.calls
            .lock()
            .unwrap()
            .push(Call::CheckStatus(transport_name.to_owned()));
        Ok(CooldownStatus::inactive())
    }

    fn record_success(&self, transport_name: &str, envelope: &Envelope) -> Result<()> {
        self.calls.lock().unwrap().push(Call::RecordSuccess(
            transport_name.to_owned(),
            text_of(envelope.get_message()),
        ));
        Ok(())
    }

    fn record_failure(
        &self,
        transport_name: &str,
        envelope: Option<&Envelope>,
        throwable: &Throwable,
    ) -> Result<()> {
        let envelope = envelope.unwrap();
        self.calls.lock().unwrap().push(Call::RecordFailure(
            transport_name.to_owned(),
            text_of(envelope.get_message()),
            envelope
                .last_of::<SentForRetryStamp>(SentForRetryStamp::CLASS)
                .map(|stamp| *stamp.is_sent()),
            Arc::ptr_eq(&self.exception, throwable),
        ));
        Ok(())
    }
}

#[test]
fn testWorkerReportsOutcomesToTheCooldownStrategy() {
    let receiver =
        DummyReceiver::of(vec![vec![envelope("fails")], vec![envelope("succeeds")]]).shared();
    let exception = failure();
    let strategy = Arc::new(RecordingStrategy {
        exception: Arc::clone(&exception),
        calls: Mutex::default(),
    });
    let dispatcher = dispatcher();
    listen(
        &dispatcher,
        WorkerMessageFailedEvent::CLASS,
        |event: &mut WorkerMessageFailedEvent| {
            event.add_stamps(vec![Arc::new(SentForRetryStamp::new(true)) as Stamp]);
        },
    );
    subscribe(&dispatcher, message_limit(2));

    worker(Setup {
        receivers: &[("transport", &receiver)],
        bus: failing_bus(exception),
        dispatcher: Some(&dispatcher),
        logger: None,
        clock: &mock_clock(),
        cooldown: (
            "transport",
            Arc::clone(&strategy) as Arc<dyn CooldownStrategyInterface>,
        ),
    })
    .run(&RunOptions::default())
    .unwrap();

    // the failure is recorded after the listeners of the failed event, so the strategy sees the retry stamps
    let transport = || "transport".to_owned();
    assert_eq!(
        vec![
            Call::CheckStatus(transport()),
            Call::RecordFailure(transport(), "fails".to_owned(), Some(true), true),
            Call::CheckStatus(transport()),
            Call::RecordSuccess(transport(), "succeeds".to_owned()),
        ],
        *strategy.calls.lock().unwrap()
    );
}

/// Cooling down, without a known end, for the first three checks.
#[derive(Default)]
struct IndefiniteStrategy(AtomicUsize);

impl CooldownStrategyInterface for IndefiniteStrategy {
    fn check_status(&self, _: &str) -> Result<CooldownStatus> {
        Ok(if 3 > self.0.fetch_add(1, Ordering::SeqCst) {
            CooldownStatus::indefinite()
        } else {
            CooldownStatus::inactive()
        })
    }

    fn record_success(&self, _: &str, _: &Envelope) -> Result<()> {
        Ok(())
    }

    fn record_failure(&self, _: &str, _: Option<&Envelope>, _: &Throwable) -> Result<()> {
        Ok(())
    }
}

#[test]
fn testWorkerSleepsAsUsualDuringACooldownWithoutAKnownEnd() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hello")]]).shared();
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let clock = clock_at(START);

    worker(Setup {
        receivers: &[("transport", &receiver)],
        bus: message_bus(),
        dispatcher: Some(&dispatcher),
        logger: None,
        clock: &clock,
        cooldown: ("transport", Arc::new(IndefiniteStrategy::default())),
    })
    .run(&options(|o| o.sleep = 1_000_000))
    .unwrap();

    // one regular idle sleep for each of the three checks that found the transport cooling down
    assert_eq!(at("10:00:03"), now_text(&clock));
    assert_eq!(1, receiver.get_acknowledge_count());
}

#[test]
fn testWorkerStoppingWhenEmptyTreatsATransportCoolingDownAsEmpty() {
    let receiver = DummyReceiver::of(vec![
        vec![envelope("fails")],
        vec![envelope("waits for the next run")],
    ])
    .shared();
    let logger = Arc::new(RecordingLogger::default());
    let clock = clock_at(START);

    worker(Setup {
        receivers: &[("transport", &receiver)],
        bus: bus(|_| Err(failure())),
        dispatcher: None,
        logger: Some(&logger),
        clock: &clock,
        cooldown: ("transport", multiplier(1, 10000, &clock)),
    })
    .run(&options(|o| o.stop_when_empty = true))
    .unwrap();

    assert_eq!(at("10:00:00"), now_text(&clock));
    assert_eq!(1, receiver.get_fetch_sizes().len());
    assert_logs(
        &logger,
        &[
            (
                "Starting worker.",
                context([(
                    "transport_names",
                    Value::Array(PhpArray::list(strings(&["transport"]))),
                )]),
            ),
            (
                "Worker stopped because no message was available outside of the transports that are cooling down: {transports}",
                context([("transports", "transport")]),
            ),
        ],
    );
}

#[test]
fn testWorkerSkipsATransportWhileFetchingFromItFails() {
    let receiver = DummyReceiver::failing(vec![
        Err(refused()),
        Err(refused()),
        Err(refused()),
        Ok(vec![envelope("Hello")]),
    ])
    .shared();
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let events = cooldown_events(&dispatcher);
    let logger = Arc::new(RecordingLogger::default());
    let clock = clock_at(START);

    worker(Setup {
        receivers: &[("transport", &receiver)],
        bus: message_bus(),
        dispatcher: Some(&dispatcher),
        logger: Some(&logger),
        clock: &clock,
        cooldown: ("transport", multiplier(2, 10000, &clock)),
    })
    .run(&options(|o| o.sleep = 1_000_000))
    .unwrap();

    // fetches at 10:00:00 and 10:00:01, a cooldown of 10s, a fetch at 10:00:11, a cooldown of 20s
    assert_eq!(at("10:00:31"), now_text(&clock));
    assert_eq!(4, receiver.get_fetch_sizes().len());
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_events(
        &[("transport", "10:00:11"), ("transport", "10:00:31")],
        &events,
    );
    let warnings = logger.at(LogLevel::Warning);
    assert_eq!(3, warnings.len());
    for (message, context) in warnings {
        assert_eq!(
            "Fetching messages from transport {transport} failed: {error}",
            message
        );
        assert_eq!(
            vec!["transport", "error", "exception"],
            context.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>()
        );
        assert_eq!(
            Some(Value::from("transport")),
            logged(&context, "transport")
        );
        assert_eq!(
            Some(Value::from("Connection refused.")),
            logged(&context, "error")
        );
    }
}

#[test]
fn testWorkerKeepsConsumingOtherTransportsWhileFetchingFromOneFails() {
    let failing = DummyReceiver::failing(vec![Err(refused()), Err(refused())]).shared();
    let other = DummyReceiver::of(vec![
        vec![envelope("other 1")],
        vec![envelope("other 2")],
        vec![envelope("other 3")],
    ])
    .shared();
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(3));
    let events = cooldown_events(&dispatcher);
    let clock = clock_at(START);

    worker(Setup {
        receivers: &[("failing", &failing), ("other", &other)],
        bus: message_bus(),
        dispatcher: Some(&dispatcher),
        logger: None,
        clock: &clock,
        cooldown: ("failing", multiplier(2, 10000, &clock)),
    })
    .run(&RunOptions::default())
    .unwrap();

    assert_eq!(at("10:00:00"), now_text(&clock));
    assert_eq!(2, failing.get_fetch_sizes().len());
    assert_eq!(3, other.get_acknowledge_count());
    assert_events(&[("failing", "10:00:10")], &events);
}

#[test]
fn testWorkerStopsWhenFetchingFailsFromATransportWithoutCooldownStrategy() {
    let exception = refused();
    let failing = DummyReceiver::failing(vec![Err(Arc::clone(&exception))]).shared();
    let other = DummyReceiver::of(vec![vec![envelope("other")]]).shared();
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let clock = clock_at(START);

    let failure = worker(Setup {
        receivers: &[("failing", &failing), ("other", &other)],
        bus: message_bus(),
        dispatcher: Some(&dispatcher),
        logger: None,
        clock: &clock,
        cooldown: ("other", multiplier(1, 1000, &clock)),
    })
    .run(&RunOptions::default())
    .unwrap_err();

    assert!(Arc::ptr_eq(&exception, &failure));
    assert_eq!(0, other.get_acknowledge_count());
}

#[test]
fn testWorkerStoppingWhenEmptyTreatsATransportFailingToFetchAsEmpty() {
    let receiver = DummyReceiver::failing(vec![
        Err(refused()),
        Ok(vec![envelope("waits for the next run")]),
    ])
    .shared();
    let clock = clock_at(START);

    worker(Setup {
        receivers: &[("transport", &receiver)],
        bus: message_bus(),
        dispatcher: None,
        logger: None,
        clock: &clock,
        cooldown: ("transport", multiplier(5, 1000, &clock)),
    })
    .run(&options(|o| o.stop_when_empty = true))
    .unwrap();

    assert_eq!(1, receiver.get_fetch_sizes().len());
    assert_eq!(0, receiver.get_acknowledge_count());
}
