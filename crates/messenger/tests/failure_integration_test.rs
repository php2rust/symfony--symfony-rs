//! Upstream: symfony/messenger Tests/FailureIntegrationTest.php

mod signing;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Once, OnceLock, Weak};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyStore};
use php2rs_compatibility_tools::value::{
    Object, PhpArray, PhpObject, PhpString, Thrown, Value, base64,
};
use php2rs_rustfony_messenger::container::{ContainerInterface, ServiceMap};
use php2rs_rustfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerRunningEvent,
};
use php2rs_rustfony_messenger::event_listener::{
    AddErrorDetailsStampListener, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener, StopWorkerOnMessageLimitListener,
};
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, ExceptionClass, HandlerFailedException, MessengerException,
    Result, Throwable, ValidationFailedException, thrown,
};
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::message::{
    DefaultStampsProviderInterface, register_default_stamps_provider,
};
use php2rs_rustfony_messenger::middleware::{
    AddBusNameStampMiddleware, AddDefaultStampsMiddleware, DecodeFailedMessageMiddleware,
    DispatchAfterCurrentBusMiddleware, FailedMessageProcessingMiddleware, HandleMessageMiddleware,
    Middleware, SendMessageMiddleware, ValidationMiddleware,
};
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, DispatchAfterCurrentBusStamp, ErrorDetailsStamp, HandledStamp,
    HandlerArgumentsStamp, RedeliveryStamp, SentToFailureTransportStamp, Stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use php2rs_rustfony_messenger::transport::serialization::php_serializer::{
    addslashes, stripslashes,
};
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, Serializer, SerializerInterface, SigningSerializer, classes,
};
use php2rs_rustfony_messenger::worker::{RunOptions, WorkerOptions};
use php2rs_rustfony_messenger::{
    Envelope, MessageBus, MessageBusInterface, RoutableMessageBus, Worker,
};
use symfony_clock::{ClockInterface, MockClock};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};
use symfony_validator::validator::ValidatorInterface;
use symfony_validator::{ConstraintViolation, ConstraintViolationList};

use crate::support::{DUMMY_MESSAGE, StubSerializer, dummy_message, std_class};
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
fn testRequeueMechanism() {
    for names in [None, Some(&["the_failure_transport"][..])] {
        assert_requeue_mechanism(names);
    }
}

#[expect(clippy::too_many_lines, reason = "upstream's test, step by step")]
fn assert_requeue_mechanism(failure_transport_names: Option<&[&str]>) {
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
        Arc::new(FailedMessageProcessingMiddleware::new(
            failure_transport_names
                .map(|names| names.iter().map(|name| (*name).to_owned()).collect()),
        )),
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
    for names in [
        None,
        Some(&["the_failure_transport1", "the_failure_transport2"][..]),
    ] {
        assert_multiple_failed_transports_without_global_failure_transport(names);
    }
}

fn assert_multiple_failed_transports_without_global_failure_transport(
    failure_transport_names: Option<&[&str]>,
) {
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
        Arc::new(FailedMessageProcessingMiddleware::new(
            failure_transport_names
                .map(|names| names.iter().map(|name| (*name).to_owned()).collect()),
        )),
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

    let previous = HandledStamp::new(Value::Null, "previous");
    transport.send(api_envelope().with_stamp(previous)).unwrap();
    harness.run_worker("transport", &transport);

    assert_eq!(1, handler.get_times_called());
    assert_eq!(1, delayed_handler.get_times_called());
    assert_eq!(1, transport.waiting().len());
    assert_eq!(vec!["previous"], handler_names(&transport.waiting()[0]));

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

    let previous = HandledStamp::new(Value::Null, "previous");
    transport.send(api_envelope().with_stamp(previous)).unwrap();
    harness.run_worker("transport", &transport);

    assert_eq!(1, handler.get_times_called());
    assert_eq!(0, delayed_handler.get_times_called());
    assert_eq!(1, transport.waiting().len());
    assert_eq!(vec!["previous"], handler_names(&transport.waiting()[0]));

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

/// `SerializingFailureTestSenderAndReceiver`: keeps the envelopes encoded.
struct SerializingFailureTestSenderAndReceiver {
    serializer: Arc<dyn SerializerInterface>,
    encoded_envelopes: Mutex<VecDeque<PhpArray>>,
}

impl SerializingFailureTestSenderAndReceiver {
    fn new(
        serializer: Arc<dyn SerializerInterface>,
        encoded_envelopes: Vec<PhpArray>,
    ) -> Arc<Self> {
        Arc::new(Self {
            serializer,
            encoded_envelopes: Mutex::new(encoded_envelopes.into()),
        })
    }

    /// `getMessagesWaitingToBeReceived()`.
    fn waiting(&self) -> Vec<PhpArray> {
        self.encoded_envelopes
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect()
    }
}

impl ReceiverInterface for SerializingFailureTestSenderAndReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let Some(encoded_envelope) = self.encoded_envelopes.lock().unwrap().pop_front() else {
            return Ok(Vec::new());
        };
        match self.serializer.decode(&encoded_envelope) {
            Ok(envelope) => Ok(vec![envelope]),
            Err(e) if e.is_a(DECODING_FAILED) => {
                let code = match e.code() {
                    Value::Int(code) => code,
                    _ => 0,
                };
                let failure = MessengerException::new(
                    ExceptionClass::MessageDecodingFailed(encoded_envelope),
                    e.message(),
                )
                .with_code(code)
                .with_previous(e);
                Ok(vec![Envelope::new(Arc::new(failure), Vec::new())])
            }
            Err(e) => Err(e),
        }
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

impl SenderInterface for SerializingFailureTestSenderAndReceiver {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let encoded = self.serializer.encode(&envelope)?;
        self.encoded_envelopes.lock().unwrap().push_back(encoded);
        Ok(envelope)
    }

    fn class(&self) -> String {
        "Symfony\\Component\\Messenger\\Tests\\SerializingFailureTestSenderAndReceiver".to_owned()
    }
}

/// `EncryptingFailureTestSerializer`.
struct EncryptingFailureTestSerializer {
    decoding_exception: Mutex<Option<Throwable>>,
    serializer: Arc<dyn SerializerInterface>,
}

impl SerializerInterface for EncryptingFailureTestSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        let exception = self.decoding_exception.lock().unwrap().clone();
        if let Some(exception) = exception {
            return Err(exception);
        }
        let body = match encoded_envelope.get(&"body".into()) {
            Some(Value::String(body)) => base64::decode(body.as_bytes()),
            _ => Vec::new(),
        };
        let mut decoded = PhpArray::new();
        decoded.insert("body", Value::from(PhpString::from(body)));
        decoded.union(encoded_envelope);
        self.serializer.decode(&decoded)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        let mut encoded_envelope = self.serializer.encode(envelope)?;

        // a decoding failure is sent again with its original body, which is encoded already
        if !envelope.get_message().instance_of(DECODING_FAILED)
            && let Some(Value::String(body)) = encoded_envelope.get(&"body".into())
        {
            let body = base64::encode(body.as_bytes());
            encoded_envelope.insert("body", Value::from(body));
        }

        Ok(encoded_envelope)
    }
}

const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";
const INVALID_MESSAGE_SIGNATURE: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException";
const UNRECOVERABLE: &str =
    "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException";

/// The fixture classes of both serializers: `DummyMessage` for
/// `unserialize()` and for symfony/serializer.
fn load_message_classes() {
    crate::signing_serializer_test::load();
    LazyLock::force(&crate::serializer_test::DUMMY);
}

/// `new DummyMessage($message)`.
fn message(text: &str) -> Object {
    load_message_classes();
    crate::serializer_test::dummy(text)
}

/// `new Serializer(null, $format)`.
fn json_serializer() -> Arc<Serializer> {
    load_message_classes();
    Arc::new(Serializer::new(None, "json", PhpArray::new(), Vec::new()).unwrap())
}

fn xml_serializer() -> Arc<Serializer> {
    load_message_classes();
    Arc::new(Serializer::new(None, "xml", PhpArray::new(), Vec::new()).unwrap())
}

fn php_serializer() -> Arc<PhpSerializer> {
    load_message_classes();
    Arc::new(PhpSerializer::new())
}

/// `new SigningSerializer($inner, $key, [DummyMessage::class])`.
fn signing(inner: Arc<dyn SerializerInterface>, key: &str) -> Arc<SigningSerializer> {
    Arc::new(
        SigningSerializer::with_signed_message_types(
            inner,
            key,
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .unwrap(),
    )
}

/// `assertEquals(new DummyMessage($text), $message)`, whichever serializer
/// built `$message`.
pub(crate) fn assert_dummy_message(text: &str, message: &Object) {
    assert_eq!(DUMMY_MESSAGE, message.class());
    assert_eq!(
        Some(&Value::from(text)),
        message
            .properties()
            .get(&format!("\0{DUMMY_MESSAGE}\0message").into())
    );
}

fn failure_of(envelope: &Envelope) -> &MessengerException {
    (&**envelope.get_message() as &dyn PhpObject)
        .downcast_ref::<MessengerException>()
        .filter(|e| e.encoded_envelope().is_some())
        .expect("a MessageDecodingFailedException")
}

fn service_map<T: ?Sized + Send + Sync + 'static>(
    services: Vec<(&str, Arc<T>)>,
) -> Arc<ServiceMap<T>> {
    let mut map = ServiceMap::default();
    for (name, service) in services {
        map.set(name, service);
    }
    Arc::new(map)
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

/// `$event->getWorker()->stop()` once the worker is idle.
fn stop_when_idle(dispatcher: &EventDispatcher) {
    listen(
        dispatcher,
        WorkerRunningEvent::CLASS,
        |event: &mut WorkerRunningEvent| {
            if event.is_worker_idle() {
                event.get_worker().stop();
            }
        },
    );
}

/// `(new Worker($receivers, $bus, $dispatcher))->run(['sleep' => $sleep])`.
fn run_worker(
    receivers: Vec<(&str, Receiver)>,
    bus: &Arc<dyn MessageBusInterface>,
    dispatcher: &Arc<EventDispatcher>,
    sleep: Option<i64>,
) {
    let worker = Worker::new(
        receivers
            .into_iter()
            .map(|(name, receiver)| (name.to_owned(), receiver))
            .collect(),
        Arc::clone(bus),
        WorkerOptions {
            event_dispatcher: Some(Arc::clone(dispatcher) as Arc<dyn EventDispatcherInterface>),
            ..WorkerOptions::default()
        },
    );
    let mut options = RunOptions::default();
    if let Some(sleep) = sleep {
        options.sleep = sleep;
    }
    worker.run(&options).unwrap();
}

/// `for ($i = 0; $i < 10 && $transport->getMessagesWaitingToBeReceived();
/// ++$i) { (new Worker(['transport' => $transport], $bus, $dispatcher))->run(); }`.
fn run_while_waiting(
    transport: &Arc<SerializingFailureTestSenderAndReceiver>,
    bus: &Arc<dyn MessageBusInterface>,
    dispatcher: &Arc<EventDispatcher>,
) {
    for _ in 0..10 {
        if transport.waiting().is_empty() {
            break;
        }
        run_worker(
            vec![("transport", Arc::clone(transport) as Receiver)],
            bus,
            dispatcher,
            None,
        );
    }
}

/// The listeners of a worker that retries through `transport` and then
/// sends to `failure_transport`, stopping after `message_limit` messages.
fn failure_dispatcher(
    transport: Arc<dyn SenderInterface>,
    retry_strategy: Arc<dyn RetryStrategyInterface>,
    failure_transport: Arc<dyn SenderInterface>,
    message_limit: i64,
) -> Arc<EventDispatcher> {
    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(
            service_map(vec![("transport", transport)]),
            service_map(vec![("transport", retry_strategy)]),
        ),
    );
    subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(
            service_map(vec![("transport", failure_transport)]),
            None,
            Vec::new(),
        ),
    );
    subscribe(
        &dispatcher,
        StopWorkerOnMessageLimitListener::new(message_limit, None).unwrap(),
    );
    dispatcher
}

/// `new DecodeFailedMessageMiddleware(new ServiceLocator([...]))`.
fn decode_failed(serializers: Vec<(&str, Arc<dyn SerializerInterface>)>) -> Middleware {
    Arc::new(DecodeFailedMessageMiddleware::new(service_map(serializers)))
}

fn closure_handler(
    handler: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static,
) -> HandlerDescriptor {
    HandlerDescriptor::closure(handler, PhpArray::new())
}

/// `new HandleMessageMiddleware(new HandlersLocator([DummyMessage::class
/// => [$handler]]))`.
fn handle_dummy_message(
    handler: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static,
) -> Middleware {
    Arc::new(HandleMessageMiddleware::new(
        handlers(vec![(DUMMY_MESSAGE, vec![closure_handler(handler)])]),
        false,
        None,
    ))
}

fn with_body(encoded: &PhpArray, body: &str) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert("body", Value::from(body));
    array.union(encoded);
    array
}

fn headers_of(encoded: &PhpArray) -> PhpArray {
    match encoded.get(&"headers".into()) {
        Some(Value::Array(headers)) => headers.clone(),
        _ => PhpArray::new(),
    }
}

fn body_of(encoded: &PhpArray) -> Option<Value> {
    encoded.get(&"body".into()).cloned()
}

fn with_headers(encoded: &PhpArray, headers: PhpArray) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert("headers", Value::Array(headers));
    array.union(encoded);
    array
}

#[test]
fn testMessageRejectedForItsSignatureIsSentToTheFailureTransportWithoutRetry() {
    // provideMessagesRejectedForTheirSignature()
    let envelope = Envelope::new(message("API"), Vec::new());
    let mut cases: Vec<(String, Arc<dyn SerializerInterface>, PhpArray)> = Vec::new();
    for (format, inner) in [
        ("JSON", json_serializer() as Arc<dyn SerializerInterface>),
        ("PHP", php_serializer() as Arc<dyn SerializerInterface>),
    ] {
        cases.push((
            format!("{format} without signature"),
            Arc::clone(&inner),
            inner.encode(&envelope).unwrap(),
        ));
        cases.push((
            format!("{format} signed with another key"),
            Arc::clone(&inner),
            signing(Arc::clone(&inner), "another-key")
                .encode(&envelope)
                .unwrap(),
        ));
    }

    for (name, inner, encoded_envelope) in cases {
        let serializer = signing(inner, "signing-key");
        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer) as _,
            vec![encoded_envelope.clone()],
        );
        let failure_transport = DummyFailureTestSenderAndReceiver::new();

        let handler = DummyTestHandler::new(false);
        let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
            decode_failed(vec![("transport", serializer as _)]),
            Arc::new(FailedMessageProcessingMiddleware::new(None)),
            Arc::new(HandleMessageMiddleware::new(
                handlers(vec![(DUMMY_MESSAGE, vec![handler.descriptor(&[])])]),
                false,
                None,
            )),
        ]));

        let throwables: Arc<Mutex<Vec<Throwable>>> = Arc::default();
        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(2, 1000),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let seen = Arc::clone(&throwables);
        listen(
            &dispatcher,
            WorkerMessageFailedEvent::CLASS,
            move |event: &mut WorkerMessageFailedEvent| {
                seen.lock().unwrap().push(Arc::clone(event.get_throwable()));
            },
        );

        run_while_waiting(&transport, &bus, &dispatcher);

        let throwables = throwables.lock().unwrap();
        assert_eq!(1, throwables.len(), "{name}");
        assert!(throwables[0].is_a(INVALID_MESSAGE_SIGNATURE), "{name}");
        assert_eq!(0, handler.get_times_called(), "{name}");
        assert!(transport.waiting().is_empty(), "{name}");
        let failed_envelopes = failure_transport.waiting();
        assert_eq!(1, failed_envelopes.len(), "{name}");
        assert_eq!(
            Some(&encoded_envelope),
            failure_of(&failed_envelopes[0]).encoded_envelope(),
            "{name}"
        );
    }
}

#[test]
fn testRetryThroughTransportUsingTheStandaloneSerializer() {
    load_message_classes();
    let transport = Arc::new(InMemoryTransport::new(
        Some(Arc::new(Serializer::create().unwrap())),
        None,
    ));
    let failure_transport = Arc::new(InMemoryTransport::new(
        Some(Arc::new(Serializer::create().unwrap())),
        None,
    ));

    let calls = Arc::new(AtomicI64::new(0));
    let counter = Arc::clone(&calls);
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![Arc::new(
        HandleMessageMiddleware::new(
            handlers(vec![(
                DUMMY_MESSAGE,
                vec![closure_handler(move |_| {
                    if 1 == counter.fetch_add(1, Ordering::SeqCst) + 1 {
                        return Err(thrown("RuntimeException", "Failure from call 1"));
                    }
                    Ok(Value::Null)
                })],
            )]),
            false,
            None,
        ),
    )]));

    let dispatcher = failure_dispatcher(
        Arc::clone(&transport) as _,
        retry_strategy(1, 0),
        Arc::clone(&failure_transport) as _,
        3,
    );
    subscribe(&dispatcher, AddErrorDetailsStampListener::new());
    stop_when_idle(&dispatcher);

    transport
        .send(Envelope::new(message("Hello"), Vec::new()))
        .unwrap();

    run_worker(
        vec![("transport", Arc::clone(&transport) as Receiver)],
        &bus,
        &dispatcher,
        Some(0),
    );

    assert_eq!(2, calls.load(Ordering::SeqCst));
    assert!(failure_transport.get_sent().unwrap().is_empty());

    let acknowledged = transport.get_acknowledged().unwrap();
    assert_eq!(2, acknowledged.len());
    assert!(transport.get_rejected().unwrap().is_empty());
    assert_eq!(
        1,
        RedeliveryStamp::get_retry_count_from_envelope(&acknowledged[1])
    );
    assert_eq!(
        "Failure from call 1",
        acknowledged[1]
            .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
            .unwrap()
            .get_exception_message()
            .to_string_lossy()
    );
}

#[test]
fn testUndecodableMessageIsRetriedThenSentToTheFailureTransport() {
    // provideUndecodableMessages()
    let encoded_envelope = json_serializer()
        .encode(&Envelope::new(message("API"), Vec::new()))
        .unwrap();
    let with_header = |name: &str, value: &str| {
        let mut headers = headers_of(&encoded_envelope);
        let mut extra = PhpArray::new();
        extra.insert(name, Value::from(value));
        headers.union(&extra);
        with_headers(&encoded_envelope, headers)
    };
    let mut type_first = PhpArray::new();
    type_first.insert("type", Value::from("App\\NonExistentMessage"));
    type_first.union(&headers_of(&encoded_envelope));
    let cases = [
        ("empty body", with_body(&encoded_envelope, "")),
        ("body \"0\"", with_body(&encoded_envelope, "0")),
        (
            "stamp class not found",
            with_header("X-Message-Stamp-App\\NonExistentStamp", "[{}]"),
        ),
        (
            "stamp header that is not a stamp",
            with_header(
                &format!("X-Message-Stamp-{DUMMY_MESSAGE}"),
                "[{\"message\":\"injected\"}]",
            ),
        ),
        (
            "message class not found",
            with_headers(&encoded_envelope, type_first),
        ),
    ];

    for (name, encoded_envelope) in cases {
        let serializer = json_serializer();
        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer) as _,
            vec![encoded_envelope.clone()],
        );
        let failure_transport = DummyFailureTestSenderAndReceiver::new();

        let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![decode_failed(
            vec![("transport", serializer as _)],
        )]));

        let retry_counts: Arc<Mutex<Vec<i64>>> = Arc::default();
        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(2, 1000),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let seen = Arc::clone(&retry_counts);
        listen(
            &dispatcher,
            WorkerMessageFailedEvent::CLASS,
            move |event: &mut WorkerMessageFailedEvent| {
                seen.lock()
                    .unwrap()
                    .push(RedeliveryStamp::get_retry_count_from_envelope(
                        event.get_envelope(),
                    ));
            },
        );

        run_while_waiting(&transport, &bus, &dispatcher);

        assert_eq!(vec![0, 1, 2], *retry_counts.lock().unwrap(), "{name}");
        assert!(transport.waiting().is_empty(), "{name}");
        let failed_envelopes = failure_transport.waiting();
        assert_eq!(1, failed_envelopes.len(), "{name}");
        assert_eq!(
            body_of(&encoded_envelope),
            body_of(failure_of(&failed_envelopes[0]).encoded_envelope().unwrap()),
            "{name}"
        );
    }
}

#[test]
fn testMessageWithoutTypeKeepsItsPayloadUntilTheFailureTransport() {
    // provideFailureTransportSerializers()
    for (name, failure_serializer) in [
        ("JSON", json_serializer() as Arc<dyn SerializerInterface>),
        ("PHP", php_serializer() as Arc<dyn SerializerInterface>),
    ] {
        let serializer = json_serializer();
        let mut encoded_envelope = serializer
            .encode(&Envelope::new(message("API"), Vec::new()))
            .unwrap();
        let mut headers = headers_of(&encoded_envelope);
        headers.remove(&"type".into());
        encoded_envelope.insert("headers", Value::Array(headers));
        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer) as _,
            vec![encoded_envelope.clone()],
        );
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );

        let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![decode_failed(
            vec![("transport", serializer as _)],
        )]));

        let errors: Arc<Mutex<Vec<(i64, String)>>> = Arc::default();
        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(2, 1000),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let seen = Arc::clone(&errors);
        listen(
            &dispatcher,
            WorkerMessageFailedEvent::CLASS,
            move |event: &mut WorkerMessageFailedEvent| {
                seen.lock().unwrap().push((
                    RedeliveryStamp::get_retry_count_from_envelope(event.get_envelope()),
                    event
                        .get_throwable()
                        .message()
                        .to_string_lossy()
                        .into_owned(),
                ));
            },
        );

        run_while_waiting(&transport, &bus, &dispatcher);

        let error = "Encoded envelope does not have a \"type\" header.".to_owned();
        assert_eq!(
            vec![(0, error.clone()), (1, error.clone()), (2, error)],
            *errors.lock().unwrap(),
            "{name}"
        );
        assert!(transport.waiting().is_empty(), "{name}");
        let failed_envelopes = failure_transport.waiting();
        assert_eq!(1, failed_envelopes.len(), "{name}");

        let failure = failure_serializer.decode(&failed_envelopes[0]).unwrap();
        let failure = failure_of(&failure).encoded_envelope().unwrap();

        assert_eq!(body_of(&encoded_envelope), body_of(failure), "{name}");
        assert!(!headers_of(failure).contains_key(&"type".into()), "{name}");
    }
}

#[test]
fn testMessageWhoseSerializerThrowsIsSentToTheFailureTransportWithoutRetryAndReplayedOnceItDecodes()
{
    // provideExceptionsThrownWhenDecoding()
    let decoding_failure = || -> Throwable {
        Arc::new(MessengerException::new(
            ExceptionClass::MessageDecodingFailed(PhpArray::new()),
            "Unknown encryption key.",
        ))
    };
    let cases = [
        ("decoding failure", decoding_failure(), false),
        ("decoding failure, signed", decoding_failure(), true),
        (
            "other exception, signed",
            thrown("RuntimeException", "Unknown encryption key."),
            true,
        ),
    ];

    for (name, exception, sign) in cases {
        let encrypting_serializer = Arc::new(EncryptingFailureTestSerializer {
            decoding_exception: Mutex::new(None),
            serializer: json_serializer(),
        });
        let serializer: Arc<dyn SerializerInterface> = if sign {
            signing(Arc::clone(&encrypting_serializer) as _, "signing-key")
        } else {
            Arc::clone(&encrypting_serializer) as _
        };
        let failure_serializer: Arc<dyn SerializerInterface> = if sign {
            signing(json_serializer(), "signing-key")
        } else {
            json_serializer()
        };

        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer),
            vec![
                serializer
                    .encode(&Envelope::new(message("API"), Vec::new()))
                    .unwrap(),
            ],
        );
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        *encrypting_serializer.decoding_exception.lock().unwrap() = Some(exception);

        let calls = Arc::new(AtomicI64::new(0));
        let counter = Arc::clone(&calls);
        let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
            decode_failed(vec![
                ("transport", Arc::clone(&serializer)),
                ("failed", failure_serializer),
            ]),
            Arc::new(FailedMessageProcessingMiddleware::new(None)),
            handle_dummy_message(move |_| {
                counter.fetch_add(1, Ordering::SeqCst);
                Ok(Value::Null)
            }),
        ]));

        let failures: Arc<Mutex<Vec<(i64, String, String)>>> = Arc::default();
        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(3, 0),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let seen = Arc::clone(&failures);
        listen(
            &dispatcher,
            WorkerMessageFailedEvent::CLASS,
            move |event: &mut WorkerMessageFailedEvent| {
                let throwable = event.get_throwable();
                seen.lock().unwrap().push((
                    RedeliveryStamp::get_retry_count_from_envelope(event.get_envelope()),
                    throwable.class(),
                    throwable.message().to_string_lossy().into_owned(),
                ));
            },
        );

        run_while_waiting(&transport, &bus, &dispatcher);

        assert_eq!(
            vec![(
                0,
                UNRECOVERABLE.to_owned(),
                "Unknown encryption key.".to_owned()
            )],
            *failures.lock().unwrap(),
            "{name}"
        );
        assert_eq!(0, calls.load(Ordering::SeqCst), "{name}");
        assert!(transport.waiting().is_empty(), "{name}");
        assert_eq!(1, failure_transport.waiting().len(), "{name}");

        *encrypting_serializer.decoding_exception.lock().unwrap() = None;
        run_worker(
            vec![("failed", Arc::clone(&failure_transport) as Receiver)],
            &bus,
            &dispatcher,
            None,
        );

        assert_eq!(1, calls.load(Ordering::SeqCst), "{name}");
        assert!(failure_transport.waiting().is_empty(), "{name}");
    }
}

#[test]
fn testRetryThroughTransportSkipsTheHandlerWhoseResultCannotBeEncoded() {
    load_message_classes();
    let transport = Arc::new(InMemoryTransport::new(
        Some(Arc::new(Serializer::create().unwrap())),
        None,
    ));

    let calls_a = Arc::new(AtomicI64::new(0));
    let calls_b = Arc::new(AtomicI64::new(0));
    let (counter_a, counter_b) = (Arc::clone(&calls_a), Arc::clone(&calls_b));
    let handler_a = move |_: &[Value]| -> Result<Value> {
        counter_a.fetch_add(1, Ordering::SeqCst);
        let result = Arc::new(StdClass::default());
        result
            .property_store()
            .unwrap()
            .set("self", Value::Object(Arc::clone(&result) as Object));
        Ok(Value::Object(result))
    };
    let handler_b = move |_: &[Value]| -> Result<Value> {
        if 1 == counter_b.fetch_add(1, Ordering::SeqCst) + 1 {
            return Err(thrown("RuntimeException", "Failure from call 1"));
        }
        Ok(Value::Null)
    };
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![Arc::new(
        HandleMessageMiddleware::new(
            handlers(vec![(
                DUMMY_MESSAGE,
                vec![
                    HandlerDescriptor::closure(handler_a, handler_options(&[("alias", "a")])),
                    HandlerDescriptor::closure(handler_b, handler_options(&[("alias", "b")])),
                ],
            )]),
            false,
            None,
        ),
    )]));

    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(
            service_map(vec![(
                "transport",
                Arc::clone(&transport) as Arc<dyn SenderInterface>,
            )]),
            service_map(vec![("transport", retry_strategy(1, 0))]),
        ),
    );
    subscribe(
        &dispatcher,
        StopWorkerOnMessageLimitListener::new(3, None).unwrap(),
    );
    stop_when_idle(&dispatcher);

    transport
        .send(Envelope::new(message("Hello"), Vec::new()))
        .unwrap();

    run_worker(
        vec![("transport", Arc::clone(&transport) as Receiver)],
        &bus,
        &dispatcher,
        Some(0),
    );

    assert_eq!(1, calls_a.load(Ordering::SeqCst));
    assert_eq!(2, calls_b.load(Ordering::SeqCst));

    let acknowledged = transport.get_acknowledged().unwrap();
    assert_eq!(2, acknowledged.len());
    assert!(transport.get_rejected().unwrap().is_empty());
    let handler_names: Vec<String> = acknowledged[1]
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter_map(|stamp| php2rs_rustfony_messenger::stamp::stamp_as::<HandledStamp>(stamp))
        .map(|stamp| stamp.get_handler_name().to_owned())
        .collect();
    assert_eq!(vec!["Closure@a", "Closure@b"], handler_names);
}

#[test]
fn testFailedMessageMovesFromJsonToXmlFailureTransport() {
    assert_handled_from_the_failure_transport(json_serializer(), xml_serializer());
}

#[test]
fn testFailedMessageMovesFromXmlToJsonFailureTransport() {
    assert_handled_from_the_failure_transport(xml_serializer(), json_serializer());
}

#[test]
fn testFailedMessageMovesToAFailureTransportThatUsesTheSameFormat() {
    assert_handled_from_the_failure_transport(json_serializer(), json_serializer());

    let serializer = xml_serializer();
    assert_handled_from_the_failure_transport(Arc::clone(&serializer), serializer);
}

fn assert_handled_from_the_failure_transport(
    serializer: Arc<Serializer>,
    failure_serializer: Arc<Serializer>,
) {
    let transport = Arc::new(InMemoryTransport::new(Some(serializer), None));
    let failure_transport = Arc::new(InMemoryTransport::new(Some(failure_serializer), None));

    let calls = Arc::new(AtomicI64::new(0));
    let counter = Arc::clone(&calls);
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![Arc::new(
        HandleMessageMiddleware::new(
            handlers(vec![(
                DUMMY_MESSAGE,
                vec![closure_handler(move |_| {
                    let calls = counter.fetch_add(1, Ordering::SeqCst) + 1;
                    if 3 > calls {
                        return Err(thrown(
                            "RuntimeException",
                            format!("Failure from call {calls}"),
                        ));
                    }
                    Ok(Value::Null)
                })],
            )]),
            false,
            None,
        ),
    )]));

    let dispatcher = failure_dispatcher(
        Arc::clone(&transport) as _,
        retry_strategy(1, 0),
        Arc::clone(&failure_transport) as _,
        3,
    );
    stop_when_idle(&dispatcher);

    transport
        .send(Envelope::new(message("Hello"), Vec::new()))
        .unwrap();

    run_worker(
        vec![("transport", Arc::clone(&transport) as Receiver)],
        &bus,
        &dispatcher,
        Some(0),
    );

    assert_eq!(2, calls.load(Ordering::SeqCst));
    assert_eq!(1, failure_transport.get_sent().unwrap().len());

    run_worker(
        vec![(
            "failure_transport",
            Arc::clone(&failure_transport) as Receiver,
        )],
        &bus,
        &dispatcher,
        Some(0),
    );

    assert_eq!(3, calls.load(Ordering::SeqCst));
    assert!(failure_transport.get(None).unwrap().is_empty());

    let acknowledged = failure_transport.get_acknowledged().unwrap();
    assert_eq!(1, acknowledged.len());
    assert_dummy_message("Hello", acknowledged[0].get_message());
    assert_eq!(
        "transport",
        acknowledged[0]
            .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            .unwrap()
            .get_original_receiver_name()
    );
}

/// `HandlerArgumentsProviderDummyMessage extends DummyMessage implements
/// DefaultStampsProviderInterface`.
#[derive(Debug)]
struct HandlerArgumentsProviderDummyMessage(ModelObject);

impl HandlerArgumentsProviderDummyMessage {
    const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Tests\\HandlerArgumentsProviderDummyMessage";

    /// Declares the class for both serializers.
    fn declare() {
        static ONCE: Once = Once::new();
        load_message_classes();
        ONCE.call_once(|| {
            register_default_stamps_provider::<Self>();
            let model = ClassModel::new(Self::CLASS)
                .extends(&crate::serializer_test::DUMMY)
                .implements(
                    "Symfony\\Component\\Messenger\\Message\\DefaultStampsProviderInterface",
                )
                .declare();
            let instantiated = Arc::clone(&model);
            symfony_serializer::php::register_class(
                Self::CLASS,
                Arc::new(move || {
                    Arc::new(Self(ModelObject::new(Arc::clone(&instantiated)))) as Object
                }),
            );
            classes::register_class(Self::CLASS, move |properties| {
                let object = ModelObject::new(Arc::clone(&model));
                for (name, value) in classes::declared(properties, DUMMY_MESSAGE) {
                    object.set(&name, value);
                }
                Ok(Arc::new(Self(object)) as Object)
            });
        });
    }
}

impl PhpObject for HandlerArgumentsProviderDummyMessage {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        self.0.property_store()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        self.0.class_info()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.0.methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }
}

impl DefaultStampsProviderInterface for HandlerArgumentsProviderDummyMessage {
    fn get_default_stamps(&self) -> Vec<Stamp> {
        let mut arguments = PhpArray::new();
        arguments.insert(0, Value::from("default"));
        vec![Arc::new(HandlerArgumentsStamp::new(arguments))]
    }
}

/// A serializer class of the data providers: `new $serializerClass()`.
#[derive(Clone, Copy, Debug)]
enum SerializerClass {
    Php,
    Json,
}

impl SerializerClass {
    fn create(self) -> Arc<dyn SerializerInterface> {
        match self {
            Self::Php => php_serializer(),
            Self::Json => json_serializer(),
        }
    }
}

/// `$serializer->encode($envelope)` with the message class renamed to
/// `$messageClass`.
fn encoded_as(
    message_class: &str,
    serializer_class: SerializerClass,
    envelope: &Envelope,
) -> PhpArray {
    let mut encoded_envelope = serializer_class.create().encode(envelope).unwrap();
    match serializer_class {
        SerializerClass::Php => {
            let Some(Value::String(body)) = encoded_envelope.get(&"body".into()) else {
                panic!("no body");
            };
            let from = format!("O:{}:\"{DUMMY_MESSAGE}\"", DUMMY_MESSAGE.len());
            let to = format!("O:{}:\"{message_class}\"", message_class.len());
            let body = String::from_utf8(stripslashes(body.as_bytes()))
                .unwrap()
                .replace(&from, &to);
            encoded_envelope.insert(
                "body",
                Value::from(PhpString::from(addslashes(body.as_bytes()))),
            );
        }
        SerializerClass::Json => {
            let mut headers = headers_of(&encoded_envelope);
            headers.insert("type", Value::from(message_class));
            encoded_envelope.insert("headers", Value::Array(headers));
        }
    }
    encoded_envelope
}

/// `new ServiceLocator(['transport' => static fn () => new $serializerClass()])`:
/// a new serializer each time.
struct FreshSerializerLocator(SerializerClass);

impl ContainerInterface<dyn SerializerInterface> for FreshSerializerLocator {
    fn has(&self, id: &str) -> bool {
        id == "transport"
    }

    fn get(&self, id: &str) -> Option<Arc<dyn SerializerInterface>> {
        self.has(id).then(|| self.0.create())
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's test, with its runWorkers closure and data provider"
)]
fn testMessageThatFailedToDecodeIsHandledOnItsOwnBus() {
    use SerializerClass::{Json, Php};
    // provideMessagesThatFailToDecodeUntilTheirClassIsDeployed()
    for (
        name,
        message_class,
        serializer_class,
        failure_serializer_class,
        max_retries,
        sign_all,
        failure_transport_signs_all,
    ) in [
        (
            "PHP, retried",
            "App\\PhpMessageRetried",
            Php,
            Php,
            1,
            false,
            false,
        ),
        (
            "PHP, from a PHP failure transport",
            "App\\PhpMessageFromPhpFailureTransport",
            Php,
            Php,
            0,
            false,
            false,
        ),
        (
            "PHP, from a JSON failure transport",
            "App\\PhpMessageFromJsonFailureTransport",
            Php,
            Json,
            0,
            false,
            false,
        ),
        (
            "JSON, retried",
            "App\\JsonMessageRetried",
            Json,
            Json,
            1,
            false,
            false,
        ),
        (
            "JSON, from a JSON failure transport",
            "App\\JsonMessageFromJsonFailureTransport",
            Json,
            Json,
            0,
            false,
            false,
        ),
        (
            "JSON, from a PHP failure transport",
            "App\\JsonMessageFromPhpFailureTransport",
            Json,
            Php,
            0,
            false,
            false,
        ),
        (
            "PHP signing every message, retried",
            "App\\PhpSignedMessageRetried",
            Php,
            Php,
            1,
            true,
            true,
        ),
        (
            "PHP signing every message, from a failure transport",
            "App\\PhpSignedMessageFromFailureTransport",
            Php,
            Php,
            0,
            true,
            true,
        ),
        (
            "PHP signing every message, from a failure transport that does not sign",
            "App\\PhpSignedMessageFromUnsignedFailureTransport",
            Php,
            Php,
            0,
            true,
            false,
        ),
        (
            "PHP not signing, from a failure transport that signs every message",
            "App\\PhpUnsignedMessageFromSignedFailureTransport",
            Php,
            Php,
            0,
            false,
            true,
        ),
        (
            "JSON signing every message, retried",
            "App\\JsonSignedMessageRetried",
            Json,
            Json,
            1,
            true,
            true,
        ),
        (
            "JSON signing every message, from a failure transport",
            "App\\JsonSignedMessageFromFailureTransport",
            Json,
            Json,
            0,
            true,
            true,
        ),
        (
            "JSON signing every message, from a failure transport that does not sign",
            "App\\JsonSignedMessageFromUnsignedFailureTransport",
            Json,
            Json,
            0,
            true,
            false,
        ),
        (
            "JSON not signing, from a failure transport that signs every message",
            "App\\JsonUnsignedMessageFromSignedFailureTransport",
            Json,
            Json,
            0,
            false,
            true,
        ),
    ] {
        let mut encoded_envelope = encoded_as(
            message_class,
            serializer_class,
            &Envelope::new(
                message("API"),
                vec![Arc::new(BusNameStamp::new("command.bus"))],
            ),
        );

        if sign_all {
            let encoded = encoded_envelope;
            let inner = StubSerializer::new(
                move |_| Ok(encoded.clone()),
                |_| panic!("decode() was not expected to be called"),
            );
            encoded_envelope = SigningSerializer::new(inner, "signing-key", None, false)
                .unwrap()
                .encode(&Envelope::new(message("API"), Vec::new()))
                .unwrap();
        }
        let create_serializer = |class: SerializerClass,
                                 sign_all: bool,
                                 accept_unverified: bool|
         -> Arc<dyn SerializerInterface> {
            if sign_all {
                Arc::new(
                    SigningSerializer::new(
                        class.create(),
                        "signing-key",
                        Some("sha256"),
                        accept_unverified,
                    )
                    .unwrap(),
                )
            } else {
                class.create()
            }
        };

        let mut queues = (vec![encoded_envelope], Vec::new());
        let calls: Arc<Mutex<Vec<&str>>> = Arc::default();
        let handled: Arc<Mutex<Vec<Envelope>>> = Arc::default();

        let mut run_workers = |message_limit: usize| {
            let serializer = create_serializer(serializer_class, sign_all, false);
            let failure_serializer =
                create_serializer(failure_serializer_class, failure_transport_signs_all, true);
            let transport = SerializingFailureTestSenderAndReceiver::new(
                Arc::clone(&serializer),
                queues.0.clone(),
            );
            let failure_transport = SerializingFailureTestSenderAndReceiver::new(
                Arc::clone(&failure_serializer),
                queues.1.clone(),
            );
            let serializer_locator: Arc<dyn ContainerInterface<dyn SerializerInterface>> =
                service_map(vec![
                    ("transport", serializer),
                    ("failed", failure_serializer),
                ]);

            let calls = Arc::clone(&calls);
            let command_bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
                Arc::new(AddBusNameStampMiddleware::new("command.bus")),
                Arc::new(DecodeFailedMessageMiddleware::new(Arc::clone(
                    &serializer_locator,
                ))),
                Arc::new(FailedMessageProcessingMiddleware::new(None)),
                Arc::new(HandleMessageMiddleware::new(
                    handlers(vec![(
                        DUMMY_MESSAGE,
                        vec![closure_handler(move |_| {
                            calls.lock().unwrap().push("command.bus");
                            Ok(Value::Null)
                        })],
                    )]),
                    false,
                    None,
                )),
            ]));
            let event_bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
                Arc::new(AddBusNameStampMiddleware::new("event.bus")),
                Arc::new(DecodeFailedMessageMiddleware::new(serializer_locator)),
                Arc::new(FailedMessageProcessingMiddleware::new(None)),
                Arc::new(HandleMessageMiddleware::new(
                    handlers(Vec::new()),
                    true,
                    None,
                )),
            ]));
            let bus: Arc<dyn MessageBusInterface> = Arc::new(RoutableMessageBus::new(
                service_map(vec![
                    ("command.bus", command_bus),
                    ("event.bus", Arc::clone(&event_bus)),
                ]),
                Some(event_bus),
            ));

            let dispatcher = failure_dispatcher(
                Arc::clone(&transport) as _,
                retry_strategy(max_retries, 0),
                Arc::clone(&failure_transport) as _,
                1,
            );
            let seen = Arc::clone(&handled);
            listen(
                &dispatcher,
                WorkerMessageHandledEvent::CLASS,
                move |event: &mut WorkerMessageHandledEvent| {
                    seen.lock().unwrap().push(event.get_envelope().clone());
                },
            );

            for _ in 0..message_limit {
                let mut receivers: Vec<(&str, Receiver)> = Vec::new();
                if !transport.waiting().is_empty() {
                    receivers.push(("transport", Arc::clone(&transport) as Receiver));
                }
                if !failure_transport.waiting().is_empty() {
                    receivers.push(("failed", Arc::clone(&failure_transport) as Receiver));
                }
                if receivers.is_empty() {
                    break;
                }
                run_worker(receivers, &bus, &dispatcher, None);
            }

            queues = (transport.waiting(), failure_transport.waiting());
        };

        run_workers(1);

        assert!(handled.lock().unwrap().is_empty(), "{name}");

        assert!(classes::class_alias(DUMMY_MESSAGE, message_class), "{name}");
        run_workers(10);

        assert_eq!(vec!["command.bus"], *calls.lock().unwrap(), "{name}");
        let handled = handled.lock().unwrap();
        assert_eq!(1, handled.len(), "{name}");
        assert_eq!(
            Some("command.bus".to_owned()),
            handled[0]
                .last_of::<BusNameStamp>(BusNameStamp::CLASS)
                .map(|stamp| stamp.get_bus_name().to_owned()),
            "{name}"
        );
        assert!(queues.0.is_empty() && queues.1.is_empty(), "{name}");
    }
}

#[test]
fn testMessageThatFailedToDecodeGetsItsDefaultStampsWhenReplayed() {
    HandlerArgumentsProviderDummyMessage::declare();
    // provideMessagesThatFailToDecodeUntilTheirClassIsDeployedAndHaveDefaultStamps()
    for (message_class, serializer_class) in [
        ("App\\PhpMessageWithDefaultStamps", SerializerClass::Php),
        ("App\\JsonMessageWithDefaultStamps", SerializerClass::Json),
    ] {
        let serializer = serializer_class.create();
        let encoded_envelope = encoded_as(
            message_class,
            serializer_class,
            &Envelope::new(message("API"), Vec::new()),
        );

        let transport =
            SerializingFailureTestSenderAndReceiver::new(serializer, vec![encoded_envelope]);
        let failure_transport =
            SerializingFailureTestSenderAndReceiver::new(php_serializer(), Vec::new());

        let calls: Arc<Mutex<Vec<Vec<Value>>>> = Arc::default();
        let seen = Arc::clone(&calls);
        let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
            Arc::new(AddDefaultStampsMiddleware::new()),
            // a new serializer per replay, as after a restart: the serializer remembers the types it could not denormalize
            Arc::new(DecodeFailedMessageMiddleware::new(Arc::new(
                FreshSerializerLocator(serializer_class),
            ))),
            Arc::new(FailedMessageProcessingMiddleware::new(None)),
            Arc::new(HandleMessageMiddleware::new(
                handlers(vec![(
                    DUMMY_MESSAGE,
                    vec![closure_handler(move |arguments| {
                        seen.lock().unwrap().push(arguments[1..].to_vec());
                        Ok(Value::Null)
                    })],
                )]),
                false,
                None,
            )),
        ]));

        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(0, 0),
            Arc::clone(&failure_transport) as _,
            1,
        );

        run_worker(
            vec![("transport", Arc::clone(&transport) as Receiver)],
            &bus,
            &dispatcher,
            None,
        );

        assert!(calls.lock().unwrap().is_empty(), "{message_class}");
        assert_eq!(1, failure_transport.waiting().len(), "{message_class}");

        assert!(classes::class_alias(
            HandlerArgumentsProviderDummyMessage::CLASS,
            message_class
        ));
        run_worker(
            vec![("failed", Arc::clone(&failure_transport) as Receiver)],
            &bus,
            &dispatcher,
            None,
        );

        assert_eq!(
            vec![vec![Value::from("default")]],
            *calls.lock().unwrap(),
            "{message_class}"
        );
        assert!(failure_transport.waiting().is_empty(), "{message_class}");
    }
}

/// The names of the handlers of the `HandledStamp`s.
fn handler_names(envelope: &Envelope) -> Vec<String> {
    envelope
        .all_of(HandledStamp::CLASS)
        .iter()
        .filter_map(php2rs_rustfony_messenger::stamp::stamp_as::<HandledStamp>)
        .map(|stamp| stamp.get_handler_name().to_owned())
        .collect()
}
