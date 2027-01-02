//! Upstream: symfony/messenger Tests/WorkerTest.php

mod batches;
mod cooldown;
mod execution;
mod parallel;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value, clock, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
    WorkerRateLimitedEvent, WorkerRunningEvent, WorkerStartedEvent, WorkerStoppedEvent,
};
use php2rs_rustfony_messenger::event_listener::{
    ResetServicesListener, SendFailedMessageForRetryListener, StopWorkerOnMessageLimitListener,
};
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, Throwable,
    WrappedExceptions, downcast, thrown, wrapped_exceptions,
};
use php2rs_rustfony_messenger::handler::{
    Acknowledger, BatchHandler, BatchHandlerInterface, BatchProcess, HandlerDescriptor,
    HandlersLocator, Job, acknowledger_of,
};
use php2rs_rustfony_messenger::middleware::{
    HandleMessageMiddleware, Middleware, MiddlewareInterface, StackInterface,
};
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{
    AckStamp, ConsumedByWorkerStamp, FlushBatchHandlersStamp, HandledStamp, NoAutoAckStamp,
    ReceivedStamp, SentStamp, Stamp, stamp_as,
};
use php2rs_rustfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use php2rs_rustfony_messenger::worker::{RunOptions, WorkerOptions};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface, Worker};
use psr_log::{LogLevel, LoggerInterface, context};
use rstest::rstest;
use symfony_clock::{ClockInterface, MockClock, PsrClockInterface};
use symfony_dependency_injection::ServicesResetter;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventObject, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{RateLimiterFactory, RateLimiterFactoryInterface};

use crate::dummy_receiver::{DummyReceiver, FailingReceiver, Keepalive, receiver};
use crate::support::{
    DUMMY_MESSAGE, DummyStamp, MockSender, RecordingLogger, dummy_message, fixture_message, logged,
    same_envelopes,
};

/// `createMock(MessageBusInterface::class)` answering with a callback.
struct FnBus<F>(F);

impl<F: Fn(Envelope) -> Result<Envelope> + Send + Sync> MessageBusInterface for FnBus<F> {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        (self.0)(Envelope::wrap(message, stamps))
    }
}

fn bus(
    f: impl Fn(Envelope) -> Result<Envelope> + Send + Sync + 'static,
) -> Arc<dyn MessageBusInterface> {
    Arc::new(FnBus(f))
}

/// `willReturnArgument(0)`.
fn echo_bus() -> Arc<dyn MessageBusInterface> {
    bus(Ok)
}

fn message_bus() -> Arc<dyn MessageBusInterface> {
    Arc::new(MessageBus::new(Vec::new()))
}

fn mock_clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("now", None).unwrap())
}

fn clock_at(now: &str) -> Arc<MockClock> {
    Arc::new(MockClock::new(now, None).unwrap())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "`WorkerOptions` takes an `Option`"
)]
fn as_clock(clock: &Arc<MockClock>) -> Option<Arc<dyn ClockInterface>> {
    Some(Arc::clone(clock) as Arc<dyn ClockInterface>)
}

/// `$clock->now()` in UTC, as text.
/// `$now->getTimestamp() + $now->getMicrosecond() / 1e6`.
fn seconds(clock: &MockClock) -> f64 {
    PsrClockInterface::now(clock).format("U.u").parse().unwrap()
}

fn now_text(clock: &MockClock) -> String {
    PsrClockInterface::now(clock).format("Y-m-d H:i:s.uP")
}

fn dispatcher() -> Arc<EventDispatcher> {
    Arc::new(EventDispatcher::new())
}

fn listen<E: EventObject>(
    dispatcher: &EventDispatcher,
    class: &str,
    f: impl Fn(&mut E) + Send + Sync + 'static,
) {
    dispatcher
        .add_listener(
            class,
            Listener::closure(move |event, _, _| {
                if let Some(event) = event.downcast_mut::<E>() {
                    f(event);
                }
                Ok(())
            }),
            0,
        )
        .unwrap();
}

fn subscribe(dispatcher: &EventDispatcher, subscriber: impl EventSubscriber + 'static) {
    dispatcher
        .add_subscriber(Arc::new(subscriber) as Arc<dyn EventSubscriber>)
        .unwrap();
}

fn message_limit(limit: i64) -> StopWorkerOnMessageLimitListener {
    StopWorkerOnMessageLimitListener::new(limit, None).unwrap()
}

/// Stops the worker on its first `WorkerRunningEvent`.
fn stop_on_running(dispatcher: &EventDispatcher) {
    listen(
        dispatcher,
        WorkerRunningEvent::CLASS,
        |event: &mut WorkerRunningEvent| {
            event.get_worker().stop();
        },
    );
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "`WorkerOptions` takes an `Option`"
)]
fn as_dispatcher(dispatcher: &Arc<EventDispatcher>) -> Option<Arc<dyn EventDispatcherInterface>> {
    Some(Arc::clone(dispatcher) as Arc<dyn EventDispatcherInterface>)
}

fn named(receivers: &[(&str, &Arc<DummyReceiver>)]) -> Vec<(String, Receiver)> {
    receivers
        .iter()
        .map(|(name, r)| ((*name).to_owned(), receiver(r)))
        .collect()
}

/// `[$receiver1, $receiver2]`: keys 0, 1, ...
fn listed(receivers: &[&Arc<DummyReceiver>]) -> Vec<(String, Receiver)> {
    receivers
        .iter()
        .enumerate()
        .map(|(i, r)| (i.to_string(), receiver(r)))
        .collect()
}

fn envelope(message: &str) -> Envelope {
    Envelope::new(dummy_message(message), Vec::new())
}

fn options(f: impl FnOnce(&mut RunOptions)) -> RunOptions {
    let mut options = RunOptions::default();
    f(&mut options);
    options
}

/// A dispatcher that records the event classes and stops the worker on
/// `WorkerRunningEvent` (`createMock(EventDispatcherInterface::class)`).
#[derive(Default)]
struct RecordingDispatcher {
    events: Mutex<Vec<&'static str>>,
}

impl EventDispatcherInterface for RecordingDispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), symfony_event_dispatcher_contracts::Throwable> {
        self.events.lock().unwrap().push(event.class());
        if let Some(event) = event.downcast_ref::<WorkerRunningEvent>() {
            event.get_worker().stop();
        }
        Ok(())
    }
}

/// Passes `WorkerRunningEvent`s to a `StopWorkerOnMessageLimitListener`.
struct Dispatcher(StopWorkerOnMessageLimitListener);
impl EventDispatcherInterface for Dispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), symfony_event_dispatcher_contracts::Throwable> {
        if let Some(event) = event.downcast_ref::<WorkerRunningEvent>() {
            self.0.on_worker_running(event);
        }
        Ok(())
    }
}

#[test]
fn testWorkerDispatchTheReceivedMessage() {
    let api_message = dummy_message("API");
    let ipa_message = dummy_message("IPA");

    let receiver = DummyReceiver::of(vec![vec![
        Envelope::new(Arc::clone(&api_message), Vec::new()),
        Envelope::new(Arc::clone(&ipa_message), Vec::new()),
    ]])
    .shared();

    let envelopes = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&envelopes);
    let bus = bus(move |envelope| {
        seen.lock().unwrap().push(envelope.clone());
        Ok(envelope)
    });

    let worker = Worker::new(
        named(&[("transport", &receiver)]),
        bus,
        WorkerOptions {
            event_dispatcher: Some(Arc::new(Dispatcher(message_limit(2)))),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    let envelopes = envelopes.lock().unwrap();
    assert_eq!(2, envelopes.len());
    assert!(Arc::ptr_eq(&api_message, envelopes[0].get_message()));
    assert!(Arc::ptr_eq(&ipa_message, envelopes[1].get_message()));
    assert_eq!(1, envelopes[0].all_of(ReceivedStamp::CLASS).len());
    assert_eq!(1, envelopes[0].all_of(ConsumedByWorkerStamp::CLASS).len());
    assert_eq!(
        "transport",
        envelopes[0]
            .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
            .unwrap()
            .get_transport_name()
    );

    assert_eq!(2, receiver.get_acknowledge_count());
}

#[test]
fn testHandlingErrorCausesReject() {
    let receiver = DummyReceiver::of(vec![vec![Envelope::new(
        dummy_message("Hello"),
        vec![Arc::new(SentStamp::new(
            "Some\\Sender",
            Some("transport1".to_owned()),
        ))],
    )]])
    .shared();

    let bus = bus(|_| Err(thrown("InvalidArgumentException", "Why not")));

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = Worker::new(
        named(&[("transport1", &receiver)]),
        bus,
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(1, receiver.get_reject_count());
    assert_eq!(0, receiver.get_acknowledge_count());
}

#[test]
fn testWorkerDoesNotResetTransportsIfResetServicesListenerIsNotCalled() {
    let envelope = envelope("Hello");
    let resettable_receiver = DummyReceiver::of(vec![vec![envelope]])
        .resettable()
        .shared();

    let dispatcher = dispatcher();
    stop_on_running(&dispatcher);

    let worker = Worker::new(
        listed(&[&resettable_receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();
    assert!(!resettable_receiver.has_been_reset());
}

#[test]
fn testWorkerDoesNotSendNullMessagesToTheBus() {
    let receiver = DummyReceiver::new(vec![None]).shared();

    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let bus = bus(move |envelope| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(envelope)
    });

    let dispatcher = dispatcher();
    stop_on_running(&dispatcher);

    let worker = Worker::new(
        listed(&[&receiver]),
        bus,
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();
    assert_eq!(0, calls.load(Ordering::SeqCst));
}

#[test]
fn testWorkerDispatchesEventsOnSuccess() {
    let envelope = envelope("Hello");
    let receiver = DummyReceiver::of(vec![vec![envelope.clone()]]).shared();

    let bus = bus(move |_| Ok(envelope.clone()));

    let event_dispatcher = Arc::new(RecordingDispatcher::default());

    let worker = Worker::new(
        listed(&[&receiver]),
        bus,
        WorkerOptions {
            event_dispatcher: Some(
                Arc::clone(&event_dispatcher) as Arc<dyn EventDispatcherInterface>
            ),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(
        vec![
            WorkerStartedEvent::CLASS,
            WorkerMessageReceivedEvent::CLASS,
            WorkerMessageHandledEvent::CLASS,
            WorkerRunningEvent::CLASS,
            WorkerStoppedEvent::CLASS,
        ],
        *event_dispatcher.events.lock().unwrap()
    );
}

#[test]
fn testWorkerWithoutDispatcher() {
    let envelope = envelope("Hello");
    let receiver = DummyReceiver::of(vec![vec![envelope.clone()]]).shared();

    let worker_slot: Arc<Mutex<Option<Worker>>> = Arc::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let (slot, counted) = (Arc::clone(&worker_slot), Arc::clone(&calls));
    let bus = bus(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        if let Some(worker) = slot.lock().unwrap().as_ref() {
            worker.stop();
        }
        Ok(envelope.clone())
    });
    let worker = Worker::new(
        listed(&[&receiver]),
        bus,
        WorkerOptions {
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    *worker_slot.lock().unwrap() = Some(worker.clone());

    worker.run(&RunOptions::default()).unwrap();
    // the bus holds the worker: break the cycle
    *worker_slot.lock().unwrap() = None;
    assert_eq!(1, calls.load(Ordering::SeqCst));
}

#[test]
fn testWorkerDispatchesEventsOnError() {
    let envelope = envelope("Hello");
    let receiver = DummyReceiver::of(vec![vec![envelope]]).shared();

    let bus = bus(|_| Err(thrown("InvalidArgumentException", "Oh no!")));

    let event_dispatcher = Arc::new(RecordingDispatcher::default());

    let worker = Worker::new(
        listed(&[&receiver]),
        bus,
        WorkerOptions {
            event_dispatcher: Some(
                Arc::clone(&event_dispatcher) as Arc<dyn EventDispatcherInterface>
            ),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(
        vec![
            WorkerStartedEvent::CLASS,
            WorkerMessageReceivedEvent::CLASS,
            WorkerMessageFailedEvent::CLASS,
            WorkerRunningEvent::CLASS,
            WorkerStoppedEvent::CLASS,
        ],
        *event_dispatcher.events.lock().unwrap()
    );
}

#[test]
fn testWorkerContainsMetadata() {
    let envelope = envelope("Hello");
    let receiver = DummyReceiver::of(vec![vec![envelope.clone()]])
        .with_queues()
        .shared();

    let bus = bus(move |_| Ok(envelope.clone()));

    let dispatcher = dispatcher();
    stop_on_running(&dispatcher);

    let worker = Worker::new(
        named(&[("dummyReceiver", &receiver)]),
        bus,
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| {
            o.queues = Some(vec!["queue1".into(), "queue2".into()]);
        }))
        .unwrap();

    let worker_metadata = worker.get_metadata();

    assert_eq!(
        Some(["queue1".to_owned(), "queue2".to_owned()].as_slice()),
        worker_metadata.get_queue_names()
    );
    assert_eq!(
        ["dummyReceiver".to_owned()].as_slice(),
        worker_metadata.get_transport_names()
    );
}

#[test]
fn testTimeoutIsConfigurable() {
    let api_message = dummy_message("API");
    let api = || Envelope::new(Arc::clone(&api_message), Vec::new());
    let receiver = DummyReceiver::of(vec![
        vec![api(), api()],
        vec![], // will cause a wait
        vec![], // will cause a wait
        vec![api()],
        vec![api()],
        vec![], // will cause a wait
        vec![api()],
    ])
    .shared();

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(5));

    let clock = clock_at("2023-03-19 14:00:00+00:00");
    let worker = Worker::new(
        listed(&[&receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker.run(&options(|o| o.sleep = 1_000_000)).unwrap();
    assert_eq!("2023-03-19 14:00:03.000000+00:00", now_text(&clock));
}

#[test]
fn testWorkerDoesNotSleepWhenStoppedDuringIdleRunningEvent() {
    let clock = clock_at("2023-03-19 14:00:00+00:00");
    let receiver = DummyReceiver::of(vec![vec![]]).shared();

    let dispatcher = dispatcher();
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() {
                event.get_worker().stop();
            }
        },
    );

    let worker = Worker::new(
        listed(&[&receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker.run(&options(|o| o.sleep = 1_000_000)).unwrap();

    assert_eq!("2023-03-19 14:00:00.000000+00:00", now_text(&clock));
}

#[test]
fn testWorkerCapsIdleSleepToRemainingTimeLimitAfterMessageConsumption() {
    let clock = clock_at("2023-03-19 14:00:00+00:00");
    let receiver = DummyReceiver::of(vec![vec![envelope("API")], vec![]]).shared();

    let dispatcher = dispatcher();
    let sleeper = Arc::clone(&clock);
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if !event.is_worker_idle() {
                sleeper.sleep(50).unwrap();
            }
        },
    );

    let worker = Worker::new(
        listed(&[&receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| {
            o.sleep = 20_000_000;
            o.time_limit = Some(60.0);
        }))
        .unwrap();

    assert_eq!("2023-03-19 14:01:00.000000+00:00", now_text(&clock));
}

#[test]
fn testWorkerLogsWhenStoppedDueToTimeLimit() {
    let clock = clock_at("2023-03-19 14:00:00+00:00");
    let receiver = DummyReceiver::of(vec![vec![]]).shared();

    let logger = Arc::new(RecordingLogger::default());

    let dispatcher = dispatcher();
    let sleeper = Arc::clone(&clock);
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() {
                sleeper.sleep(70).unwrap();
            }
        },
    );

    let worker = Worker::new(
        listed(&[&receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| {
            o.sleep = 1_000_000;
            o.time_limit = Some(60.0);
        }))
        .unwrap();

    assert!(logger.at(LogLevel::Info).contains(&(
        "Worker stopped due to time limit of {timeLimit}s exceeded".to_owned(),
        context([("timeLimit", Value::Int(60))])
    )));
}

#[test]
fn testWorkerClosesCloseableReceiversAfterItStopped() {
    let clock = clock_at("2023-03-19 14:00:00+00:00");
    let closeable_receiver = DummyReceiver::of(vec![vec![]]).closeable(None).shared();
    let receiver = DummyReceiver::of(vec![vec![]]).shared();

    let dispatcher = dispatcher();
    let sleeper = Arc::clone(&clock);
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() {
                sleeper.sleep(70).unwrap();
            }
        },
    );
    let close_count_when_stopped = Arc::new(Mutex::new(None));
    let (seen, closeable) = (
        Arc::clone(&close_count_when_stopped),
        Arc::clone(&closeable_receiver),
    );
    listen(
        &dispatcher,
        WorkerStoppedEvent::CLASS,
        move |_: &mut WorkerStoppedEvent| {
            *seen.lock().unwrap() = Some(closeable.close_count());
        },
    );

    let worker = Worker::new(
        named(&[("closeable", &closeable_receiver), ("other", &receiver)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| {
            o.sleep = 1_000_000;
            o.time_limit = Some(60.0);
        }))
        .unwrap();

    assert_eq!(
        Some(0),
        *close_count_when_stopped.lock().unwrap(),
        "Listeners of WorkerStoppedEvent can still use the receivers."
    );
    assert_eq!(1, closeable_receiver.close_count());
}

#[test]
fn testWorkerClosesCloseableReceiversWhenItFails() {
    let closeable_receiver = DummyReceiver::of(vec![vec![]]).closeable(None).shared();
    let failing_receiver: Receiver = Arc::new(FailingReceiver(
        MessengerException::new(ExceptionClass::Transport, "Connection refused.").into(),
    ));

    let worker = Worker::new(
        vec![
            ("closeable".to_owned(), receiver(&closeable_receiver)),
            ("failing".to_owned(), failing_receiver),
        ],
        message_bus(),
        WorkerOptions {
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );

    let Err(e) = worker.run(&RunOptions::default()) else {
        panic!("TransportException expected");
    };
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert_eq!("Connection refused.", e.message().to_string());
    assert_eq!(1, closeable_receiver.close_count());
}

#[test]
fn testFailingToCloseAReceiverIsLoggedAndDoesNotPreventClosingTheOthers() {
    let failing_receiver = DummyReceiver::of(vec![vec![envelope("Hey")]])
        .closeable(Some(
            MessengerException::new(ExceptionClass::Transport, "Connection lost.").into(),
        ))
        .shared();
    let receiver = DummyReceiver::of(vec![vec![]]).closeable(None).shared();

    let logger = Arc::new(RecordingLogger::default());

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = Worker::new(
        named(&[("failing", &failing_receiver), ("other", &receiver)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    let warnings = logger.at(LogLevel::Warning);
    assert_eq!(1, warnings.len());
    assert_eq!(
        "Closing the transport \"{transport}\" failed: {error}",
        warnings[0].0
    );
    let value = |key: &str| {
        warnings[0]
            .1
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(Some("failing".into()), value("transport"));
    assert_eq!(Some(Value::from("Connection lost.").into()), value("error"));

    assert_eq!(1, failing_receiver.close_count());
    assert_eq!(1, receiver.close_count());
}

#[test]
fn testWorkerReachesTheTimeLimitWhenOneMicrosecondRemains() {
    let clock = clock_at("2023-03-19 14:00:00+00:00");
    let receiver = DummyReceiver::of(vec![vec![envelope("API")]]).shared();

    let idle_count = Arc::new(AtomicUsize::new(0));
    let dispatcher = dispatcher();
    let (sleeper, idle) = (Arc::clone(&clock), Arc::clone(&idle_count));
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if !event.is_worker_idle() {
                sleeper.sleep(59.999_999).unwrap();
            } else if 10 < idle.fetch_add(1, Ordering::SeqCst) + 1 {
                // the worker would loop forever without sleeping otherwise
                event.get_worker().stop();
            }
        },
    );

    let worker = Worker::new(
        listed(&[&receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| {
            o.sleep = 1_000_000;
            o.time_limit = Some(60.0);
        }))
        .unwrap();

    assert_eq!("2023-03-19 14:01:00.000000+00:00", now_text(&clock));
    assert_eq!(1, idle_count.load(Ordering::SeqCst));
}

#[test]
fn testWorkerWithMultipleReceivers() {
    // envelopes, in their expected delivery order
    let envelope1 = envelope("message1");
    let envelope2 = envelope("message2");
    let envelope3 = envelope("message3");
    let envelope4 = envelope("message4");
    let envelope5 = envelope("message5");
    let envelope6 = envelope("message6");

    // Round 1) receiver 1 & 2 have nothing, receiver 3 processes envelope1 and envelope2
    // Round 2) receiver 1 has nothing, receiver 2 processes envelope3, receiver 3 is not called
    // Round 3) receiver 1 processes envelope 4, receivers 2 & 3 are not called
    // Round 4) receiver 1 processes envelope 5, receivers 2 & 3 are not called
    // Round 5) receiver 1 has nothing, receiver 2 has nothing, receiver 3 has envelope 6
    let receiver1 = DummyReceiver::of(vec![
        vec![],
        vec![],
        vec![envelope4.clone()],
        vec![envelope5.clone()],
        vec![],
    ])
    .shared();
    let receiver2 = DummyReceiver::of(vec![vec![], vec![envelope3.clone()], vec![]]).shared();
    let receiver3 = DummyReceiver::of(vec![
        vec![envelope1.clone(), envelope2.clone()],
        vec![],
        vec![envelope6.clone()],
    ])
    .shared();

    let processed_envelopes = Arc::new(Mutex::new(Vec::new()));
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(6));
    let processed = Arc::clone(&processed_envelopes);
    listen(
        &dispatcher,
        WorkerMessageReceivedEvent::CLASS,
        move |event: &mut WorkerMessageReceivedEvent| {
            processed.lock().unwrap().push(event.get_envelope().clone());
        },
    );
    let worker = Worker::new(
        listed(&[&receiver1, &receiver2, &receiver3]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    // make sure they were processed in the correct order
    assert!(crate::support::same_envelopes(
        &[
            envelope1, envelope2, envelope3, envelope4, envelope5, envelope6
        ],
        &processed_envelopes.lock().unwrap()
    ));
}

#[test]
fn testWorkerLimitQueues() {
    let receiver = DummyReceiver::of(vec![vec![envelope("message1")]])
        .with_queues()
        .shared();

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = Worker::new(
        named(&[("transport", &receiver)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| o.queues = Some(vec!["foo".into()])))
        .unwrap();

    assert_eq!(
        vec![vec!["foo".to_owned()]],
        *receiver.queue_names.lock().unwrap()
    );
    assert_eq!(
        vec![1],
        *receiver.get_from_queues_fetch_sizes.lock().unwrap()
    );
}

#[test]
fn testWorkerPassesFetchSizeToReceiver() {
    let receiver = DummyReceiver::of(vec![vec![envelope("message1")]]).shared();

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = Worker::new(
        named(&[("transport", &receiver)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&options(|o| o.fetch_size = Some(7))).unwrap();

    assert_eq!(vec![7], receiver.get_fetch_sizes());
}

#[test]
fn testWorkerPassesFetchSizeToQueueReceiver() {
    let receiver = DummyReceiver::of(vec![vec![envelope("message1")]])
        .with_queues()
        .shared();

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = Worker::new(
        named(&[("transport", &receiver)]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&options(|o| {
            o.queues = Some(vec!["foo".into()]);
            o.fetch_size = Some(7);
        }))
        .unwrap();

    assert_eq!(
        vec![vec!["foo".to_owned()]],
        *receiver.queue_names.lock().unwrap()
    );
    assert_eq!(
        vec![7],
        *receiver.get_from_queues_fetch_sizes.lock().unwrap()
    );
}

#[test]
fn testWorkerLimitQueuesUnsupported() {
    let receiver1 = DummyReceiver::of(vec![]).with_queues().shared();
    let receiver2 = DummyReceiver::of(vec![]).shared();

    let worker = Worker::new(
        named(&[("transport1", &receiver1), ("transport2", &receiver2)]),
        message_bus(),
        WorkerOptions {
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    let Err(e) = worker.run(&options(|o| o.queues = Some(vec!["foo".into()]))) else {
        panic!("RuntimeException expected");
    };
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\RuntimeException"));
    assert_eq!(
        "Receiver for \"transport2\" does not implement \"Symfony\\Component\\Messenger\\Transport\\Receiver\\QueueReceiverInterface\".",
        e.message().to_string()
    );
}

#[test]
fn testWorkerMessageReceivedEventMutability() {
    const STAMP: &str = "Symfony\\Component\\Messenger\\Stamp\\StampInterface@anonymous";

    let envelope = envelope("Hello");
    let receiver = DummyReceiver::of(vec![vec![envelope]]).shared();

    let event_dispatcher = dispatcher();
    subscribe(&event_dispatcher, message_limit(1));
    listen(
        &event_dispatcher,
        WorkerMessageReceivedEvent::CLASS,
        |event: &mut WorkerMessageReceivedEvent| {
            event.add_stamps([Arc::new(DummyStamp {
                class: STAMP,
                parents: &[],
            }) as Stamp]);
        },
    );

    let worker = Worker::new(
        listed(&[&receiver]),
        echo_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&event_dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    let envelope = receiver.get_acknowledged_envelopes()[0].clone();
    assert_eq!(1, envelope.all_of(STAMP).len());
}

#[test]
fn testWorkerRateLimitMessages() {
    // ClockMock::register(Reservation::class), ClockMock::register(InMemoryStorage::class)
    let _clock = clock::mock_at(clock::microtime());
    let envelopes = vec![
        envelope("message1"),
        envelope("message2"),
        envelope("message3"),
        envelope("message4"),
    ];
    let receiver = DummyReceiver::of(vec![envelopes]).shared();

    let event_dispatcher = dispatcher();
    subscribe(&event_dispatcher, message_limit(4));

    let rate_limit_count = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&rate_limit_count);
    listen(
        &event_dispatcher,
        WorkerRateLimitedEvent::CLASS,
        move |_: &mut WorkerRateLimitedEvent| {
            counted.fetch_add(1, Ordering::SeqCst);
        },
    );

    let mut config = php2rs_compatibility_tools::value::PhpArray::new();
    config.insert("id", Value::from("bus"));
    config.insert("policy", Value::from("fixed_window"));
    config.insert("limit", Value::Int(1));
    config.insert("interval", Value::from("1 minute"));
    let rate_limit_factory =
        RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).unwrap();

    let worker = Worker::new(
        named(&[("bus", &receiver)]),
        echo_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&event_dispatcher),
            rate_limiters: Some(vec![(
                "bus".to_owned(),
                Arc::new(rate_limit_factory) as Arc<dyn RateLimiterFactoryInterface>,
            )]),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(4, receiver.get_acknowledge_count());
    assert_eq!(3, rate_limit_count.load(Ordering::SeqCst));
}

/// A worker of a receiver `bus` with this rate limit, without a clock of
/// its own.
fn rate_limited(
    receiver: &Arc<DummyReceiver>,
    event_dispatcher: &Arc<EventDispatcher>,
    config: &PhpArray,
) -> Worker {
    let factory = RateLimiterFactory::new(config, Arc::new(InMemoryStorage::new())).unwrap();
    Worker::new(
        named(&[("bus", receiver)]),
        echo_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(event_dispatcher),
            rate_limiters: Some(vec![(
                "bus".to_owned(),
                Arc::new(factory) as Arc<dyn RateLimiterFactoryInterface>,
            )]),
            ..WorkerOptions::default()
        },
    )
}

/// In PHP a signal interrupts the wait, and its handler stops the worker or
/// does nothing. Here another thread is the one that stops it.
#[rstest]
#[case(false, "2 seconds", 1.9, 30.0)]
#[case(true, "1 hour", 0.0, 30.0)]
fn testOnlySignalsThatStopTheWorkerEndTheRateLimitWait(
    #[case] stop: bool,
    #[case] interval: &str,
    #[case] min_duration: f64,
    #[case] max_duration: f64,
) {
    let receiver =
        DummyReceiver::of(vec![vec![envelope("message1"), envelope("message2")]]).shared();
    let event_dispatcher = dispatcher();
    subscribe(&event_dispatcher, message_limit(2));
    let (limited, is_limited) = std::sync::mpsc::channel();
    let limited = Mutex::new(limited);
    listen(
        &event_dispatcher,
        WorkerRateLimitedEvent::CLASS,
        move |_: &mut WorkerRateLimitedEvent| {
            limited.lock().unwrap().send(Instant::now()).unwrap();
        },
    );
    let worker = rate_limited(
        &receiver,
        &event_dispatcher,
        &php_array![
            "id" => "bus",
            "policy" => "fixed_window",
            "limit" => 1,
            "interval" => interval,
        ],
    );

    let signaled = worker.clone();
    let signal = std::thread::spawn(move || {
        let start = is_limited.recv().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        if stop {
            signaled.stop();
        }
        start
    });
    worker.run(&RunOptions::default()).unwrap();
    let duration = signal.join().unwrap().elapsed().as_secs_f64();

    assert_eq!(2, receiver.get_acknowledge_count());
    assert!(min_duration <= duration, "{duration}");
    assert!(duration < max_duration, "{duration}");
}

#[test]
fn testWorkerReachesTheConfiguredRateLimit() {
    let _clock = clock::mock_at(clock::microtime());
    let receiver = DummyReceiver::of(vec![vec![envelope("message"); 6]]).shared();
    let event_dispatcher = dispatcher();
    subscribe(&event_dispatcher, message_limit(6));

    let start = clock::microtime();
    rate_limited(
        &receiver,
        &event_dispatcher,
        &php_array![
            "id" => "bus",
            "policy" => "token_bucket",
            "limit" => 2,
            "rate" => php_array!["interval" => "1 minute", "amount" => 2],
        ],
    )
    .run(&RunOptions::default())
    .unwrap();

    assert_eq!(6, receiver.get_acknowledge_count());
    let duration = clock::microtime() - start;
    assert!((duration - 120.0).abs() <= 1.0, "{duration}");
}

#[test]
fn testTimeLimitStopsTheWorkerBetweenMessagesFromOneReceiver() {
    let clock = mock_clock();
    let receiver = DummyReceiver::of(vec![vec![envelope("first"), envelope("second")]]).shared();
    let dispatcher = dispatcher();
    let sleeping = Arc::clone(&clock);
    on_running(&dispatcher, move |_, _| sleeping.sleep(1.0).unwrap());

    worker_with(listed(&[&receiver]), message_bus(), &dispatcher, &clock)
        .run(&options(|options| options.time_limit = Some(1.0)))
        .unwrap();

    assert_eq!(1, receiver.get_acknowledge_count());
}

#[test]
fn testWorkerShouldLogOnStop() {
    let logger = Arc::new(RecordingLogger::default());
    let worker = Worker::new(
        Vec::new(),
        message_bus(),
        WorkerOptions {
            event_dispatcher: Some(dispatcher() as Arc<dyn EventDispatcherInterface>),
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );

    worker.stop();

    let infos = logger.at(LogLevel::Info);
    assert_eq!(1, infos.len());
    assert_eq!("Stopping worker.", infos[0].0);
}

// ---------------------------------------------------------------------
// Batch handlers
// ---------------------------------------------------------------------

const DUMMY_BATCH_HANDLER: &str = "Symfony\\Component\\Messenger\\Tests\\DummyBatchHandler";
const ANONYMOUS_BATCH_HANDLER: &str =
    "Symfony\\Component\\Messenger\\Handler\\BatchHandlerInterface@anonymous";

/// `$logs === $expected`, for the records of the level "info".
fn assert_logs(logger: &RecordingLogger, expected: &[(&str, psr_log::Context)]) {
    let records = logger.at(LogLevel::Info);
    assert_eq!(expected.len(), records.len());
    for ((message, context), (logged_message, logged_context)) in expected.iter().zip(&records) {
        assert_eq!(message, logged_message);
        assert_eq!(context.len(), logged_context.len(), "{message}");
        for (key, _) in context {
            assert_eq!(
                logged(context, key),
                logged(logged_context, key),
                "{message}"
            );
        }
    }
}

/// `$message->getMessage()` of a `DummyMessage`.
fn text_of(message: &Object) -> String {
    message
        .downcast_ref::<crate::support::DummyMessage>()
        .map(|m| m.message.clone())
        .or_else(|| {
            message
                .downcast_ref::<crate::support::FixtureMessage>()
                .map(|m| m.message.clone())
        })
        .unwrap_or_default()
}

fn text_arg(arguments: &[Value]) -> String {
    match arguments.first() {
        Some(Value::Object(message)) => text_of(message),
        _ => String::new(),
    }
}

fn alias(alias: &str) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("alias", Value::from(alias));
    options
}

fn locator(descriptors: Vec<HandlerDescriptor>) -> Arc<HandlersLocator> {
    Arc::new(HandlersLocator::new(vec![(
        DUMMY_MESSAGE.to_owned(),
        descriptors,
    )]))
}

fn handle_middleware(descriptors: Vec<HandlerDescriptor>) -> Middleware {
    Arc::new(HandleMessageMiddleware::new(
        locator(descriptors),
        false,
        None,
    ))
}

fn bus_of(middleware: Vec<Middleware>) -> Arc<dyn MessageBusInterface> {
    Arc::new(MessageBus::new(middleware))
}

/// `DummyBatchHandler($delay, $batchSize, $idleTimeout)`: processes its
/// jobs and acks each with its message.
struct DummyBatch {
    handler: Arc<BatchHandler>,
    processed_messages: Arc<Mutex<Vec<Object>>>,
}

impl DummyBatch {
    fn new(batch_size: usize, idle_timeout: Option<i64>) -> Self {
        Self::named(DUMMY_BATCH_HANDLER, batch_size, idle_timeout)
    }

    fn named(class: &'static str, batch_size: usize, idle_timeout: Option<i64>) -> Self {
        let processed_messages: Arc<Mutex<Vec<Object>>> = Arc::default();
        let processed = Arc::clone(&processed_messages);
        let handler = BatchHandler::new(
            class,
            Box::new(move |jobs: &[Job]| {
                *processed.lock().unwrap() = jobs.iter().map(|(m, _)| Arc::clone(m)).collect();
                for (job, ack) in jobs {
                    ack.ack(Value::Object(Arc::clone(job)))?;
                }
                Ok(())
            }),
        )
        .with_batch_size(batch_size)
        .with_idle_timeout(idle_timeout);
        Self {
            handler: Arc::new(handler),
            processed_messages,
        }
    }

    fn descriptor(&self) -> HandlerDescriptor {
        self.handler.descriptor(PhpArray::new())
    }

    fn processed(&self) -> Vec<Object> {
        self.processed_messages.lock().unwrap().clone()
    }
}

/// `createCoordinatedBatchHandler($batchSize, $fails)`: counts its calls;
/// acks with the message text, or nacks "Batch failed.".
struct Coordinated {
    handler: Arc<BatchHandler>,
    calls: Arc<AtomicUsize>,
    fails: Arc<std::sync::atomic::AtomicBool>,
}

impl Coordinated {
    fn new(batch_size: usize, fails: bool) -> Self {
        let fails = Arc::new(std::sync::atomic::AtomicBool::new(fails));
        let failing = Arc::clone(&fails);
        let handler = BatchHandler::new(
            ANONYMOUS_BATCH_HANDLER,
            Box::new(move |jobs: &[Job]| {
                for (message, ack) in jobs {
                    if failing.load(Ordering::SeqCst) {
                        ack.nack(thrown("RuntimeException", "Batch failed."))?;
                    } else {
                        ack.ack(Value::from(text_of(message)))?;
                    }
                }
                Ok(())
            }),
        )
        .with_batch_size(batch_size);
        Self {
            handler: Arc::new(handler),
            calls: Arc::default(),
            fails,
        }
    }

    fn descriptor(&self, options: PhpArray) -> HandlerDescriptor {
        let inner = self.handler.handler_fn();
        let calls = Arc::clone(&self.calls);
        HandlerDescriptor::batch(
            Arc::clone(&self.handler) as Arc<dyn BatchHandlerInterface>,
            Arc::new(move |arguments: &[Value]| {
                calls.fetch_add(1, Ordering::SeqCst);
                inner(arguments)
            }),
            options,
        )
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

/// `createBatchHandler($process)`: a batch of 3.
fn create_batch_handler(
    process: impl Fn(&[Job]) -> Result<()> + Send + Sync + 'static,
) -> Arc<BatchHandler> {
    Arc::new(BatchHandler::new(ANONYMOUS_BATCH_HANDLER, Box::new(process)).with_batch_size(3))
}

/// `createSynchronousBatchHandler($batchSize, $process)`: a batch handler
/// without the trait, which flushes inside the call that fills the batch.
struct SynchronousBatch {
    batch_size: usize,
    process: BatchProcess,
    jobs: Mutex<Vec<Job>>,
}

fn create_synchronous_batch_handler(
    batch_size: usize,
    process: impl Fn(&[Job]) -> Result<()> + Send + Sync + 'static,
    options: PhpArray,
) -> HandlerDescriptor {
    let handler = Arc::new(SynchronousBatch {
        batch_size,
        process: Box::new(process),
        jobs: Mutex::default(),
    });
    let invoked = Arc::clone(&handler);
    HandlerDescriptor::batch(
        handler,
        Arc::new(move |arguments: &[Value]| invoked.invoke(arguments)),
        options,
    )
}

impl SynchronousBatch {
    /// `__invoke(DummyMessage $message, ?Acknowledger $ack = null)`.
    fn invoke(&self, arguments: &[Value]) -> Result<Value> {
        let (Some(Value::Object(message)), Some(ack)) = (
            arguments.first(),
            arguments.get(1).and_then(acknowledger_of),
        ) else {
            panic!("a message and its acknowledger");
        };
        let count = {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.push((Arc::clone(message), ack));
            jobs.len()
        };
        if count < self.batch_size {
            return Ok(Value::Int(i64::try_from(count).unwrap()));
        }
        self.flush(true)?;

        Ok(Value::Int(0))
    }
}

impl BatchHandlerInterface for SynchronousBatch {
    fn flush(&self, force: bool) -> Result<()> {
        if !force {
            return Ok(());
        }
        let jobs = std::mem::take(&mut *self.jobs.lock().unwrap());
        if jobs.is_empty() {
            return Ok(());
        }
        (self.process)(&jobs)
    }

    fn debug_type(&self) -> String {
        ANONYMOUS_BATCH_HANDLER.to_owned()
    }
}

/// `foreach ($jobs as [$message, $ack]) $ack->ack($message->getMessage());`.
fn ack_with_text(jobs: &[Job]) -> Result<()> {
    for (message, ack) in jobs {
        ack.ack(Value::from(text_of(message)))?;
    }
    Ok(())
}

/// `createTransactionMiddleware()`: like `doctrine_transaction`, rolls back
/// on failure and strips the handled stamps.
#[derive(Default)]
struct TransactionMiddleware {
    pending: Mutex<Vec<String>>,
    committed: Mutex<Vec<String>>,
}

impl MiddlewareInterface for TransactionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let result = stack.next().handle(envelope, stack);
        let pending = std::mem::take(&mut *self.pending.lock().unwrap());
        match result {
            Ok(envelope) => {
                self.committed.lock().unwrap().extend(pending);
                Ok(envelope)
            }
            Err(e) => match downcast::<HandlerFailedException>(&e) {
                Some(failed) => Err(HandlerFailedException::new(
                    failed.get_envelope().without_all(HandledStamp::CLASS),
                    failed.get_wrapped_exceptions(None, false),
                )
                .into_throwable()),
                None => Err(e),
            },
        }
    }
}

/// The results of the `HandledStamp`s of an envelope.
fn results(envelope: &Envelope) -> Vec<Value> {
    envelope
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter_map(|s| stamp_as::<HandledStamp>(s).map(|h| h.get_result().clone()))
        .collect()
}

fn handler_names(envelope: &Envelope) -> Vec<String> {
    envelope
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter_map(|s| stamp_as::<HandledStamp>(s).map(|h| h.get_handler_name().to_owned()))
        .collect()
}

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|&v| Value::from(v)).collect()
}

fn worker_with(
    receivers: Vec<(String, Receiver)>,
    bus: Arc<dyn MessageBusInterface>,
    dispatcher: &Arc<EventDispatcher>,
    clock: &Arc<MockClock>,
) -> Worker {
    Worker::new(
        receivers,
        bus,
        WorkerOptions {
            event_dispatcher: as_dispatcher(dispatcher),
            clock: as_clock(clock),
            ..WorkerOptions::default()
        },
    )
}

/// A `WorkerRunningEvent` listener that counts the runs, as a closure's
/// `static $i`.
fn on_running(
    dispatcher: &EventDispatcher,
    f: impl Fn(usize, &WorkerRunningEvent) + Send + Sync + 'static,
) {
    let runs = AtomicUsize::new(0);
    listen(
        dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            let run = runs.fetch_add(1, Ordering::SeqCst) + 1;
            f(run, event);
        },
    );
}

fn failures_listener(dispatcher: &EventDispatcher) -> Arc<Mutex<Vec<(Envelope, Throwable)>>> {
    let failures: Arc<Mutex<Vec<(Envelope, Throwable)>>> = Arc::default();
    let seen = Arc::clone(&failures);
    listen(
        dispatcher,
        WorkerMessageFailedEvent::CLASS,
        move |event: &mut WorkerMessageFailedEvent| {
            seen.lock().unwrap().push((
                event.get_envelope().clone(),
                Arc::clone(event.get_throwable()),
            ));
        },
    );
    failures
}

fn wrapped_messages(e: &Throwable) -> Vec<String> {
    wrapped_exceptions(e).map_or_else(Vec::new, |w| {
        w.get_wrapped_exceptions(None, false)
            .iter()
            .map(|(_, e)| e.message().to_string())
            .collect()
    })
}

fn failed_envelope(e: &Throwable) -> Envelope {
    downcast::<HandlerFailedException>(e)
        .unwrap()
        .get_envelope()
        .clone()
}

#[test]
fn testBatchProcessing() {
    let expected_messages = [dummy_message("Hey"), dummy_message("Bob")];

    let receiver = DummyReceiver::of(vec![
        vec![Envelope::new(Arc::clone(&expected_messages[0]), Vec::new())],
        vec![Envelope::new(Arc::clone(&expected_messages[1]), Vec::new())],
    ])
    .shared();

    let handler = DummyBatch::new(2, Some(1));

    let bus = bus_of(vec![handle_middleware(vec![handler.descriptor()])]);

    let dispatcher = dispatcher();
    let checked = Arc::clone(&receiver);
    on_running(&dispatcher, move |i, event| {
        if 1 < i {
            event.get_worker().stop();
            assert_eq!(2, checked.get_acknowledge_count());
        } else {
            assert_eq!(0, checked.get_acknowledge_count());
        }
    });

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    worker.run(&RunOptions::default()).unwrap();

    let processed = handler.processed();
    assert_eq!(2, processed.len());
    assert!(Arc::ptr_eq(&expected_messages[0], &processed[0]));
    assert!(Arc::ptr_eq(&expected_messages[1], &processed[1]));
}

/// `TraceableMessageBus` for `getDispatchedMessages()`: records which of
/// the dispatches it passes on flush the batch handlers.
struct CountingBus {
    bus: Arc<dyn MessageBusInterface>,
    flushes: Mutex<Vec<bool>>,
}

impl MessageBusInterface for CountingBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let is_flush = Envelope::wrap(Arc::clone(&message), stamps.clone())
            .last(FlushBatchHandlersStamp::CLASS)
            .is_some();
        self.flushes.lock().unwrap().push(is_flush);
        self.bus.dispatch(message, stamps)
    }
}

#[test]
fn testCompletedBatchIsNotRedispatchedWhileWorkerIsIdle() {
    let mut expected_messages = Vec::new();
    let mut received_envelopes = Vec::new();
    for i in 1..=10 {
        let message = dummy_message(&format!("message{i}"));
        expected_messages.push(Arc::clone(&message));
        received_envelopes.push(vec![Envelope::new(message, Vec::new())]);
    }

    let receiver = DummyReceiver::of(received_envelopes).shared();
    let handler = DummyBatch::new(10, Some(1));
    let clock = mock_clock();
    let bus = Arc::new(CountingBus {
        bus: bus_of(vec![Arc::new(HandleMessageMiddleware::new(
            locator(vec![handler.descriptor()]),
            false,
            Some(Arc::clone(&clock) as Arc<dyn ClockInterface>),
        ))]),
        flushes: Mutex::default(),
    });

    let worker = Worker::new(
        named(&[("transport", &receiver)]),
        Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
        WorkerOptions {
            clock: as_clock(&clock),
            ..WorkerOptions::default()
        },
    );
    worker.run(&options(|o| o.time_limit = Some(30.0))).unwrap();

    let processed = handler.processed();
    assert_eq!(10, processed.len());
    assert!(
        expected_messages
            .iter()
            .zip(&processed)
            .all(|(a, b)| Arc::ptr_eq(a, b))
    );
    assert_eq!(10, receiver.get_acknowledge_count());
    let flushes = bus.flushes.lock().unwrap();
    assert_eq!(11, flushes.len());
    assert_eq!(Some(10), flushes.iter().position(|flush| *flush));
}

/// Throws "Flush dispatch failed." after a flush dispatch.
struct ThrowAfterFlush;

impl MiddlewareInterface for ThrowAfterFlush {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let envelope = stack.next().handle(envelope, stack)?;

        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some() {
            return Err(thrown("RuntimeException", "Flush dispatch failed."));
        }

        Ok(envelope)
    }
}

#[test]
fn testFlushFailureRejectsAlreadyAckedBatchMessageOnce() {
    let expected_messages = [dummy_message("Hey")];

    let receiver = DummyReceiver::of(vec![
        vec![Envelope::new(Arc::clone(&expected_messages[0]), Vec::new())],
        vec![],
        vec![],
    ])
    .shared();

    let handler = DummyBatch::new(2, Some(1));

    let middleware_clock = mock_clock();
    let middleware: Middleware = Arc::new(HandleMessageMiddleware::new(
        locator(vec![handler.descriptor()]),
        false,
        Some(middleware_clock as Arc<dyn ClockInterface>),
    ));

    let bus = bus_of(vec![Arc::new(ThrowAfterFlush), middleware]);
    let clock = mock_clock();

    let dispatcher = dispatcher();
    let sleeper = Arc::clone(&clock);
    on_running(&dispatcher, move |i, event| {
        if 1 == i {
            sleeper.sleep(30).unwrap();
        } else {
            event.get_worker().stop();
        }
    });

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &clock);
    worker.run(&RunOptions::default()).unwrap();

    let processed = handler.processed();
    assert_eq!(1, processed.len());
    assert!(Arc::ptr_eq(&expected_messages[0], &processed[0]));
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
}

#[test]
fn testBatchAckDoesNotHideTheFailureOfAnotherHandler() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")], vec![envelope("Bob")]]).shared();

    let bus = bus_of(vec![handle_middleware(vec![
        create_synchronous_batch_handler(
            2,
            |jobs| {
                for (message, ack) in jobs {
                    ack.ack(Value::Object(Arc::clone(message)))?;
                }
                Ok(())
            },
            PhpArray::new(),
        ),
        HandlerDescriptor::closure(
            |arguments| {
                if "Bob" == text_arg(arguments) {
                    return Err(thrown("RuntimeException", "Handler failed."));
                }
                Ok(Value::Null)
            },
            PhpArray::new(),
        ),
    ])]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(2));

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(
        vec!["Hey", "Bob"],
        receiver
            .get_rejected_envelopes()
            .iter()
            .map(|e| text_of(e.get_message()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testMultipleBatchHandlersAcknowledgeTheMessageOnce() {
    for (case, first_size, second_size, first_fails, second_fails) in [
        ("both synchronous", 1, 1, false, false),
        ("first synchronous", 1, 2, false, false),
        ("second synchronous", 2, 1, false, false),
        ("both deferred", 2, 3, false, false),
        ("first deferred fails", 2, 1, true, false),
        ("second deferred fails", 1, 2, false, true),
        ("both synchronous fail", 1, 1, true, true),
        ("first synchronous fails", 1, 1, true, false),
        ("second synchronous fails", 1, 1, false, true),
        ("first fails before second is flushed", 1, 2, true, false),
        ("second fails before first is flushed", 2, 1, false, true),
        ("both fail with first synchronous", 1, 2, true, true),
        ("both fail with second synchronous", 2, 1, true, true),
        ("first fails", 2, 3, true, false),
        ("second fails", 2, 3, false, true),
        ("both fail", 2, 3, true, true),
    ] {
        let first = Coordinated::new(first_size, first_fails);
        let second = Coordinated::new(second_size, second_fails);
        let receiver = DummyReceiver::of(vec![vec![envelope("Hey")]]).shared();
        let bus = bus_of(vec![handle_middleware(vec![
            first.descriptor(alias("first")),
            second.descriptor(alias("second")),
        ])]);
        let dispatcher = dispatcher();
        let handled: Arc<Mutex<Vec<Envelope>>> = Arc::default();
        let failed = failures_listener(&dispatcher);
        let while_pending: Arc<Mutex<Option<(usize, usize)>>> = Arc::default();
        let seen = Arc::clone(&handled);
        listen(
            &dispatcher,
            WorkerMessageHandledEvent::CLASS,
            move |event: &mut WorkerMessageHandledEvent| {
                seen.lock().unwrap().push(event.get_envelope().clone());
            },
        );
        let (pending, checked) = (Arc::clone(&while_pending), Arc::clone(&receiver));
        listen(
            &dispatcher,
            WorkerRunningEvent::CLASS,
            move |event: &mut WorkerRunningEvent| {
                *pending.lock().unwrap() =
                    Some((checked.get_acknowledge_count(), checked.get_reject_count()));
                event.get_worker().stop();
            },
        );

        worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
            .run(&RunOptions::default())
            .unwrap();

        let fails = first_fails || second_fails;
        assert_eq!(
            usize::from(!fails),
            receiver.get_acknowledge_count(),
            "{case}"
        );
        assert_eq!(usize::from(fails), receiver.get_reject_count(), "{case}");
        let handled = handled.lock().unwrap();
        let failed = failed.lock().unwrap();
        assert_eq!(usize::from(!fails), handled.len(), "{case}");
        assert_eq!(usize::from(fails), failed.len(), "{case}");
        assert_eq!(1, first.calls(), "{case}");
        assert_eq!(1, second.calls(), "{case}");
        let dispatch_fails = (first_fails && 1 == first_size) || (second_fails && 1 == second_size);
        if !dispatch_fails && (first_size > 1 || second_size > 1) {
            assert_eq!(Some((0, 0)), *while_pending.lock().unwrap(), "{case}");
        }
        let envelope = if fails {
            let e = &failed[0].1;
            assert!(downcast::<HandlerFailedException>(e).is_some(), "{case}");
            assert_eq!(
                usize::from(first_fails) + usize::from(second_fails),
                wrapped_messages(e).len(),
                "{case}"
            );
            failed_envelope(e)
        } else {
            handled[0].clone()
        };
        let names = handler_names(&envelope);
        let first_name = first.descriptor(alias("first")).get_name();
        let second_name = second.descriptor(alias("second")).get_name();
        assert_eq!(!first_fails, names.contains(&first_name), "{case}");
        assert_eq!(!second_fails, names.contains(&second_name), "{case}");
        assert_eq!(
            2 - usize::from(first_fails) - usize::from(second_fails),
            names.len(),
            "{case}"
        );
        assert_eq!(
            vec![Value::from("Hey"); names.len()],
            results(&envelope),
            "{case}"
        );
    }
}

#[test]
fn testDifferentBatchSizesDoNotAcknowledgeMessagesBeforeAllHandlersFinish() {
    let first = Coordinated::new(2, false);
    let second = Coordinated::new(3, false);
    let receiver = DummyReceiver::of(vec![vec![
        envelope("One"),
        envelope("Two"),
        envelope("Three"),
    ]])
    .shared();
    let bus = bus_of(vec![handle_middleware(vec![
        first.descriptor(alias("first")),
        second.descriptor(alias("second")),
    ])]);
    let counts: Arc<Mutex<Vec<usize>>> = Arc::default();
    let dispatcher = dispatcher();
    let (seen, checked) = (Arc::clone(&counts), Arc::clone(&receiver));
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            let mut counts = seen.lock().unwrap();
            counts.push(checked.get_acknowledge_count());
            if 3 == counts.len() {
                event.get_worker().stop();
            }
        },
    );

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(vec![0, 0, 2], *counts.lock().unwrap());
    assert_eq!(3, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
    assert_eq!(3, first.calls());
    assert_eq!(3, second.calls());
    for envelope in receiver.get_acknowledged_envelopes() {
        assert_eq!(2, envelope.all_of(HandledStamp::CLASS).len());
    }
}

#[test]
fn testRetrySkipsTheBatchHandlerThatAlreadySucceeded() {
    let first = Coordinated::new(2, true);
    let second = Coordinated::new(2, false);
    let ordinary_calls = Arc::new(AtomicUsize::new(0));
    let ordinary = Arc::clone(&ordinary_calls);
    let middleware = handle_middleware(vec![
        first.descriptor(alias("first")),
        second.descriptor(alias("second")),
        HandlerDescriptor::closure(
            move |_| {
                ordinary.fetch_add(1, Ordering::SeqCst);
                Ok(Value::Null)
            },
            PhpArray::new(),
        ),
    ]);
    let bus = bus_of(vec![middleware]);
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")]]).shared();
    let dispatcher = dispatcher();
    stop_on_running(&dispatcher);

    worker_with(
        listed(&[&receiver]),
        Arc::clone(&bus),
        &dispatcher,
        &mock_clock(),
    )
    .run(&RunOptions::default())
    .unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
    first.fails.store(false, Ordering::SeqCst);
    let retry = receiver.get_rejected_envelopes()[0]
        .without_all(AckStamp::CLASS)
        .without_all(NoAutoAckStamp::CLASS);
    let receiver = DummyReceiver::of(vec![vec![retry]]).shared();

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
    assert_eq!(2, first.calls());
    assert_eq!(1, second.calls());
    assert_eq!(1, ordinary_calls.load(Ordering::SeqCst));
}

#[test]
fn testBatchHandlersFlushedDuringAFailedDispatchRunAgainOnRetry() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")], vec![envelope("Bob")]]).shared();
    let bus = bus_of(vec![handle_middleware(vec![
        create_synchronous_batch_handler(2, ack_with_text, alias("first")),
        create_synchronous_batch_handler(2, ack_with_text, alias("second")),
        HandlerDescriptor::closure(
            |arguments| {
                if "Bob" == text_arg(arguments) {
                    return Err(thrown("RuntimeException", "Handler failed."));
                }
                Ok(Value::from("handler result"))
            },
            alias("handler"),
        ),
    ])]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(2));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    let failures = failures.lock().unwrap();
    // $failures[$message] = $e: one entry per message, in first-failure order
    let mut keyed: Vec<(String, Throwable)> = Vec::new();
    for (envelope, e) in failures.iter() {
        let key = text_of(envelope.get_message());
        match keyed.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = Arc::clone(e),
            None => keyed.push((key, Arc::clone(e))),
        }
    }
    assert_eq!(
        vec!["Hey", "Bob"],
        keyed.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(2, wrapped_messages(&keyed[0].1).len());
    assert_eq!(
        strings(&["handler result"]),
        results(&failed_envelope(&keyed[0].1))
    );
}

#[test]
fn testEveryPendingBatchHandlerIsFlushed() {
    let first = Coordinated::new(2, false);
    let second = Coordinated::new(3, false);
    let one = DummyReceiver::of(vec![vec![envelope("One")]]).shared();
    let two = DummyReceiver::of(vec![vec![envelope("Two")]]).shared();
    let mut first_options = alias("first");
    first_options.insert("from_transport", Value::from("one"));
    let bus = bus_of(vec![handle_middleware(vec![
        first.descriptor(first_options),
        second.descriptor(alias("second")),
    ])]);
    let dispatcher = dispatcher();
    on_running(&dispatcher, |runs, event| {
        if 2 == runs {
            event.get_worker().stop();
        }
    });

    worker_with(
        named(&[("one", &one), ("two", &two)]),
        bus,
        &dispatcher,
        &mock_clock(),
    )
    .run(&RunOptions::default())
    .unwrap();

    assert_eq!(1, one.get_acknowledge_count());
    assert_eq!(
        strings(&["One", "One"]),
        results(&one.get_acknowledged_envelopes()[0])
    );
    assert_eq!(1, two.get_acknowledge_count());
    assert_eq!(
        strings(&["Two"]),
        results(&two.get_acknowledged_envelopes()[0])
    );
}

/// Throws "Failure after the handlers." once.
#[derive(Default)]
struct FailOnce {
    failed: std::sync::atomic::AtomicBool,
}

impl MiddlewareInterface for FailOnce {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if !self.failed.swap(true, Ordering::SeqCst) {
            return Err(thrown("RuntimeException", "Failure after the handlers."));
        }

        stack.next().handle(envelope, stack)
    }
}

#[test]
fn testBatchHandlerCannotAcknowledgeAMessageWhoseDispatchFailed() {
    let batch_handler = Coordinated::new(2, false);
    let bus = bus_of(vec![
        handle_middleware(vec![batch_handler.descriptor(alias("batch"))]),
        Arc::new(FailOnce::default()),
    ]);
    let receiver = DummyReceiver::of(vec![vec![envelope("One"), envelope("Two")]]).shared();
    let dispatcher = dispatcher();
    on_running(&dispatcher, |runs, event| {
        if 2 == runs {
            event.get_worker().stop();
        }
    });

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(1, receiver.get_reject_count());
    assert_eq!(
        "One",
        text_of(receiver.get_rejected_envelopes()[0].get_message())
    );
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(
        "Two",
        text_of(receiver.get_acknowledged_envelopes()[0].get_message())
    );
}

/// A receiver that gives its envelopes once and keeps nothing.
struct OnceReceiver(Mutex<Vec<Envelope>>);

impl ReceiverInterface for OnceReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(std::mem::take(&mut *self.0.lock().unwrap()))
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

#[test]
fn testWorkerReleasesTheEnvelopeOfAHandledMessage() {
    let message = dummy_message("Hey");
    let handled_message = Arc::downgrade(&message);
    let receiver: Receiver = Arc::new(OnceReceiver(Mutex::new(vec![Envelope::new(
        message,
        Vec::new(),
    )])));
    let bus = bus_of(vec![handle_middleware(vec![
        HandlerDescriptor::closure(|_| Ok(Value::Null), PhpArray::new()),
        Coordinated::new(1, false).descriptor(alias("batch")),
    ])]);
    let dispatcher = dispatcher();
    stop_on_running(&dispatcher);

    worker_with(
        vec![("0".to_owned(), receiver)],
        bus,
        &dispatcher,
        &mock_clock(),
    )
    .run(&RunOptions::default())
    .unwrap();

    assert!(handled_message.upgrade().is_none());
}

#[test]
fn testBatchWithAFailedMessageIsFlushedInADispatchOfItsOwn() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")], vec![envelope("Bob")]]).shared();

    let transaction = Arc::new(TransactionMiddleware::default());

    let pending = Arc::clone(&transaction);
    let batch_handler = create_batch_handler(move |jobs| {
        for (message, ack) in jobs {
            pending.pending.lock().unwrap().push(text_of(message));
            ack.ack(Value::from("batch result"))?;
        }
        Ok(())
    });

    let bus = bus_of(vec![
        Arc::clone(&transaction) as Middleware,
        handle_middleware(vec![
            batch_handler.descriptor(PhpArray::new()),
            HandlerDescriptor::closure(
                |arguments| {
                    if "Bob" == text_arg(arguments) {
                        return Err(thrown("RuntimeException", "Handler failed."));
                    }
                    Ok(Value::Null)
                },
                PhpArray::new(),
            ),
        ]),
    ]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(2));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(vec!["Hey", "Bob"], *transaction.committed.lock().unwrap());
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!(strings(&["batch result"]), results(&failures[0].0));
}

#[test]
fn testBatchHandlerNackJoinsTheFailureOfTheMessage() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Bob")]]).shared();

    let processed: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = Arc::clone(&processed);
    let batch_handler = create_batch_handler(move |jobs| {
        for (message, ack) in jobs {
            seen.lock().unwrap().push(text_of(message));
            ack.nack(thrown("RuntimeException", "Batch failed."))?;
        }
        Ok(())
    });

    let bus = bus_of(vec![handle_middleware(vec![
        HandlerDescriptor::closure(|_| Ok(Value::Null), alias("before")),
        batch_handler.descriptor(PhpArray::new()),
        HandlerDescriptor::closure(
            |_| Err(thrown("RuntimeException", "Handler failed.")),
            PhpArray::new(),
        ),
    ])]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(vec!["Bob"], *processed.lock().unwrap());
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!(
        vec!["Handler failed.", "Batch failed."],
        wrapped_messages(&failures[0].1)
    );
    assert_eq!(
        vec!["Closure@before"],
        handler_names(&failed_envelope(&failures[0].1))
    );
}

/// The bus of `testFailedFlushJoinsTheFailureOfTheMessage`.
struct FailedFlushBus {
    batch_handler: HandlerDescriptor,
}

impl MessageBusInterface for FailedFlushBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let envelope = Envelope::wrap(message, stamps);

        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some() {
            return Err(thrown("RuntimeException", "Flush failed."));
        }

        envelope.last_of::<AckStamp>(AckStamp::CLASS).unwrap().ack(
            envelope.with_stamp(HandledStamp::new(
                Value::from("rolled back"),
                "other batch handler",
            )),
            None,
        )?;

        Err(HandlerFailedException::new(
            envelope.with_stamp(NoAutoAckStamp::new(self.batch_handler.clone())),
            vec![(
                Key::from("handler"),
                thrown("RuntimeException", "Handler failed."),
            )],
        )
        .into_throwable())
    }
}

#[test]
fn testFailedFlushJoinsTheFailureOfTheMessage() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Bob")]]).shared();

    let bus = Arc::new(FailedFlushBus {
        batch_handler: DummyBatch::new(2, Some(1)).descriptor(),
    });

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!(
        vec!["Handler failed.", "Flush failed."],
        wrapped_messages(&failures[0].1)
    );
    assert_eq!(
        Vec::<String>::new(),
        handler_names(&failed_envelope(&failures[0].1))
    );
}

/// The failures of a run by message text, as `$failures[$text] = ...`.
fn failures_by_text(failures: &Mutex<Vec<(Envelope, Throwable)>>) -> Vec<(String, Throwable)> {
    let mut by_text: Vec<(String, Throwable)> = Vec::new();
    for (envelope, e) in failures.lock().unwrap().iter() {
        let text = text_of(envelope.get_message());
        match by_text.iter_mut().find(|(t, _)| *t == text) {
            Some(entry) => entry.1 = Arc::clone(e),
            None => by_text.push((text, Arc::clone(e))),
        }
    }
    by_text
}

fn failure_of<'a>(failures: &'a [(String, Throwable)], text: &str) -> &'a Throwable {
    &failures.iter().find(|(t, _)| t == text).unwrap().1
}

fn texts(failures: &[(String, Throwable)]) -> Vec<&str> {
    failures.iter().map(|(t, _)| t.as_str()).collect()
}

/// A handler that throws "Handler failed." for "Bob".
fn bob_fails() -> HandlerDescriptor {
    HandlerDescriptor::closure(
        |arguments| {
            if "Bob" == text_arg(arguments) {
                return Err(thrown("RuntimeException", "Handler failed."));
            }
            Ok(Value::Null)
        },
        PhpArray::new(),
    )
}

#[test]
fn testAcksOfABatchFlushedDuringAFailedDispatchBecomeFailures() {
    let receiver = DummyReceiver::of(vec![
        vec![envelope("Hey")],
        vec![envelope("Joe")],
        vec![envelope("Bob")],
    ])
    .shared();

    let transaction = Arc::new(TransactionMiddleware::default());

    let pending = Arc::clone(&transaction);
    let batch_handler = create_synchronous_batch_handler(
        3,
        move |jobs| {
            for (message, ack) in jobs {
                pending.pending.lock().unwrap().push(text_of(message));

                if "Joe" == text_of(message) {
                    ack.nack(thrown("RuntimeException", "Batch failed."))?;
                } else {
                    ack.ack(Value::from("batch result"))?;
                }
            }
            Ok(())
        },
        PhpArray::new(),
    );

    let bus = bus_of(vec![
        Arc::clone(&transaction) as Middleware,
        handle_middleware(vec![batch_handler, bob_fails()]),
    ]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(3));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert!(transaction.committed.lock().unwrap().is_empty());
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(3, receiver.get_reject_count());
    let failures = failures_by_text(&failures);
    assert_eq!(vec!["Hey", "Joe", "Bob"], texts(&failures));

    let hey = failure_of(&failures, "Hey");
    assert!(failed_envelope(hey).all_of(HandledStamp::CLASS).is_empty());
    assert!(
        hey.message().to_string().contains(
            "was flushed during the dispatch of another message, and that dispatch failed."
        )
    );
    assert_eq!(
        vec!["Batch failed."],
        wrapped_messages(failure_of(&failures, "Joe"))
    );
}

const SECOND_HANDLER_DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Tests\\SecondHandlerDummyMessage";

/// Throws "Flush dispatch failed." after the flush of a
/// `SecondHandlerDummyMessage`.
struct ThrowAfterSecondFlush;

impl MiddlewareInterface for ThrowAfterSecondFlush {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let envelope = stack.next().handle(envelope, stack)?;

        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some()
            && envelope.get_message().class() == SECOND_HANDLER_DUMMY_MESSAGE
        {
            return Err(thrown("RuntimeException", "Flush dispatch failed."));
        }

        Ok(envelope)
    }
}

#[test]
fn testAcksSentDuringAFailedFlushBecomeFailures() {
    let second_message = fixture_message(
        SECOND_HANDLER_DUMMY_MESSAGE,
        &[],
        &[crate::support::DUMMY_MESSAGE_INTERFACE],
        "Ho",
    );
    let receiver = DummyReceiver::of(vec![
        vec![envelope("Hey")],
        vec![Envelope::new(second_message, Vec::new())],
    ])
    .shared();

    let second = DummyBatch::named(
        "Symfony\\Component\\Messenger\\Tests\\SecondDummyBatchHandler",
        5,
        Some(1),
    );
    let locator = Arc::new(HandlersLocator::new(vec![
        (
            DUMMY_MESSAGE.to_owned(),
            vec![DummyBatch::new(2, Some(1)).descriptor()],
        ),
        (
            SECOND_HANDLER_DUMMY_MESSAGE.to_owned(),
            vec![second.descriptor()],
        ),
    ]));
    let bus = bus_of(vec![
        Arc::new(ThrowAfterSecondFlush),
        Arc::new(HandleMessageMiddleware::new(locator, false, None)),
    ]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(2));

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(
        vec!["Ho"],
        receiver
            .get_rejected_envelopes()
            .iter()
            .map(|e| text_of(e.get_message()))
            .collect::<Vec<_>>()
    );
}

/// Throws "Flush dispatch failed." after the first flush dispatch only.
#[derive(Default)]
struct ThrowAfterFirstFlush {
    thrown: std::sync::atomic::AtomicBool,
}

impl MiddlewareInterface for ThrowAfterFirstFlush {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let envelope = stack.next().handle(envelope, stack)?;

        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some()
            && !self.thrown.swap(true, Ordering::SeqCst)
        {
            return Err(thrown("RuntimeException", "Flush dispatch failed."));
        }

        Ok(envelope)
    }
}

#[test]
fn testBatchFlushedForAFailedMessageRunsAgainWhenTheFlushFails() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")], vec![envelope("Bob")]]).shared();

    let batch_handler = create_batch_handler(|jobs| {
        for (_, ack) in jobs {
            ack.ack(Value::from("batch result"))?;
        }
        Ok(())
    });

    let bus = bus_of(vec![
        Arc::new(ThrowAfterFirstFlush::default()),
        handle_middleware(vec![batch_handler.descriptor(PhpArray::new()), bob_fails()]),
    ]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(2));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    let failures = failures_by_text(&failures);
    assert_eq!(vec!["Hey", "Bob"], texts(&failures));
    let bob = failure_of(&failures, "Bob");
    assert_eq!(
        vec!["Handler failed.", "Flush dispatch failed."],
        wrapped_messages(bob)
    );
    assert!(failed_envelope(bob).all_of(HandledStamp::CLASS).is_empty());
}

#[test]
fn testBatchHandlerThatFailsToFlushRunsAgainOnRetry() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")]]).shared();

    let batch_handler = create_batch_handler(|_| Err(thrown("RuntimeException", "Batch failed.")));

    let bus = bus_of(vec![handle_middleware(vec![
        batch_handler.descriptor(PhpArray::new()),
        HandlerDescriptor::closure(|_| Ok(Value::from("handler result")), alias("handler")),
    ])]);

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!(vec!["Batch failed."], wrapped_messages(&failures[0].1));
    assert_eq!(
        strings(&["handler result"]),
        results(&failed_envelope(&failures[0].1))
    );
}

/// The bus of the failed-flush tests: a flush dispatch fails; another
/// dispatch returns the stamps of a batch handler that waits.
struct FlushFailsBus {
    batch_handler: HandlerDescriptor,
    wrapped: bool,
}

impl MessageBusInterface for FlushFailsBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let envelope = Envelope::wrap(message, stamps);

        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some() {
            let e = thrown("RuntimeException", "Flush failed.");
            if !self.wrapped {
                return Err(e);
            }
            return Err(HandlerFailedException::new(
                envelope,
                vec![(Key::from(self.batch_handler.get_name()), e)],
            )
            .into_throwable());
        }

        let mut envelope = envelope;
        if self.wrapped {
            envelope =
                envelope.with_stamp(HandledStamp::new(Value::from("handler result"), "handler"));
        }
        Ok(envelope
            .with_stamp(NoAutoAckStamp::new(self.batch_handler.clone()))
            .with_stamp(HandledStamp::from_descriptor(
                &self.batch_handler,
                Value::from(1),
            )))
    }
}

#[test]
fn testFailedFlushDropsTheHandledStampOfTheBatchHandlersThatFailed() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")]]).shared();

    let bus = Arc::new(FlushFailsBus {
        batch_handler: DummyBatch::new(2, Some(1)).descriptor(),
        wrapped: true,
    });

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));
    let failures = failures_listener(&dispatcher);

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(1, receiver.get_reject_count());
    let failures = failures.lock().unwrap();
    assert_eq!(1, failures.len());
    assert_eq!(vec!["Flush failed."], wrapped_messages(&failures[0].1));
    assert_eq!(
        vec!["handler"],
        handler_names(&failed_envelope(&failures[0].1))
    );
    assert_eq!(
        vec!["handler"],
        handler_names(&receiver.get_rejected_envelopes()[0])
    );
}

#[test]
fn testFailedFlushRejectsTheMessageWhenNoBatchHandlerReported() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")]]).shared();

    let bus = Arc::new(FlushFailsBus {
        batch_handler: DummyBatch::new(2, Some(1)).descriptor(),
        wrapped: false,
    });

    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
}

/// A `HandleMessageMiddleware` for `DummyMessage` with this clock.
fn handle_middleware_with_clock(
    descriptors: Vec<HandlerDescriptor>,
    clock: &Arc<MockClock>,
) -> Middleware {
    Arc::new(HandleMessageMiddleware::new(
        locator(descriptors),
        false,
        Some(Arc::clone(clock) as Arc<dyn ClockInterface>),
    ))
}

fn same_messages(expected: &[Object], actual: &[Object]) -> bool {
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(a, b)| Arc::ptr_eq(a, b))
}

#[test]
fn testFlushBatchOnIdle() {
    let expected_messages = [dummy_message("Hey")];

    let receiver = DummyReceiver::of(vec![
        vec![Envelope::new(Arc::clone(&expected_messages[0]), Vec::new())],
        vec![],
        vec![],
    ])
    .shared();

    let handler = DummyBatch::new(2, Some(1));

    let middleware = handle_middleware_with_clock(vec![handler.descriptor()], &mock_clock());

    let bus = bus_of(vec![middleware]);
    let clock = mock_clock();

    let dispatcher = dispatcher();
    let (checked, sleeper) = (Arc::clone(&receiver), Arc::clone(&clock));
    on_running(&dispatcher, move |i, event| {
        if 1 == i {
            assert_eq!(0, checked.get_acknowledge_count());
            sleeper.sleep(30).unwrap();
        } else if 2 == i {
            event.get_worker().stop();
            assert_eq!(1, checked.get_acknowledge_count());
        } else {
            assert_eq!(0, checked.get_acknowledge_count());
            sleeper.sleep(1).unwrap();
        }
    });

    worker_with(listed(&[&receiver]), bus, &dispatcher, &clock)
        .run(&RunOptions::default())
        .unwrap();

    assert!(same_messages(&expected_messages, &handler.processed()));
}

#[test]
fn testFlushBatchWithIdleTimeout() {
    let expected_messages = [
        dummy_message("Hey"),
        dummy_message("Bob"),
        dummy_message("Hello"),
        dummy_message("John"),
    ];

    let receiver = DummyReceiver::of(
        expected_messages
            .iter()
            .map(|m| vec![Envelope::new(Arc::clone(m), Vec::new())])
            .collect(),
    )
    .shared();

    let handler = DummyBatch::new(5, Some(3));

    let clock = mock_clock();
    let middleware = handle_middleware_with_clock(vec![handler.descriptor()], &clock);

    let bus = bus_of(vec![middleware]);

    let dispatcher = dispatcher();
    let (checked, sleeper) = (Arc::clone(&receiver), Arc::clone(&clock));
    on_running(&dispatcher, move |i, event| {
        // 6 seconds = 4 messages + 3 idle timeout - 1 sec that overlaps (last message)
        if 6 < i {
            assert_eq!(4, checked.get_acknowledge_count());
            event.get_worker().stop();
        } else {
            assert_eq!(0, checked.get_acknowledge_count());
            sleeper.sleep(1).unwrap();
        }
    });

    worker_with(listed(&[&receiver]), bus, &dispatcher, &clock)
        .run(&RunOptions::default())
        .unwrap();

    assert!(same_messages(&expected_messages, &handler.processed()));
}

#[test]
fn testFlushBatchWithoutIdleTimeout() {
    let expected_messages = [dummy_message("Hey")];

    let receiver = DummyReceiver::of(vec![
        vec![Envelope::new(Arc::clone(&expected_messages[0]), Vec::new())],
        vec![],
    ])
    .shared();

    let handler = DummyBatch::new(2, None);

    let clock = mock_clock();
    let middleware = handle_middleware_with_clock(vec![handler.descriptor()], &clock);

    let bus = bus_of(vec![middleware]);

    let dispatcher = dispatcher();
    let (checked, sleeper) = (Arc::clone(&receiver), Arc::clone(&clock));
    on_running(&dispatcher, move |i, event| {
        if 2 < i {
            event.get_worker().stop();
        }
        assert_eq!(0, checked.get_acknowledge_count());
        sleeper.sleep(1).unwrap();
    });

    worker_with(listed(&[&receiver]), bus, &dispatcher, &clock)
        .run(&RunOptions::default())
        .unwrap();

    assert_eq!(1, receiver.get_acknowledge_count());

    assert!(same_messages(&expected_messages, &handler.processed()));
}

#[test]
fn testFlushBatchOnStop() {
    let expected_messages = [dummy_message("Hey")];

    let receiver = DummyReceiver::of(vec![vec![Envelope::new(
        Arc::clone(&expected_messages[0]),
        Vec::new(),
    )]])
    .shared();

    let handler = DummyBatch::new(2, Some(1));

    let bus = bus_of(vec![handle_middleware(vec![handler.descriptor()])]);

    let dispatcher = dispatcher();
    let checked = Arc::clone(&receiver);
    on_running(&dispatcher, move |_, event| {
        event.get_worker().stop();
        assert_eq!(0, checked.get_acknowledge_count());
    });

    worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock())
        .run(&RunOptions::default())
        .unwrap();

    assert!(same_messages(&expected_messages, &handler.processed()));
}

fn second_handler_dummy_message(message: &str) -> Object {
    fixture_message(
        SECOND_HANDLER_DUMMY_MESSAGE,
        &[],
        &[crate::support::DUMMY_MESSAGE_INTERFACE],
        message,
    )
}

const SECOND_DUMMY_BATCH_HANDLER: &str =
    "Symfony\\Component\\Messenger\\Tests\\SecondDummyBatchHandler";

#[test]
fn testFlushMultipleBatchOnStop() {
    let expected_messages = [dummy_message("Hey")];

    let second_handler_expected_messages = [second_handler_dummy_message("Ho")];

    let receiver = DummyReceiver::of(vec![vec![Envelope::new(
        Arc::clone(&expected_messages[0]),
        Vec::new(),
    )]])
    .shared();

    let second_handler_receiver = DummyReceiver::of(vec![vec![Envelope::new(
        Arc::clone(&second_handler_expected_messages[0]),
        Vec::new(),
    )]])
    .shared();

    let handler = DummyBatch::new(2, Some(1));
    let second_handler = DummyBatch::named(SECOND_DUMMY_BATCH_HANDLER, 5, Some(1));

    let middleware: Middleware = Arc::new(HandleMessageMiddleware::new(
        Arc::new(HandlersLocator::new(vec![
            (DUMMY_MESSAGE.to_owned(), vec![handler.descriptor()]),
            (
                SECOND_HANDLER_DUMMY_MESSAGE.to_owned(),
                vec![second_handler.descriptor()],
            ),
        ])),
        false,
        None,
    ));

    let bus = bus_of(vec![middleware]);

    let dispatcher = dispatcher();
    let (first, second) = (Arc::clone(&receiver), Arc::clone(&second_handler_receiver));
    on_running(&dispatcher, move |i, event| {
        if 1 < i {
            event.get_worker().stop();
        }

        assert_eq!(0, first.get_acknowledge_count());
        assert_eq!(0, second.get_acknowledge_count());
    });

    worker_with(
        named(&[("first", &receiver), ("second", &second_handler_receiver)]),
        bus,
        &dispatcher,
        &mock_clock(),
    )
    .run(&RunOptions::default())
    .unwrap();

    assert!(same_messages(&expected_messages, &handler.processed()));
    assert!(same_messages(
        &second_handler_expected_messages,
        &second_handler.processed()
    ));
}

#[test]
fn testBatchFlushOnInactivityWhileWorkerIsBusy() {
    // `LargeBatchHandler`: `shouldFlush()` is `100 <= count($this->jobs)`,
    // and its `process()` appends to `processedMessages`.
    let processed: Arc<Mutex<Vec<Object>>> = Arc::default();
    let appended = Arc::clone(&processed);
    let batch_handler = Arc::new(
        BatchHandler::new(
            "Symfony\\Component\\Messenger\\Tests\\LargeBatchHandler",
            Box::new(move |jobs: &[Job]| {
                appended
                    .lock()
                    .unwrap()
                    .extend(jobs.iter().map(|(m, _)| Arc::clone(m)));
                for (job, ack) in jobs {
                    ack.ack(Value::Object(Arc::clone(job)))?;
                }
                Ok(())
            }),
        )
        .with_batch_size(100),
    );

    let middleware: Middleware = Arc::new(HandleMessageMiddleware::new(
        Arc::new(HandlersLocator::new(vec![
            (
                DUMMY_MESSAGE.to_owned(),
                vec![batch_handler.descriptor(PhpArray::new())],
            ),
            (
                SECOND_HANDLER_DUMMY_MESSAGE.to_owned(),
                vec![HandlerDescriptor::closure(
                    |_| Ok(Value::Null),
                    PhpArray::new(),
                )],
            ),
        ])),
        false,
        None,
    ));

    let bus = bus_of(vec![middleware]);
    let clock = clock_at("2024-01-01 00:00:00+00:00");

    // 1 batch message, then 34 non-batch messages keeping the worker busy.
    // The batch handler requires 100 messages to flush on its own,
    // so shouldFlush() never triggers. The worker is never idle either.
    let mut envelopes = vec![vec![envelope("batch")]];
    for i in 0..34 {
        envelopes.push(vec![Envelope::new(
            second_handler_dummy_message(&format!("regular{i}")),
            Vec::new(),
        )]);
    }
    let receiver = DummyReceiver::of(envelopes).shared();

    let flushed_at_loop: Arc<Mutex<Option<usize>>> = Arc::default();
    let dispatcher = dispatcher();
    let (sleeper, flushed, seen) = (
        Arc::clone(&clock),
        Arc::clone(&flushed_at_loop),
        Arc::clone(&processed),
    );
    on_running(&dispatcher, move |loop_count, event| {
        sleeper.sleep(1).unwrap();

        if !seen.lock().unwrap().is_empty() {
            flushed.lock().unwrap().get_or_insert(loop_count);
        }

        if 43 <= loop_count {
            event.get_worker().stop();
        }
    });

    worker_with(named(&[("transport", &receiver)]), bus, &dispatcher, &clock)
        .run(&RunOptions::default())
        .unwrap();

    // The batch message was received at t=0, then only non-batch messages arrived.
    // After 30s of batch inactivity, the worker should force-flush.
    let flushed_at_loop = flushed_at_loop
        .lock()
        .unwrap()
        .expect("Batch should have been flushed after inactivity timeout");
    assert!(30 <= flushed_at_loop);
    assert!(flushed_at_loop <= 33);
    assert_eq!(
        vec!["batch"],
        processed
            .lock()
            .unwrap()
            .iter()
            .map(text_of)
            .collect::<Vec<_>>()
    );
}

/// `DummyKeepaliveReceiver`.
fn keepalive_receiver(deliveries: Vec<Vec<Envelope>>) -> Arc<DummyReceiver> {
    DummyReceiver::of(deliveries)
        .with_keepalive(Keepalive::Record)
        .shared()
}

/// `$receiver->keepaliveEnvelopes`, then `= []`.
fn take_keepalives(receiver: &DummyReceiver) -> Vec<Envelope> {
    std::mem::take(&mut *receiver.keepalive_envelopes.lock().unwrap())
}

fn keepalives_of(receiver: &DummyReceiver) -> Vec<Envelope> {
    receiver.keepalive_envelopes.lock().unwrap().clone()
}

/// `createBatchHandler()` with a `process()` that acks each job.
fn acking_batch_handler() -> Arc<BatchHandler> {
    create_batch_handler(|jobs| {
        for (_, ack) in jobs {
            ack.ack(Value::Null)?;
        }
        Ok(())
    })
}

/// A listener that calls `keepalive(2)` on each run, records the
/// keepalives and stops after two runs.
fn record_keepalives(
    dispatcher: &EventDispatcher,
    receiver: &Arc<DummyReceiver>,
) -> Arc<Mutex<Vec<Vec<Envelope>>>> {
    let keepalives: Arc<Mutex<Vec<Vec<Envelope>>>> = Arc::default();
    let (seen, checked) = (Arc::clone(&keepalives), Arc::clone(receiver));
    listen(
        dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            event.get_worker().keepalive(Some(2)).unwrap();
            let mut keepalives = seen.lock().unwrap();
            keepalives.push(take_keepalives(&checked));

            if 2 == keepalives.len() {
                event.get_worker().stop();
            }
        },
    );
    keepalives
}

#[test]
fn testKeepaliveTracksEachDeliveryOfTheSameEnvelope() {
    let envelope = envelope("Hey");
    let receiver = keepalive_receiver(vec![vec![envelope.clone(), envelope.clone()]]);
    let handler = acking_batch_handler();
    let bus = bus_of(vec![handle_middleware(vec![
        handler.descriptor(PhpArray::new()),
    ])]);
    let dispatcher = dispatcher();
    let keepalives = record_keepalives(&dispatcher, &receiver);

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    worker.run(&RunOptions::default()).unwrap();
    worker.keepalive(Some(2)).unwrap();

    let keepalives = keepalives.lock().unwrap();
    assert_eq!(2, keepalives.len());
    for delivered in keepalives.iter() {
        assert!(same_envelopes(
            &[envelope.clone(), envelope.clone()],
            delivered
        ));
    }
    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(2, receiver.get_acknowledge_count());
}

/// Returns a new `DummyMessage('Changed')` envelope.
struct ReplaceMessage(Vec<Stamp>);

impl MiddlewareInterface for ReplaceMessage {
    fn handle(&self, _envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Ok(Envelope::new(dummy_message("Changed"), self.0.clone()))
    }
}

#[test]
fn testKeepaliveIsRemovedWhenMiddlewareReplacesTheMessage() {
    let receiver = keepalive_receiver(vec![vec![envelope("Hey")]]);
    let bus = bus_of(vec![Arc::new(ReplaceMessage(Vec::new()))]);
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    worker.run(&RunOptions::default()).unwrap();
    worker.keepalive(Some(2)).unwrap();

    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(
        "Changed",
        text_of(receiver.get_acknowledged_envelopes()[0].get_message())
    );
}

/// Throws `RejectRedeliveredMessageException` on its second call.
#[derive(Default)]
struct RejectSecondCall {
    calls: AtomicUsize,
}

impl MiddlewareInterface for RejectSecondCall {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if 2 == self.calls.fetch_add(1, Ordering::SeqCst) + 1 {
            return Err(MessengerException::new(
                ExceptionClass::RejectRedeliveredMessage,
                "Redelivered.",
            )
            .into());
        }

        stack.next().handle(envelope, stack)
    }
}

#[test]
fn testRejectingRedeliveryKeepsAnotherDeliveryOfTheSameMessageAlive() {
    let envelope = envelope("Hey");
    let receiver = keepalive_receiver(vec![vec![envelope.clone(), envelope.clone()]]);
    let handler = acking_batch_handler();
    let bus = bus_of(vec![
        Arc::new(RejectSecondCall::default()),
        handle_middleware(vec![handler.descriptor(PhpArray::new())]),
    ]);
    let dispatcher = dispatcher();
    let keepalives = record_keepalives(&dispatcher, &receiver);

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    worker.run(&RunOptions::default()).unwrap();
    worker.keepalive(Some(2)).unwrap();

    let keepalives = keepalives.lock().unwrap();
    assert_eq!(2, keepalives.len());
    assert!(same_envelopes(
        &[envelope.clone(), envelope.clone()],
        &keepalives[0]
    ));
    assert!(same_envelopes(
        std::slice::from_ref(&envelope),
        &keepalives[1]
    ));
    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
}

/// Throws "Flush failed." on a flush; otherwise returns a new
/// `DummyMessage('Changed')` envelope with a `NoAutoAckStamp`.
struct ReplaceThenFailFlush(HandlerDescriptor);

impl MiddlewareInterface for ReplaceThenFailFlush {
    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(FlushBatchHandlersStamp::CLASS).is_some() {
            return Err(thrown("RuntimeException", "Flush failed."));
        }

        Ok(Envelope::new(dummy_message("Changed"), Vec::new())
            .with_stamp(NoAutoAckStamp::new(self.0.clone())))
    }
}

#[test]
fn testKeepaliveIsRemovedAfterFailedFlushWithoutAckStamp() {
    let receiver = keepalive_receiver(vec![vec![envelope("Hey")]]);
    let bus = bus_of(vec![Arc::new(ReplaceThenFailFlush(
        DummyBatch::new(2, Some(1)).descriptor(),
    ))]);
    let dispatcher = dispatcher();
    subscribe(&dispatcher, message_limit(1));

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    worker.run(&RunOptions::default()).unwrap();
    worker.keepalive(Some(2)).unwrap();

    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(1, receiver.get_reject_count());
    assert_eq!(
        "Changed",
        text_of(receiver.get_rejected_envelopes()[0].get_message())
    );
}

/// `&$worker` for the closures that call `$worker->keepalive(2)`, as the
/// `SIGALRM` handler does: an alarm is a call at the point where the
/// signal lands.
#[derive(Clone, Default)]
struct WorkerSlot(Arc<Mutex<Option<Worker>>>);

impl WorkerSlot {
    fn set(&self, worker: &Worker) {
        *self.0.lock().unwrap() = Some(worker.clone());
    }

    /// The alarm: `$worker->keepalive(2)`.
    fn alarm(&self) {
        let worker = self.0.lock().unwrap().clone();
        if let Some(worker) = worker {
            worker.keepalive(Some(2)).unwrap();
        }
    }

    /// Drops the worker (it holds the bus that holds this slot).
    fn clear(&self) {
        self.0.lock().unwrap().take();
    }
}

/// `DummyBatchHandler($delay)` with a delay that the alarm lands in.
fn delayed_batch(alarm: &WorkerSlot) -> Arc<BatchHandler> {
    let alarm = alarm.clone();
    Arc::new(
        BatchHandler::new(
            DUMMY_BATCH_HANDLER,
            Box::new(move |jobs: &[Job]| {
                alarm.alarm();
                for (job, ack) in jobs {
                    ack.ack(Value::Object(Arc::clone(job)))?;
                }
                Ok(())
            }),
        )
        .with_batch_size(2),
    )
}

/// `createStoppingDispatcher($afterRunningEvents)`.
fn create_stopping_dispatcher(after_running_events: usize) -> Arc<EventDispatcher> {
    let dispatcher = dispatcher();
    on_running(&dispatcher, move |i, event| {
        if after_running_events <= i {
            event.get_worker().stop();
        }
    });
    dispatcher
}

#[test]
fn testKeepalive() {
    let expected_envelopes = [envelope("Hey"), envelope("Bob")];

    let receiver = keepalive_receiver(vec![
        vec![expected_envelopes[0].clone()],
        vec![expected_envelopes[1].clone()],
    ]);

    // `DummyBatchHandler(3)`: the 2 second alarm lands in its 3 second delay.
    let slot = WorkerSlot::default();
    let handler = Arc::new(
        BatchHandler::new(
            DUMMY_BATCH_HANDLER,
            Box::new({
                let alarm = slot.clone();
                move |jobs: &[Job]| {
                    alarm.alarm();
                    for (job, ack) in jobs {
                        ack.ack(Value::Object(Arc::clone(job)))?;
                    }
                    Ok(())
                }
            }),
        )
        .with_batch_size(2),
    );

    let bus = bus_of(vec![handle_middleware(vec![
        handler.descriptor(PhpArray::new()),
    ])]);

    let dispatcher = dispatcher();
    let checked = Arc::clone(&receiver);
    on_running(&dispatcher, move |i, event| {
        if 1 < i {
            event.get_worker().stop();
            assert_eq!(2, checked.get_acknowledge_count());
        } else {
            assert_eq!(0, checked.get_acknowledge_count());
        }
    });

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    slot.set(&worker);
    worker.run(&RunOptions::default()).unwrap();
    slot.clear();

    let keepalives = keepalives_of(&receiver);
    assert_eq!(2, keepalives.len());
    assert!(same_envelopes(&expected_envelopes, &keepalives));

    take_keepalives(&receiver);
    worker.keepalive(Some(2)).unwrap();

    assert_eq!(0, keepalives_of(&receiver).len());
}

#[test]
fn testKeepaliveIsSentForTheFetchedMessagesThatWaitForTheirTurn() {
    let first = envelope("Hey");
    let second = envelope("Bob");
    let receiver = keepalive_receiver(vec![vec![first.clone(), second.clone()]]);

    let keepalives: Arc<Mutex<Vec<Vec<Envelope>>>> = Arc::default();
    let slot = WorkerSlot::default();
    let (alarm, seen, checked) = (slot.clone(), Arc::clone(&keepalives), Arc::clone(&receiver));
    let handler = HandlerDescriptor::closure(
        move |_| {
            alarm.alarm();
            seen.lock().unwrap().push(take_keepalives(&checked));
            Ok(Value::Null)
        },
        PhpArray::new(),
    );
    let bus = bus_of(vec![handle_middleware(vec![handler])]);
    let dispatcher = dispatcher();
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() {
                event.get_worker().stop();
            }
        },
    );

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    slot.set(&worker);
    worker
        .run(&RunOptions {
            fetch_size: Some(2),
            ..RunOptions::default()
        })
        .unwrap();
    slot.clear();
    worker.keepalive(Some(2)).unwrap();

    let keepalives = keepalives.lock().unwrap();
    assert_eq!(2, keepalives.len());
    assert!(same_envelopes(&[first, second.clone()], &keepalives[0]));
    assert!(same_envelopes(&[second], &keepalives[1]));
    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(2, receiver.get_acknowledge_count());
}

fn noop_bus() -> Arc<dyn MessageBusInterface> {
    bus_of(vec![handle_middleware(vec![HandlerDescriptor::closure(
        |_| Ok(Value::Null),
        PhpArray::new(),
    )])])
}

#[test]
fn testKeepaliveIsNotSentForTheFetchedMessagesThatAStoppedWorkerLeaves() {
    let receiver = keepalive_receiver(vec![vec![envelope("Hey"), envelope("Bob")]]);
    let dispatcher = dispatcher();
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        |event: &mut WorkerRunningEvent| {
            event.get_worker().stop();
        },
    );

    let worker = worker_with(listed(&[&receiver]), noop_bus(), &dispatcher, &mock_clock());
    worker
        .run(&RunOptions {
            fetch_size: Some(2),
            ..RunOptions::default()
        })
        .unwrap();
    worker.keepalive(Some(2)).unwrap();

    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(1, receiver.get_acknowledge_count());
}

#[test]
fn testKeepaliveIsNotSentForTheFetchedMessagesThatAFailedWorkerLeaves() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey"), envelope("Bob")]])
        .with_keepalive(Keepalive::Record)
        .throwing_ack()
        .shared();

    let worker = worker_with(
        listed(&[&receiver]),
        noop_bus(),
        &dispatcher(),
        &mock_clock(),
    );

    let result = worker.run(&RunOptions {
        fetch_size: Some(2),
        ..RunOptions::default()
    });
    let Err(e) = result else {
        panic!("The worker should fail when the message cannot be acknowledged.");
    };
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));

    worker.keepalive(Some(2)).unwrap();

    assert!(keepalives_of(&receiver).is_empty());
}

#[test]
fn testKeepaliveIsNotSentForAMessageThatIsNotHandled() {
    let envelopes = vec![envelope("Hey"), envelope("Bob")];
    let receiver = keepalive_receiver(vec![envelopes.clone()]);

    let bus = bus(|_| panic!("dispatch() must not be called"));

    let remaining = Arc::new(Mutex::new(envelopes));
    let dispatcher = dispatcher();
    let slot = WorkerSlot::default();
    let (alarm, left, checked) = (slot.clone(), Arc::clone(&remaining), Arc::clone(&receiver));
    listen(
        &dispatcher,
        WorkerMessageReceivedEvent::CLASS,
        move |event: &mut WorkerMessageReceivedEvent| {
            event.should_handle(Some(false));

            alarm.alarm();
            let mut left = left.lock().unwrap();
            assert!(same_envelopes(&left, &keepalives_of(&checked)));
            assert!(crate::support::same_envelope(
                &left[0],
                event.get_envelope()
            ));
            left.remove(0);
            take_keepalives(&checked);
        },
    );
    let runs = AtomicUsize::new(0);
    let (left, checked) = (Arc::clone(&remaining), Arc::clone(&receiver));
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            event.get_worker().keepalive(Some(2)).unwrap();
            assert!(same_envelopes(
                &left.lock().unwrap(),
                &keepalives_of(&checked)
            ));
            take_keepalives(&checked);

            if 2 == runs.fetch_add(1, Ordering::SeqCst) + 1 {
                event.get_worker().stop();
            }
        },
    );

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    slot.set(&worker);
    worker.run(&RunOptions::default()).unwrap();
    slot.clear();

    worker.keepalive(Some(2)).unwrap();

    assert!(keepalives_of(&receiver).is_empty());
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

/// `ThrowingKeepaliveReceiver`.
fn throwing_keepalive_receiver(deliveries: Vec<Vec<Envelope>>) -> Arc<DummyReceiver> {
    DummyReceiver::of(deliveries)
        .with_keepalive(Keepalive::Throw)
        .shared()
}

#[test]
fn testAFailingKeepaliveDoesNotStopTheWorker() {
    let receiver = throwing_keepalive_receiver(vec![vec![envelope("Hey")], vec![envelope("Bob")]]);
    // the alarm lands while the worker polls, with the first message still held by the batch
    let slot = WorkerSlot::default();
    let alarm = slot.clone();
    receiver.on_get(move || alarm.alarm());

    let logger = Arc::new(RecordingLogger::default());

    let bus = bus_of(vec![handle_middleware(vec![
        DummyBatch::new(2, Some(1)).descriptor(),
    ])]);
    let worker = Worker::new(
        listed(&[&receiver]),
        bus,
        WorkerOptions {
            event_dispatcher: as_dispatcher(&create_stopping_dispatcher(2)),
            logger: Some(Arc::clone(&logger) as Arc<dyn LoggerInterface>),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );

    slot.set(&worker);
    worker.run(&RunOptions::default()).unwrap();
    slot.clear();

    let warnings = logger.at(LogLevel::Warning);
    assert_ne!(0, warnings.len());
    assert!(
        warnings
            .iter()
            .all(|(message, _)| message == "Keepalive request failed: {error}")
    );
    assert_eq!(2, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

#[test]
fn testAFailingKeepaliveIsNotChargedToTheMessageBeingHandled() {
    let receiver = throwing_keepalive_receiver(vec![vec![envelope("Hey")]]);

    let slot = WorkerSlot::default();
    let alarm = slot.clone();
    let bus = bus_of(vec![handle_middleware(vec![HandlerDescriptor::closure(
        move |_| {
            // the alarm lands in the middle of the handler, which is what keepalive is for
            alarm.alarm();
            Ok(Value::Null)
        },
        PhpArray::new(),
    )])]);

    let dispatcher = create_stopping_dispatcher(1);
    let failures: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = Arc::clone(&failures);
    listen(
        &dispatcher,
        WorkerMessageFailedEvent::CLASS,
        move |event: &mut WorkerMessageFailedEvent| {
            seen.lock()
                .unwrap()
                .push(event.get_throwable().message().to_string());
        },
    );

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());

    slot.set(&worker);
    worker.run(&RunOptions::default()).unwrap();
    slot.clear();

    assert!(failures.lock().unwrap().is_empty());
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

#[test]
fn testAFailingKeepaliveIsNotChargedToTheBatchBeingFlushed() {
    let receiver = throwing_keepalive_receiver(vec![vec![envelope("Hey")], vec![envelope("Bob")]]);

    // the batch takes long enough for the alarm to land inside its flush
    let slot = WorkerSlot::default();
    let bus = bus_of(vec![handle_middleware(vec![
        delayed_batch(&slot).descriptor(PhpArray::new()),
    ])]);
    let worker = worker_with(
        listed(&[&receiver]),
        bus,
        &create_stopping_dispatcher(2),
        &mock_clock(),
    );

    slot.set(&worker);
    worker.run(&RunOptions::default()).unwrap();
    slot.clear();

    assert_eq!(2, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

#[test]
fn testAFailingAckIsNotReportedAsAHandlingFailure() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hey")]])
        .throwing_ack()
        .shared();

    let handler_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&handler_calls);
    let bus = bus_of(vec![handle_middleware(vec![HandlerDescriptor::closure(
        move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        },
        PhpArray::new(),
    )])]);

    let events: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let dispatcher = create_stopping_dispatcher(1);
    let seen = Arc::clone(&events);
    listen(
        &dispatcher,
        WorkerMessageHandledEvent::CLASS,
        move |_: &mut WorkerMessageHandledEvent| {
            seen.lock().unwrap().push(WorkerMessageHandledEvent::CLASS);
        },
    );
    let seen = Arc::clone(&events);
    listen(
        &dispatcher,
        WorkerMessageFailedEvent::CLASS,
        move |_: &mut WorkerMessageFailedEvent| {
            seen.lock().unwrap().push(WorkerMessageFailedEvent::CLASS);
        },
    );

    let worker = worker_with(listed(&[&receiver]), bus, &dispatcher, &mock_clock());
    let failure = worker.run(&RunOptions::default()).err();

    let failure = failure.expect("a TransportException");
    assert!(failure.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert_eq!(
        "Could not acknowledge the message.",
        failure.message().to_string()
    );

    assert_eq!(1, handler_calls.load(Ordering::SeqCst));
    assert_eq!(
        vec![WorkerMessageHandledEvent::CLASS],
        *events.lock().unwrap()
    );
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

/// `new SendFailedMessageForRetryListener(new ServiceLocator([$name =>
/// fn () => $sender]), new ServiceLocator([$name => fn () => new
/// MultiplierRetryStrategy()]))`.
fn retry_listener(
    name: &str,
    sender: Arc<dyn SenderInterface>,
) -> SendFailedMessageForRetryListener {
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set(name, sender);
    let mut strategies: ServiceMap<dyn RetryStrategyInterface> = ServiceMap::default();
    strategies.set(
        name,
        Arc::new(MultiplierRetryStrategy::default()) as Arc<dyn RetryStrategyInterface>,
    );
    SendFailedMessageForRetryListener::new(Arc::new(senders), Arc::new(strategies))
}

#[test]
fn testRetriedMessageIsAcknowledged() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hello")]]).shared();
    let bus = bus(|_| Err(thrown("RuntimeException", "Retry me.")));
    let sender = Arc::new(MockSender::default());
    let dispatcher = dispatcher();
    subscribe(
        &dispatcher,
        retry_listener("transport", Arc::clone(&sender) as Arc<dyn SenderInterface>),
    );
    subscribe(&dispatcher, message_limit(1));

    let worker = worker_with(
        named(&[("transport", &receiver)]),
        bus,
        &dispatcher,
        &mock_clock(),
    );
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(1, sender.sent().len());
    assert_eq!(1, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
}

#[test]
fn testRedeliveredMessageIsRejectedBeforeBeingRetried() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hello")]]).shared();
    let bus = bus(|_| {
        Err(
            MessengerException::new(ExceptionClass::RejectRedeliveredMessage, "Redelivered.")
                .into(),
        )
    });
    let sender = Arc::new(MockSender::default());
    let dispatcher = dispatcher();
    subscribe(
        &dispatcher,
        retry_listener("transport", Arc::clone(&sender) as Arc<dyn SenderInterface>),
    );
    subscribe(&dispatcher, message_limit(1));

    let worker = worker_with(
        named(&[("transport", &receiver)]),
        bus,
        &dispatcher,
        &mock_clock(),
    );
    worker.run(&RunOptions::default()).unwrap();

    assert_eq!(1, sender.sent().len());
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(1, receiver.get_reject_count());
}

/// `createStub(SenderInterface::class)` whose `send()` throws
/// `LogicException('Send failed.')`.
struct ThrowingSender;

impl SenderInterface for ThrowingSender {
    fn send(&self, _envelope: Envelope) -> Result<Envelope> {
        Err(thrown("LogicException", "Send failed."))
    }

    fn class(&self) -> String {
        "MockObject_SenderInterface".to_owned()
    }
}

#[test]
fn testFailedRetrySendDoesNotAcknowledgeMessage() {
    let receiver = DummyReceiver::of(vec![vec![envelope("Hello")]]).shared();
    let bus = bus(|_| Err(thrown("RuntimeException", "Retry me.")));
    let dispatcher = dispatcher();
    subscribe(
        &dispatcher,
        retry_listener("transport", Arc::new(ThrowingSender)),
    );

    let worker = worker_with(
        named(&[("transport", &receiver)]),
        bus,
        &dispatcher,
        &mock_clock(),
    );

    let e = worker.run(&RunOptions::default()).unwrap_err();
    assert_eq!(0, receiver.get_acknowledge_count());
    assert_eq!(0, receiver.get_reject_count());
    assert!(e.is_a("LogicException"));
    assert_eq!("Send failed.", e.message().to_string());
}

/// `new ResetServicesListener(new ServicesResetter(new
/// \ArrayIterator([$receiver]), ['reset']))`.
fn reset_services_listener(receiver: &Arc<DummyReceiver>) -> ResetServicesListener {
    ResetServicesListener::new(Arc::new(ServicesResetter::new(
        RewindableGenerator::from_pairs(vec![(
            Value::Int(0),
            Value::Object(Arc::clone(receiver) as Object),
        )]),
        vec![("0".to_owned(), vec!["reset".into()])],
        None,
    )))
}

#[test]
fn testWorkerResetsConnectionIfReceiverIsResettable() {
    let resettable_receiver = DummyReceiver::new(Vec::new()).resettable().shared();

    let dispatcher = dispatcher();
    subscribe(&dispatcher, reset_services_listener(&resettable_receiver));

    let worker = Worker::new(
        listed(&[&resettable_receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.stop();
    worker.run(&RunOptions::default()).unwrap();
    assert!(resettable_receiver.has_been_reset());
}

#[test]
fn testWorkerResetsTransportsIfResetServicesListenerIsCalled() {
    let envelope = envelope("Hello");
    let resettable_receiver = DummyReceiver::of(vec![vec![envelope]])
        .resettable()
        .shared();

    let dispatcher = dispatcher();
    subscribe(&dispatcher, reset_services_listener(&resettable_receiver));
    stop_on_running(&dispatcher);

    let worker = Worker::new(
        listed(&[&resettable_receiver]),
        message_bus(),
        WorkerOptions {
            event_dispatcher: as_dispatcher(&dispatcher),
            clock: as_clock(&mock_clock()),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();
    assert!(resettable_receiver.has_been_reset());
}

/// The batch handler of
/// `testSettlingOneDeliveryKeepsAnotherDeliveryOfTheSameMessageAlive`:
/// settles the first of two pending acks with `$error`.
struct SettlingHandler {
    error: Option<Throwable>,
    acks: Mutex<Vec<Arc<Acknowledger>>>,
}

impl BatchHandlerInterface for SettlingHandler {
    fn flush(&self, _force: bool) -> Result<()> {
        let acks = std::mem::take(&mut *self.acks.lock().unwrap());
        for ack in acks {
            ack.ack(Value::Null)?;
        }
        Ok(())
    }

    fn debug_type(&self) -> String {
        ANONYMOUS_BATCH_HANDLER.to_owned()
    }
}

impl SettlingHandler {
    /// `__invoke(DummyMessage $message, ?Acknowledger $ack = null): int`.
    fn invoke(&self, arguments: &[Value]) -> Result<Value> {
        let ack = arguments.get(1).and_then(acknowledger_of);
        let (first, count) = {
            let mut acks = self.acks.lock().unwrap();
            if let Some(ack) = ack {
                acks.push(ack);
            }
            let first = (2 == acks.len()).then(|| acks.remove(0));
            (first, acks.len())
        };
        if let Some(first) = first {
            match &self.error {
                None => first.ack(Value::Null)?,
                Some(error) => first.nack(Arc::clone(error))?,
            }
        }

        Ok(Value::Int(i64::try_from(count).unwrap()))
    }
}

/// The keepalives of the two receivers in one run.
type KeepalivePair = (Vec<Envelope>, Vec<Envelope>);

#[test]
fn testSettlingOneDeliveryKeepsAnotherDeliveryOfTheSameMessageAlive() {
    for (name, error, retry) in [
        ("handled", None, false),
        (
            "failed",
            Some(thrown("RuntimeException", "Batch failed.")),
            false,
        ),
        (
            "retried",
            Some(thrown("RuntimeException", "Retry the batch.")),
            true,
        ),
    ] {
        let envelope = envelope("Hey");
        let receiver1 = keepalive_receiver(vec![vec![envelope.clone()]]);
        let receiver2 = keepalive_receiver(vec![vec![envelope.clone()]]);
        let handler = Arc::new(SettlingHandler {
            error: error.clone(),
            acks: Mutex::default(),
        });
        let invoked = Arc::clone(&handler);
        let bus = bus_of(vec![handle_middleware(vec![HandlerDescriptor::batch(
            Arc::clone(&handler) as Arc<dyn BatchHandlerInterface>,
            Arc::new(move |arguments: &[Value]| invoked.invoke(arguments)),
            PhpArray::new(),
        )])]);
        let dispatcher = dispatcher();
        let sender = Arc::new(MockSender::default());
        if retry {
            subscribe(
                &dispatcher,
                retry_listener("a", Arc::clone(&sender) as Arc<dyn SenderInterface>),
            );
        }
        let keepalives: Arc<Mutex<Vec<KeepalivePair>>> = Arc::default();
        let (seen, first, second) = (
            Arc::clone(&keepalives),
            Arc::clone(&receiver1),
            Arc::clone(&receiver2),
        );
        listen(
            &dispatcher,
            WorkerRunningEvent::CLASS,
            move |event: &mut WorkerRunningEvent| {
                event.get_worker().keepalive(Some(2)).unwrap();
                let mut keepalives = seen.lock().unwrap();
                keepalives.push((take_keepalives(&first), take_keepalives(&second)));

                if 2 == keepalives.len() {
                    event.get_worker().stop();
                }
            },
        );

        let worker = worker_with(
            named(&[("a", &receiver1), ("b", &receiver2)]),
            bus,
            &dispatcher,
            &mock_clock(),
        );
        worker.run(&RunOptions::default()).unwrap();
        worker.keepalive(Some(2)).unwrap();

        let keepalives = keepalives.lock().unwrap();
        assert_eq!(2, keepalives.len(), "{name}");
        let one = std::slice::from_ref(&envelope);
        assert!(same_envelopes(one, &keepalives[0].0), "{name}");
        assert!(keepalives[0].1.is_empty(), "{name}");
        assert!(keepalives[1].0.is_empty(), "{name}");
        assert!(same_envelopes(one, &keepalives[1].1), "{name}");
        assert!(keepalives_of(&receiver1).is_empty(), "{name}");
        assert!(keepalives_of(&receiver2).is_empty(), "{name}");
        assert_eq!(
            usize::from(error.is_none() || retry),
            receiver1.get_acknowledge_count(),
            "{name}"
        );
        assert_eq!(
            usize::from(error.is_some() && !retry),
            receiver1.get_reject_count(),
            "{name}"
        );
        assert_eq!(1, receiver2.get_acknowledge_count(), "{name}");
        assert_eq!(usize::from(retry), sender.sent().len(), "{name}");
    }
}

#[rstest]
#[case::the_listener_skips_the_sleep_the_receivers_are_polled_right_away(true, 0.2)]
#[case::the_listener_does_not_skip_the_sleep_the_worker_sleeps_the_rest_of_its_idle_timeout(
    false, 1.0
)]
fn testIdleWorkerPollsAgainInsteadOfSleepingWhenAListenerSkipsTheSleep(
    #[case] skip_sleep: bool,
    #[case] expected_elapsed: f64,
) {
    let clock = mock_clock();
    let idle_events = Arc::new(AtomicUsize::new(0));
    let dispatcher = dispatcher();
    let (sleeper, idle) = (Arc::clone(&clock), Arc::clone(&idle_events));
    listen(
        &dispatcher,
        WorkerRunningEvent::CLASS,
        move |event: &mut WorkerRunningEvent| {
            if !event.is_worker_idle() {
                return;
            }
            if 1 <= idle.fetch_add(1, Ordering::SeqCst) {
                event.get_worker().stop();
                return;
            }

            // a listener that blocks until a message is available, like the
            // PostgreSQL LISTEN/NOTIFY one, and returns early
            sleeper.sleep(0.2).unwrap();

            if skip_sleep {
                event.skip_sleep();
            }
        },
    );

    let receiver = DummyReceiver::of(vec![]).shared();
    let worker = worker_with(
        named(&[("transport", &receiver)]),
        message_bus(),
        &dispatcher,
        &clock,
    );
    let start = seconds(&clock);
    worker.run(&options(|o| o.sleep = 1_000_000)).unwrap();

    assert_eq!(2, idle_events.load(Ordering::SeqCst));
    assert!((seconds(&clock) - start - expected_elapsed).abs() < 0.001);
}

#[test]
fn testMessageStaysPendingForEachBatchHandlerWhileWorkerIsIdle() {
    let first = DummyBatch::new(3, Some(10));
    let second = Arc::new(
        BatchHandler::new(
            "BatchHandlerInterface@anonymous",
            Box::new(|jobs: &[Job]| {
                for (_, ack) in jobs {
                    ack.ack(Value::Null)?;
                }
                Ok(())
            }),
        )
        .with_batch_size(3),
    );
    let message = dummy_message("Hey");
    let receiver = DummyReceiver::of(vec![
        vec![Envelope::new(Arc::clone(&message), Vec::new())],
        vec![],
        vec![Envelope::new(
            second_handler_dummy_message("Bob"),
            Vec::new(),
        )],
    ])
    .shared();
    let bus = bus_of(vec![Arc::new(HandleMessageMiddleware::new(
        Arc::new(HandlersLocator::new(vec![
            (
                DUMMY_MESSAGE.to_owned(),
                vec![
                    first.handler.descriptor(alias("first")),
                    second.descriptor(alias("second")),
                ],
            ),
            (
                SECOND_HANDLER_DUMMY_MESSAGE.to_owned(),
                vec![second.descriptor(alias("second"))],
            ),
        ])),
        false,
        None,
    ))]);

    worker_with(
        listed(&[&receiver]),
        bus,
        &create_stopping_dispatcher(4),
        &mock_clock(),
    )
    .run(&RunOptions::default())
    .unwrap();

    assert!(same_messages(&[message], &first.processed()));
    assert_eq!(2, receiver.get_acknowledge_count());
}
