//! The worker with an execution strategy of the test.
//!
//! Upstream: symfony/messenger Tests/WorkerTest.php

use php2rs_rustfony_messenger::event_listener::StopWorkerOnIdleListener;
use php2rs_rustfony_messenger::execution::{Force, MessageExecutionStrategyInterface, OnHandled};
use php2rs_rustfony_messenger::stamp::BusNameStamp;

use super::*;

/// `StopWorkerOnIdleListener` as a subscriber.
fn stop_on_idle(dispatcher: &EventDispatcher) {
    subscribe(dispatcher, StopWorkerOnIdleListener::new(None));
}

fn text(envelope: &Envelope) -> String {
    text_of(envelope.get_message())
}

/// `$onHandled($envelope, $transportName, $acked, null)` for each.
fn hand_over(messages: Vec<(Envelope, String)>, on_handled: &OnHandled) -> Result<()> {
    for (envelope, transport_name) in messages {
        on_handled.call(envelope, &transport_name, &Arc::default(), None)?;
    }
    Ok(())
}

/// `PausingExecutionStrategy`: takes one message at a time.
#[derive(Default)]
struct PausingExecutionStrategy {
    executed: Mutex<Vec<String>>,
    in_flight: Mutex<Vec<(Envelope, String)>>,
}

impl MessageExecutionStrategyInterface for PausingExecutionStrategy {
    fn execute(&self, envelope: Envelope, transport_name: &str, _: &OnHandled) -> Result<()> {
        self.executed.lock().unwrap().push(text(&envelope));
        self.in_flight
            .lock()
            .unwrap()
            .push((envelope, transport_name.to_owned()));
        Ok(())
    }

    fn should_pause_consumption(&self) -> bool {
        !self.in_flight.lock().unwrap().is_empty()
    }

    fn wait(&self, on_handled: &OnHandled, _timeout: Option<f64>) -> Result<bool> {
        self.flush(on_handled, Force::Bool(false))
    }

    fn flush(&self, on_handled: &OnHandled, _force: Force) -> Result<bool> {
        let in_flight = std::mem::take(&mut *self.in_flight.lock().unwrap());
        let flushed = !in_flight.is_empty();
        hand_over(in_flight, on_handled)?;
        Ok(flushed)
    }

    fn shutdown(&self) {}
}

/// `DeferringExecutionStrategy($handler)`: handles its messages when it is
/// forced to.
struct DeferringExecutionStrategy {
    handler: Box<dyn Fn(&Envelope) + Send + Sync>,
    in_flight: Mutex<Vec<(Envelope, String)>>,
}

impl MessageExecutionStrategyInterface for DeferringExecutionStrategy {
    fn execute(&self, envelope: Envelope, transport_name: &str, _: &OnHandled) -> Result<()> {
        self.in_flight
            .lock()
            .unwrap()
            .push((envelope, transport_name.to_owned()));
        Ok(())
    }

    fn should_pause_consumption(&self) -> bool {
        false
    }

    fn wait(&self, _: &OnHandled, _timeout: Option<f64>) -> Result<bool> {
        Ok(false)
    }

    fn flush(&self, on_handled: &OnHandled, force: Force) -> Result<bool> {
        if force != Force::Bool(true) {
            return Ok(false);
        }
        let in_flight = std::mem::take(&mut *self.in_flight.lock().unwrap());
        let flushed = !in_flight.is_empty();
        for (envelope, _) in &in_flight {
            (self.handler)(envelope);
        }
        hand_over(in_flight, on_handled)?;
        Ok(flushed)
    }

    fn shutdown(&self) {}
}

/// `AppendableReceiver($queue)`: messages can be added while it is read.
struct AppendableReceiver {
    queue: Mutex<Vec<Envelope>>,
    acked: Mutex<Vec<String>>,
}

impl AppendableReceiver {
    fn new(queue: Vec<Envelope>) -> Arc<Self> {
        Arc::new(Self {
            queue: Mutex::new(queue),
            acked: Mutex::default(),
        })
    }

    fn push(&self, envelope: Envelope) {
        self.queue.lock().unwrap().push(envelope);
    }

    fn assert_acked(&self, expected: &[&str]) {
        assert_eq!(expected, *self.acked.lock().unwrap());
        assert_eq!(0, self.queue.lock().unwrap().len());
    }
}

impl ReceiverInterface for AppendableReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let mut queue = self.queue.lock().unwrap();
        let count = usize::try_from(fetch_size.unwrap_or(1))
            .unwrap()
            .min(queue.len());
        Ok(queue.drain(..count).collect())
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.acked.lock().unwrap().push(text(envelope));
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

#[test]
fn testBusNameOptionOverridesTheStampedBusName() {
    let envelope = envelope("Hello").with_stamp(BusNameStamp::new("origin.bus"));
    let receiver = DummyReceiver::of(vec![vec![envelope]]).shared();
    let names: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let seen = Arc::clone(&names);
    let bus = bus(move |envelope| {
        seen.lock().unwrap().push(
            envelope
                .all_of(BusNameStamp::CLASS)
                .iter()
                .filter_map(|s| stamp_as::<BusNameStamp>(s))
                .map(|s| s.get_bus_name().to_owned())
                .collect(),
        );
        Ok(envelope)
    });
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    worker_with(
        named(&[("transport", &receiver)]),
        bus,
        &dispatcher,
        &mock_clock(),
    )
    .run(&options(|o| o.bus_name = Some("forced.bus".to_owned())))
    .unwrap();

    assert_eq!(vec![vec!["forced.bus".to_owned()]], *names.lock().unwrap());
}

#[test]
fn testWorkerFetchesAgainWhenTheBufferedEnvelopesAreDrained() {
    let receiver = DummyReceiver::of(vec![
        vec![envelope("first"), envelope("second")],
        vec![envelope("third"), envelope("fourth")],
        vec![],
    ])
    .shared();
    let dispatcher = dispatcher();
    stop_on_idle(&dispatcher);

    Worker::new(
        named(&[("transport", &receiver)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            message_execution_strategy: Some(Arc::new(PausingExecutionStrategy::default())),
            ..WorkerOptions::default()
        },
    )
    .run(&options(|o| o.fetch_size = Some(2)))
    .unwrap();

    assert_eq!(4, receiver.get_acknowledge_count());
}

#[test]
fn testDrainedBufferedEnvelopesDoNotDelayHigherPriorityReceivers() {
    let high = DummyReceiver::of(vec![vec![], vec![envelope("high")]]).shared();
    let low = DummyReceiver::of(vec![
        vec![envelope("low1"), envelope("low2")],
        vec![envelope("low3"), envelope("low4")],
    ])
    .shared();
    let dispatcher = dispatcher();
    stop_on_idle(&dispatcher);
    let strategy = Arc::new(PausingExecutionStrategy::default());

    Worker::new(
        named(&[("high", &high), ("low", &low)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            message_execution_strategy: Some(
                Arc::clone(&strategy) as Arc<dyn MessageExecutionStrategyInterface>
            ),
            ..WorkerOptions::default()
        },
    )
    .run(&options(|o| o.fetch_size = Some(2)))
    .unwrap();

    assert_eq!(
        ["low1", "low2", "high", "low3", "low4"].as_slice(),
        *strategy.executed.lock().unwrap()
    );
}

#[test]
fn testStopWhenEmptyHandlesTheMessagesDispatchedByPendingBatches() {
    let receiver = AppendableReceiver::new(vec![envelope("first")]);
    // `FollowUpBatchHandler`
    let queue = Arc::clone(&receiver);
    let handler = Arc::new(
        BatchHandler::new(
            ANONYMOUS_BATCH_HANDLER,
            Box::new(move |jobs: &[Job]| {
                for (job, ack) in jobs {
                    if "first" == text_of(job) {
                        queue.push(envelope("follow-up"));
                    }
                    ack.ack(Value::Null)?;
                }
                Ok(())
            }),
        )
        .with_idle_timeout(None),
    );
    let bus = bus_of(vec![handle_middleware(vec![
        handler.descriptor(PhpArray::new()),
    ])]);

    Worker::new(
        vec![("transport".to_owned(), Arc::clone(&receiver) as Receiver)],
        bus,
        WorkerOptions {
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    )
    .run(&options(|o| {
        o.stop_when_empty = true;
        o.time_limit = Some(10.0);
    }))
    .unwrap();

    receiver.assert_acked(&["first", "follow-up"]);
}

#[test]
fn testStopWhenEmptyHandlesTheMessagesDispatchedByTheMessagesInFlight() {
    let receiver = AppendableReceiver::new(vec![envelope("first")]);
    let queue = Arc::clone(&receiver);
    let strategy = DeferringExecutionStrategy {
        handler: Box::new(move |handled| {
            if "first" == text(handled) {
                queue.push(envelope("follow-up"));
            }
        }),
        in_flight: Mutex::default(),
    };

    Worker::new(
        vec![("transport".to_owned(), Arc::clone(&receiver) as Receiver)],
        message_bus(),
        WorkerOptions {
            clock: as_clock(&mock_clock()),
            message_execution_strategy: Some(Arc::new(strategy)),
            ..WorkerOptions::default()
        },
    )
    .run(&options(|o| {
        o.stop_when_empty = true;
        o.time_limit = Some(10.0);
    }))
    .unwrap();

    receiver.assert_acked(&["first", "follow-up"]);
}

/// The strategy of `testIdleWorkerWaitsForTheMessagesInFlightInsteadOfSleeping`.
struct WaitingStrategy {
    clock: Arc<MockClock>,
    waited: f64,
    handled: bool,
    timeouts: Mutex<Vec<Option<f64>>>,
}

impl MessageExecutionStrategyInterface for WaitingStrategy {
    fn execute(&self, _: Envelope, _: &str, _: &OnHandled) -> Result<()> {
        Ok(())
    }

    fn should_pause_consumption(&self) -> bool {
        false
    }

    fn wait(&self, _: &OnHandled, timeout: Option<f64>) -> Result<bool> {
        self.timeouts.lock().unwrap().push(timeout);
        self.clock.sleep(self.waited).unwrap();
        Ok(self.handled)
    }

    fn flush(&self, _: &OnHandled, _: Force) -> Result<bool> {
        Ok(false)
    }

    fn shutdown(&self) {}
}

#[rstest]
#[case::a_message_was_handled(0.0, true, 0.0)]
#[case::nothing_was_handled_before_the_timeout(1.0, false, 1.0)]
#[case::nothing_was_in_flight(0.0, false, 1.0)]
fn testIdleWorkerWaitsForTheMessagesInFlightInsteadOfSleeping(
    #[case] waited: f64,
    #[case] handled: bool,
    #[case] expected_elapsed: f64,
) {
    let clock = mock_clock();
    let strategy = Arc::new(WaitingStrategy {
        clock: Arc::clone(&clock),
        waited,
        handled,
        timeouts: Mutex::default(),
    });
    let idle_events = AtomicUsize::new(0);
    let dispatcher = dispatcher();
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() && 1 <= idle_events.fetch_add(1, Ordering::SeqCst) {
                event.get_worker().stop();
            }
        },
    );
    let worker = Worker::new(
        named(&[("transport", &DummyReceiver::of(vec![]).shared())]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&clock),
            message_execution_strategy: Some(
                Arc::clone(&strategy) as Arc<dyn MessageExecutionStrategyInterface>
            ),
            ..WorkerOptions::default()
        },
    );
    let start = seconds(&clock);
    worker.run(&options(|o| o.sleep = 1_000_000)).unwrap();

    assert_eq!(vec![Some(1.0)], *strategy.timeouts.lock().unwrap());
    assert!((seconds(&clock) - start - expected_elapsed).abs() < 0.001);
}

#[test]
fn testWorkerShouldLogOnStart() {
    let logger = Arc::new(RecordingLogger::default());
    Worker::new(
        named(&[
            ("transport1", &DummyReceiver::of(vec![]).shared()),
            ("transport2", &DummyReceiver::of(vec![]).shared()),
        ]),
        message_bus(),
        WorkerOptions {
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    )
    .run(&options(|o| o.stop_when_empty = true))
    .unwrap();

    assert_logs(
        &logger,
        &[
            (
                "Starting worker.",
                context([(
                    "transport_names",
                    Value::Array(PhpArray::list(strings(&["transport1", "transport2"]))),
                )]),
            ),
            (
                "Worker stopped because no message was available",
                Vec::new(),
            ),
        ],
    );
}

/// `ConnectionKeepaliveReceiverInterface`: only the message that is being
/// handled is kept alive, and each when its turn comes. PHP also checks
/// that the receiver is read lazily; a receiver here gives a list.
#[test]
fn connection_keepalive_receiver_keeps_the_handled_message_alive() {
    let first = envelope("Hey");
    let second = envelope("Bob");
    let receiver = DummyReceiver::of(vec![vec![first.clone(), second.clone()]])
        .with_connection_keepalive()
        .shared();
    let slot = WorkerSlot(Arc::default());
    let keepalives: Arc<Mutex<Vec<Vec<Envelope>>>> = Arc::default();
    let (alarm, seen, kept) = (slot.clone(), Arc::clone(&keepalives), Arc::clone(&receiver));
    let bus = bus_of(vec![handle_middleware(vec![HandlerDescriptor::closure(
        move |_| {
            alarm.alarm();
            seen.lock().unwrap().push(take_keepalives(&kept));
            Ok(Value::Null)
        },
        PhpArray::new(),
    )])]);
    let dispatcher = dispatcher();
    stop_on_idle(&dispatcher);

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    slot.set(&worker);
    worker.run(&options(|o| o.fetch_size = Some(2))).unwrap();
    worker.keepalive(Some(2)).unwrap();
    slot.clear();

    let keepalives = keepalives.lock().unwrap();
    assert_eq!(2, keepalives.len());
    assert!(same_envelopes(&[first], &keepalives[0]));
    assert!(same_envelopes(&[second], &keepalives[1]));
    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(2, receiver.get_acknowledge_count());
}
