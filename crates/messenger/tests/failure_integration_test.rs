//! Upstream: symfony/messenger Tests/FailureIntegrationTest.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use php_value::{PhpArray, Value};
use symfony_clock::{ClockInterface, MockClock};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_messenger::container::ServiceMap;
use symfony_messenger::event::WorkerMessageFailedEvent;
use symfony_messenger::event_listener::{
    AddErrorDetailsStampListener, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener, StopWorkerOnMessageLimitListener,
};
use symfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Result, Throwable,
    ValidationFailedException, thrown,
};
use symfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use symfony_messenger::middleware::{
    AddBusNameStampMiddleware, DispatchAfterCurrentBusMiddleware,
    FailedMessageProcessingMiddleware, HandleMessageMiddleware, Middleware, SendMessageMiddleware,
    ValidationMiddleware,
};
use symfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use symfony_messenger::stamp::{
    BusNameStamp, DispatchAfterCurrentBusStamp, ErrorDetailsStamp, SentToFailureTransportStamp,
    Stamp,
};
use symfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use symfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use symfony_messenger::worker::{RunOptions, WorkerOptions};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface, Worker};
use symfony_validator::validator::ValidatorInterface;
use symfony_validator::{ConstraintViolation, ConstraintViolationList};

use crate::support::{DUMMY_MESSAGE, dummy_message, std_class};
use crate::validation_middleware_test::MockValidator;

/// `DummyFailureTestSenderAndReceiver`.
#[derive(Default)]
struct DummyFailureTestSenderAndReceiver {
    messages_waiting: Mutex<VecDeque<Envelope>>,
}

impl DummyFailureTestSenderAndReceiver {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// `getMessagesWaitingToBeReceived()`.
    fn waiting(&self) -> Vec<Envelope> {
        self.messages_waiting
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect()
    }
}

impl ReceiverInterface for DummyFailureTestSenderAndReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(self
            .messages_waiting
            .lock()
            .unwrap()
            .pop_front()
            .into_iter()
            .collect())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

impl SenderInterface for DummyFailureTestSenderAndReceiver {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.messages_waiting
            .lock()
            .unwrap()
            .push_back(envelope.clone());
        Ok(envelope)
    }

    fn class(&self) -> String {
        "Symfony\\Component\\Messenger\\Tests\\DummyFailureTestSenderAndReceiver".to_owned()
    }
}

/// `DummyTestHandler`.
struct DummyTestHandler {
    times_called: AtomicI64,
    should_throw: AtomicBool,
}

impl DummyTestHandler {
    const INVOKE: &'static str = "Symfony\\Component\\Messenger\\Tests\\DummyTestHandler::__invoke";

    fn new(should_throw: bool) -> Arc<Self> {
        Arc::new(Self {
            times_called: AtomicI64::new(0),
            should_throw: AtomicBool::new(should_throw),
        })
    }

    /// `__invoke()`.
    fn call(&self) -> Result<Value> {
        let times_called = self.times_called.fetch_add(1, Ordering::SeqCst) + 1;
        if self.should_throw.load(Ordering::SeqCst) {
            return Err(thrown(
                "Exception",
                format!("Failure from call {times_called}"),
            ));
        }
        Ok(Value::Null)
    }

    fn get_times_called(&self) -> i64 {
        self.times_called.load(Ordering::SeqCst)
    }

    fn set_should_throw(&self, should_throw: bool) {
        self.should_throw.store(should_throw, Ordering::SeqCst);
    }

    /// `new HandlerDescriptor($this, $options)`.
    fn descriptor(self: &Arc<Self>, options: &[(&str, &str)]) -> HandlerDescriptor {
        let handler = Arc::clone(self);
        HandlerDescriptor::new(
            Self::INVOKE,
            Arc::new(move |_: &[Value]| handler.call()),
            handler_options(options),
        )
    }
}

fn handler_options(options: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in options {
        array.insert(*key, Value::from(*value));
    }
    array
}

fn senders(
    transports: &[(&str, &Arc<DummyFailureTestSenderAndReceiver>)],
) -> Arc<ServiceMap<dyn SenderInterface>> {
    let mut map = ServiceMap::default();
    for (name, transport) in transports {
        map.set(*name, Arc::clone(transport) as Arc<dyn SenderInterface>);
    }
    Arc::new(map)
}

/// `new MultiplierRetryStrategy($maxRetries, $delayMilliseconds)`.
fn retry_strategy(max_retries: i64, delay_milliseconds: i64) -> Arc<dyn RetryStrategyInterface> {
    Arc::new(MultiplierRetryStrategy::new(max_retries, delay_milliseconds, 2.0, 0, 0.1).unwrap())
}

fn retry_strategies(
    strategies: &[(&str, Arc<dyn RetryStrategyInterface>)],
) -> Arc<ServiceMap<dyn RetryStrategyInterface>> {
    let mut map = ServiceMap::default();
    for (name, strategy) in strategies {
        map.set(*name, Arc::clone(strategy));
    }
    Arc::new(map)
}

fn subscribe(dispatcher: &EventDispatcher, subscriber: impl EventSubscriber + 'static) {
    dispatcher
        .add_subscriber(Arc::new(subscriber) as Arc<dyn EventSubscriber>)
        .unwrap();
}

/// `new StopWorkerOnMessageLimitListener(1)`.
fn stop_after_one_message() -> StopWorkerOnMessageLimitListener {
    StopWorkerOnMessageLimitListener::new(1, None).unwrap()
}

/// The worker of one transport, its bus and its dispatcher.
struct Harness {
    bus: Arc<dyn MessageBusInterface>,
    dispatcher: Arc<EventDispatcher>,
    clock: Arc<MockClock>,
    /// The throwable of the last `WorkerMessageFailedEvent`.
    throwable: Arc<Mutex<Option<Throwable>>>,
}

impl Harness {
    fn new(bus: Arc<dyn MessageBusInterface>, dispatcher: Arc<EventDispatcher>) -> Self {
        let throwable: Arc<Mutex<Option<Throwable>>> = Arc::default();
        let seen = Arc::clone(&throwable);
        dispatcher
            .add_listener(
                WorkerMessageFailedEvent::CLASS,
                Listener::closure(move |event, _, _| {
                    if let Some(event) = event.downcast_mut::<WorkerMessageFailedEvent>() {
                        *seen.lock().unwrap() = Some(Arc::clone(event.get_throwable()));
                    }
                    Ok(())
                }),
                0,
            )
            .unwrap();
        Self {
            bus,
            dispatcher,
            clock: Arc::new(MockClock::new("now", None).unwrap()),
            throwable,
        }
    }

    /// `(new Worker([$name => $transport], $bus, $dispatcher))->run()`:
    /// the throwable of a failure while it ran.
    fn run_worker(
        &self,
        name: &str,
        transport: &Arc<DummyFailureTestSenderAndReceiver>,
    ) -> Option<Throwable> {
        self.throwable.lock().unwrap().take();
        let worker = Worker::new(
            vec![(name.to_owned(), Arc::clone(transport) as Receiver)],
            Arc::clone(&self.bus),
            WorkerOptions {
                event_dispatcher: Some(
                    Arc::clone(&self.dispatcher) as Arc<dyn EventDispatcherInterface>
                ),
                clock: Some(Arc::clone(&self.clock) as Arc<dyn ClockInterface>),
                ..WorkerOptions::default()
            },
        );
        worker.run(&RunOptions::default()).unwrap();
        self.throwable.lock().unwrap().take()
    }

    fn dispatch(&self, envelope: Envelope) {
        self.bus
            .dispatch(envelope.into_object(), Vec::new())
            .unwrap();
    }
}

/// A bus whose handlers can dispatch on it (`$bus` captured by a closure
/// before `$middlewareStack->append(...)`).
type BusSlot = Arc<OnceLock<Weak<MessageBus>>>;

fn bus_with(slot: &BusSlot, middleware: Vec<Middleware>) -> Arc<MessageBus> {
    let bus = Arc::new(MessageBus::new(middleware));
    slot.set(Arc::downgrade(&bus)).unwrap();
    bus
}

/// `$bus->dispatch(new \stdClass(), [new DispatchAfterCurrentBusStamp()])`.
fn dispatch_after_current_bus(slot: &BusSlot) -> Result<Value> {
    let bus = slot.get().and_then(Weak::upgrade).unwrap();
    bus.dispatch(
        std_class(),
        vec![Arc::new(DispatchAfterCurrentBusStamp::new()) as Stamp],
    )?;
    Ok(Value::Null)
}

fn handlers(handlers: Vec<(&str, Vec<HandlerDescriptor>)>) -> Arc<HandlersLocator> {
    Arc::new(HandlersLocator::new(
        handlers
            .into_iter()
            .map(|(class, descriptors)| (class.to_owned(), descriptors))
            .collect(),
    ))
}

fn api_envelope() -> Envelope {
    Envelope::new(dummy_message("API"), Vec::new())
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's test, step by step")]
fn testRequeueMechanism() {
    let transport1 = DummyFailureTestSenderAndReceiver::new();
    let transport2 = DummyFailureTestSenderAndReceiver::new();
    let failure_transport = DummyFailureTestSenderAndReceiver::new();
    let senders_locator_failure_transport = senders(&[
        ("transport1", &failure_transport),
        ("transport2", &failure_transport),
    ]);

    let locator = senders(&[
        ("transport1", &transport1),
        ("transport2", &transport2),
        ("the_failure_transport", &failure_transport),
    ]);

    let sender_locator = SendersLocator::new(
        vec![(
            DUMMY_MESSAGE.to_owned(),
            vec!["transport1".to_owned(), "transport2".to_owned()],
        )],
        Arc::clone(&locator) as _,
    );

    let retry_strategy_locator = retry_strategies(&[
        ("the_failure_transport", retry_strategy(1, 1000)),
        ("transport1", retry_strategy(1, 1000)),
    ]);

    let transport1_handler_that_fails = DummyTestHandler::new(true);
    let all_transport_handler_that_works = DummyTestHandler::new(false);
    let transport2_handler_that_works = DummyTestHandler::new(false);
    let handler_locator = handlers(vec![(
        DUMMY_MESSAGE,
        vec![
            transport1_handler_that_fails.descriptor(&[
                ("from_transport", "transport1"),
                ("alias", "handler_that_fails"),
            ]),
            all_transport_handler_that_works.descriptor(&[("alias", "handler_that_works1")]),
            transport2_handler_that_works.descriptor(&[
                ("from_transport", "transport2"),
                ("alias", "handler_that_works2"),
            ]),
        ],
    )]);

    let dispatcher = Arc::new(EventDispatcher::new());
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
        Arc::new(FailedMessageProcessingMiddleware),
        Arc::new(SendMessageMiddleware::new(
            Arc::new(sender_locator),
            None,
            true,
        )),
        Arc::new(HandleMessageMiddleware::new(handler_locator, false, None)),
    ]));
    subscribe(&dispatcher, AddErrorDetailsStampListener::new());
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(Arc::clone(&locator) as _, retry_strategy_locator),
    );
    subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(
            senders_locator_failure_transport,
            None,
            Vec::new(),
        ),
    );
    subscribe(&dispatcher, stop_after_one_message());
    let harness = Harness::new(bus, dispatcher);

    // send the message
    let envelope = api_envelope();
    harness.dispatch(envelope.clone());

    // message has been sent
    assert_eq!(1, transport1.waiting().len());
    assert_eq!(1, transport2.waiting().len());
    assert_eq!(0, failure_transport.waiting().len());

    // receive the message - one handler will fail and the message
    // will be sent back to transport1 to be retried
    let throwable = harness.run_worker("transport1", &transport1);
    // make sure this is failing for the reason we think
    assert!(throwable.unwrap().is_a(HandlerFailedException::CLASS));
    // handler for transport1 and all transports were called
    assert_eq!(1, transport1_handler_that_fails.get_times_called());
    assert_eq!(1, all_transport_handler_that_works.get_times_called());
    assert_eq!(0, transport2_handler_that_works.get_times_called());
    // one handler failed and the message is retried (resent to transport1)
    assert_eq!(1, transport1.waiting().len());
    assert_eq!(0, failure_transport.waiting().len());

    // Receive the message for a (final) retry
    harness.run_worker("transport1", &transport1);
    // only the "failed" handler is called a 2nd time
    assert_eq!(2, transport1_handler_that_fails.get_times_called());
    assert_eq!(1, all_transport_handler_that_works.get_times_called());
    // handling fails again, message is sent to failure transport
    assert_eq!(0, transport1.waiting().len());
    assert_eq!(1, failure_transport.waiting().len());
    let failed_envelope = &failure_transport.waiting()[0];
    assert!(
        failed_envelope
            .last(SentToFailureTransportStamp::CLASS)
            .is_some()
    );
    let error_details_stamp = failed_envelope
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .unwrap();
    assert_eq!(
        "Failure from call 1",
        error_details_stamp.get_exception_message().to_string()
    );

    // Failed message is handled, fails, and sent for a retry
    let throwable = harness.run_worker("the_failure_transport", &failure_transport);
    // make sure this is failing for the reason we think
    assert!(throwable.unwrap().is_a(HandlerFailedException::CLASS));
    // only the "failed" handler is called a 3rd time
    assert_eq!(3, transport1_handler_that_fails.get_times_called());
    assert_eq!(1, all_transport_handler_that_works.get_times_called());
    // handling fails again, message is retried
    assert_eq!(1, failure_transport.waiting().len());
    // transport2 still only holds the original message
    // a new message was never mistakenly delivered to it
    assert_eq!(1, transport2.waiting().len());

    // Message is retried on failure transport then discarded
    harness.run_worker("the_failure_transport", &failure_transport);
    // only the "failed" handler is called a 4th time
    assert_eq!(4, transport1_handler_that_fails.get_times_called());
    assert_eq!(1, all_transport_handler_that_works.get_times_called());
    // handling fails again, message is discarded
    assert_eq!(0, failure_transport.waiting().len());

    // Execute handlers on transport2
    harness.run_worker("transport2", &transport2);
    // transport1 handler is not called again
    assert_eq!(4, transport1_handler_that_fails.get_times_called());
    // all transport handler is now called again
    assert_eq!(2, all_transport_handler_that_works.get_times_called());
    // transport1 handler called for the first time
    assert_eq!(1, transport2_handler_that_works.get_times_called());
    // all transport should be empty
    assert_eq!(0, transport1.waiting().len());
    assert_eq!(0, transport2.waiting().len());
    assert_eq!(0, failure_transport.waiting().len());

    // Dispatch the original message again
    harness.dispatch(envelope);
    // handle the failing message so it goes into the failure transport
    harness.run_worker("transport1", &transport1);
    harness.run_worker("transport1", &transport1);
    // now make the handler work!
    transport1_handler_that_fails.set_should_throw(false);
    harness.run_worker("the_failure_transport", &failure_transport);
    // the failure transport is empty because it worked
    assert_eq!(0, failure_transport.waiting().len());
}

#[test]
fn testMultipleFailedTransportsWithoutGlobalFailureTransport() {
    let transport1 = DummyFailureTestSenderAndReceiver::new();
    let transport2 = DummyFailureTestSenderAndReceiver::new();
    let failure_transport1 = DummyFailureTestSenderAndReceiver::new();
    let failure_transport2 = DummyFailureTestSenderAndReceiver::new();

    let senders_locator_failure_transport = senders(&[
        ("transport1", &failure_transport1),
        ("transport2", &failure_transport2),
    ]);

    let locator = senders(&[
        ("transport1", &transport1),
        ("transport2", &transport2),
        ("the_failure_transport1", &failure_transport1),
        ("the_failure_transport2", &failure_transport2),
    ]);

    let sender_locator = SendersLocator::new(
        vec![(
            DUMMY_MESSAGE.to_owned(),
            vec!["transport1".to_owned(), "transport2".to_owned()],
        )],
        Arc::clone(&locator) as _,
    );

    let transport1_handler_that_fails = DummyTestHandler::new(true);
    let transport2_handler_that_fails = DummyTestHandler::new(true);
    let handler_locator = handlers(vec![(
        DUMMY_MESSAGE,
        vec![
            transport1_handler_that_fails.descriptor(&[("from_transport", "transport1")]),
            transport2_handler_that_fails.descriptor(&[("from_transport", "transport2")]),
        ],
    )]);

    let dispatcher = Arc::new(EventDispatcher::new());
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
        Arc::new(FailedMessageProcessingMiddleware),
        Arc::new(SendMessageMiddleware::new(
            Arc::new(sender_locator),
            None,
            true,
        )),
        Arc::new(HandleMessageMiddleware::new(handler_locator, false, None)),
    ]));

    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(
            Arc::clone(&locator) as _,
            Arc::new(ServiceMap::default()),
        ),
    );
    subscribe(
        &dispatcher,
        // `new NullLogger()`
        SendFailedMessageToFailureTransportListener::new(
            senders_locator_failure_transport,
            None,
            Vec::new(),
        ),
    );
    subscribe(&dispatcher, stop_after_one_message());
    let harness = Harness::new(bus, dispatcher);

    // send the message
    harness.dispatch(api_envelope());

    // message has been sent
    assert_eq!(1, transport1.waiting().len());
    assert_eq!(1, transport2.waiting().len());
    assert_eq!(0, failure_transport1.waiting().len());
    assert_eq!(0, failure_transport2.waiting().len());

    // Receive the message from "transport1"
    let throwable = harness.run_worker("transport1", &transport1);
    assert!(throwable.unwrap().is_a(HandlerFailedException::CLASS));
    // handler for transport1 is called
    assert_eq!(1, transport1_handler_that_fails.get_times_called());
    assert_eq!(0, transport2_handler_that_fails.get_times_called());
    // one handler failed and the message is sent to the failed transport of transport1
    assert_eq!(1, failure_transport1.waiting().len());
    assert_eq!(0, failure_transport2.waiting().len());

    // consume the failure message failed on "transport1"
    harness.run_worker("the_failure_transport1", &failure_transport1);
    // "transport1" handler is called again from the "the_failed_transport1" and it fails
    assert_eq!(2, transport1_handler_that_fails.get_times_called());
    assert_eq!(0, transport2_handler_that_fails.get_times_called());
    assert_eq!(0, failure_transport1.waiting().len());
    assert_eq!(0, failure_transport2.waiting().len());

    // Receive the message from "transport2"
    let throwable = harness.run_worker("transport2", &transport2);
    assert!(throwable.unwrap().is_a(HandlerFailedException::CLASS));
    assert_eq!(2, transport1_handler_that_fails.get_times_called());
    // handler for "transport2" is called
    assert_eq!(1, transport2_handler_that_fails.get_times_called());
    assert_eq!(0, failure_transport1.waiting().len());
    // the failure transport "the_failure_transport2" has 1 new message failed from "transport2"
    assert_eq!(1, failure_transport2.waiting().len());

    // Consume the failure message failed on "transport2"
    harness.run_worker("the_failure_transport2", &failure_transport2);
    assert_eq!(2, transport1_handler_that_fails.get_times_called());
    // "transport2" handler is called again from the "the_failed_transport2" and it fails
    assert_eq!(2, transport2_handler_that_fails.get_times_called());
    assert_eq!(0, failure_transport1.waiting().len());
    // After the message fails again, the message is discarded from the "the_failure_transport2"
    assert_eq!(0, failure_transport2.waiting().len());
}

#[test]
fn testStampsAddedByMiddlewaresDontDisappearWhenDelayedMessageFails() {
    let transport1 = DummyFailureTestSenderAndReceiver::new();
    let locator = senders(&[("transport1", &transport1)]);
    let sender_locator = SendersLocator::new(Vec::new(), Arc::clone(&locator) as _);
    let retry_strategy_locator = retry_strategies(&[("transport1", retry_strategy(1, 1000))]);

    let sync_handler_that_fails = DummyTestHandler::new(true);

    let slot = BusSlot::default();
    let transport1_handler = {
        let slot = Arc::clone(&slot);
        HandlerDescriptor::closure(
            move |_: &[Value]| dispatch_after_current_bus(&slot),
            PhpArray::new(),
        )
    };
    let handler_locator = handlers(vec![
        (DUMMY_MESSAGE, vec![transport1_handler]),
        ("stdClass", vec![sync_handler_that_fails.descriptor(&[])]),
    ]);
    let bus = bus_with(
        &slot,
        vec![
            Arc::new(AddBusNameStampMiddleware::new("some.bus")),
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
            Arc::new(SendMessageMiddleware::new(
                Arc::new(sender_locator),
                None,
                true,
            )),
            Arc::new(HandleMessageMiddleware::new(handler_locator, false, None)),
        ],
    );

    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(Arc::clone(&locator) as _, retry_strategy_locator),
    );
    subscribe(&dispatcher, stop_after_one_message());
    let harness = Harness::new(Arc::clone(&bus) as _, dispatcher);

    // Simulate receive from external source
    transport1.send(api_envelope()).unwrap();

    // Receive the message from "transport1"
    let throwable = harness.run_worker("transport1", &transport1).unwrap();

    assert!(
        throwable.is_a(DelayedMessageHandlingException::CLASS),
        "{}",
        throwable.message()
    );
    assert_eq!(1, sync_handler_that_fails.get_times_called());

    let messages_waiting = transport1.waiting();

    // Stamps should not be dropped on message that's queued for retry
    assert_eq!(1, messages_waiting.len());
    assert_eq!(
        Some("some.bus".to_owned()),
        messages_waiting[0]
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .map(|stamp| stamp.get_bus_name().to_owned())
    );
}

#[test]
fn testStampsAddedByMiddlewaresDontDisappearWhenValidationFails() {
    let transport1 = DummyFailureTestSenderAndReceiver::new();
    let locator = senders(&[("transport1", &transport1)]);
    let sender_locator = SendersLocator::new(Vec::new(), Arc::clone(&locator) as _);
    let retry_strategy_locator = retry_strategies(&[("transport1", retry_strategy(1, 1000))]);

    let violation_list =
        ConstraintViolationList::from_violations([Arc::new(ConstraintViolation::new(
            "validation failed",
            None,
            PhpArray::new(),
            Value::Null,
            None,
            Value::Null,
        ))]);
    let validator = MockValidator::new(violation_list);

    let slot = BusSlot::default();
    let transport1_handler = {
        let slot = Arc::clone(&slot);
        HandlerDescriptor::closure(
            move |_: &[Value]| dispatch_after_current_bus(&slot),
            PhpArray::new(),
        )
    };
    let handler_locator = handlers(vec![(DUMMY_MESSAGE, vec![transport1_handler])]);
    let bus = bus_with(
        &slot,
        vec![
            Arc::new(AddBusNameStampMiddleware::new("some.bus")),
            Arc::new(ValidationMiddleware::new(
                Arc::clone(&validator) as Arc<dyn ValidatorInterface>
            )),
            Arc::new(SendMessageMiddleware::new(
                Arc::new(sender_locator),
                None,
                true,
            )),
            Arc::new(HandleMessageMiddleware::new(handler_locator, false, None)),
        ],
    );

    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(Arc::clone(&locator) as _, retry_strategy_locator),
    );
    subscribe(&dispatcher, stop_after_one_message());
    let harness = Harness::new(Arc::clone(&bus) as _, dispatcher);

    // Simulate receive from external source
    transport1.send(api_envelope()).unwrap();

    // Receive the message from "transport1"
    let throwable = harness.run_worker("transport1", &transport1).unwrap();

    assert!(
        throwable.is_a(ValidationFailedException::CLASS),
        "{}",
        throwable.message()
    );
    assert_eq!(1, validator.calls().len());

    let messages_waiting = transport1.waiting();

    // Stamps should not be dropped on message that's queued for retry
    assert_eq!(1, messages_waiting.len());
    assert_eq!(
        Some("some.bus".to_owned()),
        messages_waiting[0]
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .map(|stamp| stamp.get_bus_name().to_owned())
    );
}

/// The worker of `testDelayedMessageIsDispatchedAgain...` and
/// `testHandlersThatSucceededAreSkippedOnRetry...`: one transport, retried
/// once without a delay.
fn retrying_harness(
    transport: &Arc<DummyFailureTestSenderAndReceiver>,
    bus: Arc<dyn MessageBusInterface>,
) -> Harness {
    let locator = senders(&[("transport", transport)]);
    let retry_strategy_locator = retry_strategies(&[("transport", retry_strategy(1, 0))]);
    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(locator as _, retry_strategy_locator),
    );
    subscribe(&dispatcher, stop_after_one_message());
    Harness::new(bus, dispatcher)
}

fn retrying_bus(
    slot: &BusSlot,
    transport: &Arc<DummyFailureTestSenderAndReceiver>,
    handler_locator: Arc<HandlersLocator>,
) -> Arc<MessageBus> {
    let locator = senders(&[("transport", transport)]);
    bus_with(
        slot,
        vec![
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
            Arc::new(SendMessageMiddleware::new(
                Arc::new(SendersLocator::new(Vec::new(), locator as _)),
                None,
                true,
            )),
            Arc::new(HandleMessageMiddleware::new(handler_locator, false, None)),
        ],
    )
}

/// `static function () use ($bus, $handler) { $handler(); $bus->dispatch(...); }`.
fn dispatching_handler(
    slot: &BusSlot,
    handler: &Arc<DummyTestHandler>,
    options: &[(&str, &str)],
) -> HandlerDescriptor {
    let slot = Arc::clone(slot);
    let handler = Arc::clone(handler);
    HandlerDescriptor::closure(
        move |_: &[Value]| {
            handler.call()?;
            dispatch_after_current_bus(&slot)
        },
        handler_options(options),
    )
}

#[test]
fn testDelayedMessageIsDispatchedAgainWhenTheMessageThatDispatchedItIsRetried() {
    let transport = DummyFailureTestSenderAndReceiver::new();

    let delayed_handler = DummyTestHandler::new(true);
    let handler = DummyTestHandler::new(false);

    let slot = BusSlot::default();
    let bus = retrying_bus(
        &slot,
        &transport,
        handlers(vec![
            (
                DUMMY_MESSAGE,
                vec![dispatching_handler(&slot, &handler, &[])],
            ),
            ("stdClass", vec![delayed_handler.descriptor(&[])]),
        ]),
    );
    let harness = retrying_harness(&transport, Arc::clone(&bus) as _);

    transport.send(api_envelope()).unwrap();
    harness.run_worker("transport", &transport);

    assert_eq!(1, handler.get_times_called());
    assert_eq!(1, delayed_handler.get_times_called());
    assert_eq!(1, transport.waiting().len());

    delayed_handler.set_should_throw(false);
    harness.run_worker("transport", &transport);

    assert_eq!(2, handler.get_times_called());
    assert_eq!(2, delayed_handler.get_times_called());
    assert_eq!(0, transport.waiting().len());
}

#[test]
fn testDelayedMessageIsDispatchedAgainWhenAnotherHandlerOfTheMessageThatDispatchedItFails() {
    let transport = DummyFailureTestSenderAndReceiver::new();

    let delayed_handler = DummyTestHandler::new(false);
    let handler = DummyTestHandler::new(false);
    let failing_handler = DummyTestHandler::new(true);

    let slot = BusSlot::default();
    let bus = retrying_bus(
        &slot,
        &transport,
        handlers(vec![
            (
                DUMMY_MESSAGE,
                vec![
                    dispatching_handler(&slot, &handler, &[("alias", "dispatching")]),
                    failing_handler.descriptor(&[("alias", "failing")]),
                ],
            ),
            ("stdClass", vec![delayed_handler.descriptor(&[])]),
        ]),
    );
    let harness = retrying_harness(&transport, Arc::clone(&bus) as _);

    transport.send(api_envelope()).unwrap();
    harness.run_worker("transport", &transport);

    assert_eq!(1, handler.get_times_called());
    assert_eq!(0, delayed_handler.get_times_called());
    assert_eq!(1, transport.waiting().len());

    failing_handler.set_should_throw(false);
    harness.run_worker("transport", &transport);

    assert_eq!(2, handler.get_times_called());
    assert_eq!(1, delayed_handler.get_times_called());
    assert_eq!(0, transport.waiting().len());
}

#[test]
fn testHandlersThatSucceededAreSkippedOnRetryWhenNoMessageWasDelayed() {
    let transport = DummyFailureTestSenderAndReceiver::new();

    let handler = DummyTestHandler::new(false);
    let failing_handler = DummyTestHandler::new(true);

    let slot = BusSlot::default();
    let bus = retrying_bus(
        &slot,
        &transport,
        handlers(vec![(
            DUMMY_MESSAGE,
            vec![
                handler.descriptor(&[("alias", "succeeding")]),
                failing_handler.descriptor(&[("alias", "failing")]),
            ],
        )]),
    );
    let harness = retrying_harness(&transport, Arc::clone(&bus) as _);

    transport.send(api_envelope()).unwrap();
    harness.run_worker("transport", &transport);
    failing_handler.set_should_throw(false);
    harness.run_worker("transport", &transport);

    assert_eq!(1, handler.get_times_called());
    assert_eq!(2, failing_handler.get_times_called());
}
