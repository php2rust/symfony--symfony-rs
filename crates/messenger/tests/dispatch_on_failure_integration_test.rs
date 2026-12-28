//! Upstream: symfony/messenger Tests/DispatchOnFailureIntegrationTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event_listener::{
    DispatchOnFailureListener, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener, StopWorkerOnIdleListener,
    StopWorkerOnMessageLimitListener,
};
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Result, Throwable,
    WrappedExceptions as _, downcast, thrown,
};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    AddBusNameStampMiddleware, ChainMiddleware, DispatchAfterCurrentBusMiddleware,
    DispatchOnFailureMiddleware, FailedMessageProcessingMiddleware, FlowContextMiddleware,
    MiddlewareInterface, SendMessageMiddleware, StackInterface,
};
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, ChainStamp, DelayStamp, DispatchAfterCurrentBusStamp, DispatchOnFailureStamp,
    ErrorDetailsStamp, FailedMessageStamp, ReceivedStamp, SentToFailureTransportStamp, Stamp,
    TrustStamp, stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface as _;
use php2rs_rustfony_messenger::transport::sender::{Sender, SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::{PhpSerializer, Serializer};
use php2rs_rustfony_messenger::transport::sync::SyncTransport;
use php2rs_rustfony_messenger::{
    Envelope, MessageBus, MessageBusInterface as _, RoutableMessageBus,
};
use psr_log::LogLevel;
use symfony_clock::MockClock;
use symfony_event_dispatcher::EventDispatcher;

use crate::harness::{
    DUMMY_COMMAND, FlakySender, LateBus, ValueStamp, assert_equal_messages, assert_same_messages,
    causation_id, correlation_id, dummy_command, in_memory, message_id, retry_strategy, run_worker,
    stamp_values, subscribe, trust,
};
use crate::php_serializer_test::load_fixtures;
use crate::serializer_test::{DUMMY, THIRD, object};
use crate::support::{
    DUMMY_MESSAGE, Late, LateSenders, RecordingLogger, SECOND_MESSAGE, THIRD_MESSAGE,
    dummy_message, enveloped, handle_middleware, logged, second_message, senders_map,
    third_message,
};

const TENANT: &str = "Symfony\\Component\\Messenger\\Tests\\DispatchOnFailureTenantStamp";

/// What the handlers did, and what they do.
#[derive(Default)]
struct State {
    handled: Vec<Object>,
    attempted: Vec<Object>,
    /// The messages whose handler throws.
    failing: Vec<&'static str>,
    failure_envelopes: Vec<Envelope>,
    /// The message that the handler of each message dispatches with a
    /// `DispatchAfterCurrentBusStamp`.
    delayed_messages: Vec<(Object, Envelope)>,
}

/// The transports of each message class.
type Routing<'a> = &'a [(&'a str, &'a [&'a str])];

const DUMMY_IS_ASYNC: Routing<'_> = &[(DUMMY_MESSAGE, &["async"])];
const DUMMY_IS_SYNC: Routing<'_> = &[(DUMMY_MESSAGE, &["sync"])];
const SECOND_IS_ASYNC: Routing<'_> = &[(SECOND_MESSAGE, &["async"])];

struct Test {
    state: Arc<Mutex<State>>,
    logger: Arc<RecordingLogger>,
    senders: Arc<LateSenders>,
    transport: Arc<InMemoryTransport>,
    failure_transport: Option<Arc<InMemoryTransport>>,
    retry_strategy: Option<Arc<MultiplierRetryStrategy>>,
    sync_retry_strategy: Option<Arc<MultiplierRetryStrategy>>,
    sync_failure_sender: Option<Sender>,
}

impl Test {
    /// `setUp()`.
    fn new() -> Self {
        load_fixtures();
        Self {
            state: Arc::default(),
            logger: Arc::default(),
            senders: Arc::default(),
            transport: in_memory(None, None),
            failure_transport: None,
            retry_strategy: None,
            sync_retry_strategy: None,
            sync_failure_sender: None,
        }
    }

    /// The same with `$this->failureTransport = new InMemoryTransport()`.
    fn with_failure_transport() -> (Self, Arc<InMemoryTransport>) {
        let failure_transport = in_memory(None, None);
        let test = Self {
            failure_transport: Some(Arc::clone(&failure_transport)),
            ..Self::new()
        };
        (test, failure_transport)
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn handler(&self, bus: &LateBus, options: PhpArray) -> HandlerDescriptor {
        let state = Arc::clone(&self.state);
        let bus = bus.clone();
        HandlerDescriptor::closure(move |arguments| handle(&state, &bus, arguments), options)
    }

    fn create_bus(&self, failing: &[&'static str], routing: Routing<'_>) -> Arc<MessageBus> {
        self.state().failing = failing.to_vec();
        let late = LateBus::default();
        let handler = || vec![self.handler(&late, PhpArray::new())];
        self.senders
            .set("async", Arc::clone(&self.transport) as Sender);
        let buses = Arc::new(Late::default());
        let routable = Arc::new(RoutableMessageBus::new(Arc::clone(&buses) as _, None));
        let locator = Arc::new(SendersLocator::new(
            senders_map(routing),
            Arc::clone(&self.senders) as _,
        ));
        let bus = Arc::new(MessageBus::new(vec![
            Arc::new(AddBusNameStampMiddleware::new("the_bus")),
            Arc::new(FlowContextMiddleware::new(true, None)),
            Arc::new(FailureRecorder(Arc::clone(&self.state))),
            Arc::new(DispatchOnFailureMiddleware::new(
                Arc::clone(&routable) as _,
                Some(Arc::clone(&self.logger) as _),
            )),
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
            Arc::new(FailedMessageProcessingMiddleware::new(None)),
            Arc::new(SendMessageMiddleware::new(
                Arc::clone(&locator) as _,
                None,
                true,
            )),
            Arc::new(ChainMiddleware::new(routable, locator)),
            handle_middleware(vec![
                (DUMMY_MESSAGE, handler()),
                (SECOND_MESSAGE, handler()),
                (THIRD_MESSAGE, handler()),
                (
                    DUMMY_COMMAND,
                    vec![self.handler(&late, php_array!["sign" => true])],
                ),
            ]),
        ]));
        late.set(&bus);
        buses.set("the_bus", Arc::clone(&bus) as _);
        let mut sync =
            SyncTransport::new(Arc::clone(&bus) as _).with_logger(Arc::clone(&self.logger) as _);
        if let Some(retry_strategy) = &self.sync_retry_strategy {
            sync = sync.with_retry_strategy(Arc::clone(retry_strategy) as _);
        }
        if let Some(failure_sender) = &self.sync_failure_sender {
            sync = sync.with_failure_sender(Arc::clone(failure_sender));
        }
        self.senders.set("sync", Arc::new(sync));
        bus
    }

    fn run_worker(&self, bus: &Arc<MessageBus>) {
        self.run_worker_of(bus, 1, "async", &self.transport);
    }

    /// A name that is not a sender makes the worker handle the next steps
    /// of a chain in its own process, as for a schedule.
    fn run_schedule_worker(&self, bus: &Arc<MessageBus>) {
        self.run_worker_of(bus, 1, "schedule", &self.transport);
    }

    fn run_worker_of(
        &self,
        bus: &Arc<MessageBus>,
        message_limit: i64,
        name: &str,
        receiver: &Arc<InMemoryTransport>,
    ) {
        let dispatcher = Arc::new(EventDispatcher::new());
        subscribe(
            &dispatcher,
            StopWorkerOnMessageLimitListener::new(message_limit, None).unwrap(),
        );
        subscribe(&dispatcher, StopWorkerOnIdleListener::new(None));
        let logger = Some(Arc::clone(&self.logger) as _);
        subscribe(
            &dispatcher,
            DispatchOnFailureListener::new(Arc::clone(bus) as _, logger),
        );
        if let Some(retry_strategy) = &self.retry_strategy {
            let mut senders = ServiceMap::<dyn SenderInterface>::default();
            senders.set(name, Arc::clone(receiver) as Sender);
            let mut strategies = ServiceMap::<dyn RetryStrategyInterface>::default();
            strategies.set(
                name,
                Arc::clone(retry_strategy) as Arc<dyn RetryStrategyInterface>,
            );
            subscribe(
                &dispatcher,
                SendFailedMessageForRetryListener::new(Arc::new(senders), Arc::new(strategies)),
            );
        }
        if let Some(failure_transport) = &self.failure_transport {
            let mut senders = ServiceMap::<dyn SenderInterface>::default();
            let mut names = Vec::new();
            for name in ["async", "schedule", "failed"] {
                senders.set(name, Arc::clone(failure_transport) as Sender);
                names.push((name.to_owned(), "failed".to_owned()));
            }
            subscribe(
                &dispatcher,
                SendFailedMessageToFailureTransportListener::new(Arc::new(senders), None, names),
            );
        }
        run_worker(
            name,
            Arc::clone(receiver) as _,
            Arc::clone(bus) as _,
            &dispatcher,
            None,
        );
    }

    #[track_caller]
    fn assert_handled(&self, expected: &[&Object]) {
        assert_same_messages(expected, &self.state().handled);
    }

    #[track_caller]
    fn assert_attempted(&self, expected: &[&Object]) {
        assert_same_messages(expected, &self.state().attempted);
    }

    fn failure_envelopes(&self) -> Vec<Envelope> {
        self.state().failure_envelopes.clone()
    }

    /// The only failure envelope.
    #[track_caller]
    fn failure_envelope(&self) -> Envelope {
        let envelopes = self.failure_envelopes();
        assert_eq!(1, envelopes.len());
        envelopes[0].clone()
    }

    /// The `failure_class` of each logged error.
    fn failure_classes(&self) -> Vec<Value> {
        let errors = self.logger.at(LogLevel::Error);
        let contexts = errors.iter().map(|(_, context)| context);
        contexts
            .map(|context| logged(context, "failure_class").unwrap())
            .collect()
    }

    /// `$this->delayedMessages[$message] = $envelope`.
    fn delays(&self, message: &Object, delayed: Envelope) {
        let entry = (Arc::clone(message), delayed);
        self.state().delayed_messages.push(entry);
    }
}

/// The handler of every message.
fn handle(state: &Mutex<State>, bus: &LateBus, arguments: &[Value]) -> Result<Value> {
    let Some(Value::Object(message)) = arguments.first() else {
        panic!("no message");
    };
    let delayed = {
        let mut state = state.lock().unwrap();
        state.attempted.push(Arc::clone(message));
        if state.failing.contains(&message.class()) {
            return Err(thrown("RuntimeException", handling_failed(message.class())));
        }
        state.handled.push(Arc::clone(message));
        state
            .delayed_messages
            .iter()
            .find(|(delaying, _)| Arc::ptr_eq(delaying, message))
            .map(|(_, delayed)| delayed.clone())
    };
    if let Some(delayed) = delayed {
        let after_current_bus = stamp(DispatchAfterCurrentBusStamp::new());
        bus.dispatch(delayed.into_object(), vec![after_current_bus])?;
    }
    Ok(Value::Null)
}

fn handling_failed(class: &str) -> String {
    format!("Handling \"{class}\" failed.")
}

/// Records the envelopes with a `FailedMessageStamp`.
struct FailureRecorder(Arc<Mutex<State>>);

impl MiddlewareInterface for FailureRecorder {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(FailedMessageStamp::CLASS).is_some() {
            let mut state = self.0.lock().unwrap();
            state.failure_envelopes.push(envelope.clone());
        }
        stack.next().handle(envelope, stack)
    }
}

fn on_failure(message: &Object) -> Stamp {
    stamp(DispatchOnFailureStamp::new(Arc::clone(message)))
}

/// `new ChainStamp(...$messages)`.
fn chain(messages: &[&Object]) -> Stamp {
    let messages = messages.iter().map(|&message| Arc::clone(message));
    stamp(ChainStamp::new(messages).unwrap())
}

fn tenant(tenant: &str) -> Stamp {
    ValueStamp::propagated(TENANT, tenant)
}

/// `$bus->dispatch($message, $stamps)`.
#[track_caller]
fn dispatch(bus: &Arc<MessageBus>, message: &Object, stamps: Vec<Stamp>) -> Envelope {
    bus.dispatch(Arc::clone(message), stamps).unwrap()
}

/// The exception of `$bus->dispatch($message, $stamps)`.
#[track_caller]
fn dispatch_failing(
    class: &str,
    bus: &Arc<MessageBus>,
    message: &Object,
    stamps: Vec<Stamp>,
) -> Throwable {
    let error = bus
        .dispatch(Arc::clone(message), stamps)
        .expect_err("The failure of the message should have been reported.");
    assert_eq!(class, error.class());
    error
}

const HANDLER_FAILED: &str = HandlerFailedException::CLASS;
const DELAYED_FAILED: &str = DelayedMessageHandlingException::CLASS;

/// `$envelope->last(FailedMessageStamp::class)->getMessage()`.
fn failed_message(envelope: &Envelope) -> Object {
    let stamp = envelope.last_of::<FailedMessageStamp>(FailedMessageStamp::CLASS);
    Arc::clone(stamp.unwrap().get_message())
}

/// `assertSame($message, $envelope->last(FailedMessageStamp::class)->getMessage())`.
#[track_caller]
fn assert_failed_message(message: &Object, envelope: &Envelope) {
    assert!(Arc::ptr_eq(message, &failed_message(envelope)));
}

/// The class and the message of the last `ErrorDetailsStamp`.
fn error_details(envelope: &Envelope) -> Option<(String, String)> {
    let details = envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)?;
    let message = details.get_exception_message().to_string_lossy();
    Some((
        details.get_exception_class().to_owned(),
        message.into_owned(),
    ))
}

/// The error details of the failure of a handler.
fn handling_error(class: &str) -> (String, String) {
    ("RuntimeException".to_owned(), handling_failed(class))
}

fn last_bus_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<BusNameStamp>(BusNameStamp::CLASS)
        .map(|stamp| stamp.get_bus_name().to_owned())
}

fn original_receiver_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        .map(|stamp| stamp.get_original_receiver_name().to_owned())
}

fn sent(transport: &InMemoryTransport) -> Vec<Envelope> {
    transport.get_sent().unwrap()
}

fn rejected(transport: &InMemoryTransport) -> usize {
    transport.get_rejected().unwrap().len()
}

/// The first, the second and the third message.
fn messages() -> [Object; 3] {
    [dummy_message("first"), second_message(), third_message()]
}

#[test]
fn testFailureMessageIsDispatchedWhenASingleMessageFailsSynchronously() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], &[]);
    let [first, _, failure] = messages();

    dispatch_failing(HANDLER_FAILED, &bus, &first, vec![on_failure(&failure)]);

    test.assert_handled(&[&failure]);
    let envelope = test.failure_envelope();
    assert_failed_message(&first, &envelope);
    assert_eq!(
        Some(handling_error(DUMMY_MESSAGE)),
        error_details(&envelope)
    );
}

#[test]
fn testFailureMessageIsDispatchedOnceWhenASynchronousStepOfAChainFails() {
    let test = Test::new();
    let bus = test.create_bus(&[SECOND_MESSAGE], &[]);
    let [first, second, third] = messages();
    let failure = dummy_message("failure");

    let stamps = vec![chain(&[&second, &third]), on_failure(&failure)];
    dispatch_failing(DELAYED_FAILED, &bus, &first, stamps);

    test.assert_handled(&[&first, &failure]);
    assert_failed_message(&second, &test.failure_envelope());
}

#[test]
fn testFailureMessageIsDispatchedOnceWhenAnAsynchronousStepOfAChainFailsInAWorker() {
    let test = Test::new();
    let bus = test.create_bus(&[SECOND_MESSAGE], SECOND_IS_ASYNC);
    let [first, second, third] = messages();
    let failure = dummy_message("failure");

    let stamps = vec![chain(&[&second, &third]), on_failure(&failure)];
    dispatch(&bus, &first, stamps);

    test.assert_handled(&[&first]);
    assert_eq!(0, test.failure_envelopes().len());

    test.run_worker(&bus);

    test.assert_handled(&[&first, &failure]);
    let envelope = test.failure_envelope();
    assert_failed_message(&second, &envelope);
    assert_eq!(
        Some(handling_error(SECOND_MESSAGE)),
        error_details(&envelope)
    );
    assert_eq!(0, trust(&envelope).len());
    assert_eq!(1, rejected(&test.transport));
}

#[test]
fn testFailureMessageIsDispatchedOnceWhenAStepHandledInTheWorkerProcessFails() {
    let (test, failure_transport) = Test::with_failure_transport();
    let bus = test.create_bus(&[SECOND_MESSAGE], DUMMY_IS_ASYNC);
    let [first, second, failure] = messages();

    dispatch(&bus, &first, vec![chain(&[&second]), on_failure(&failure)]);
    test.run_schedule_worker(&bus);

    test.assert_handled(&[&first, &failure]);
    let envelope = test.failure_envelope();
    assert_failed_message(&second, &envelope);
    assert_eq!(
        Some(handling_error(SECOND_MESSAGE)),
        error_details(&envelope)
    );
    assert_eq!(0, sent(&failure_transport).len());
    assert_eq!(1, rejected(&test.transport));
}

/// A test with a mocked clock, two retries and a failure transport.
fn retrying() -> (Test, Arc<InMemoryTransport>, Arc<MockClock>) {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let (mut test, failure_transport) = Test::with_failure_transport();
    test.transport = in_memory(None, Some(&clock));
    test.retry_strategy = Some(retry_strategy(2, 0));
    (test, failure_transport, clock)
}

#[test]
fn testTheFailureMessageOfAStepHandledInTheWorkerProcessIsDispatchedOnceWhenTheMessageThatDispatchedItFailsForGood()
 {
    let (test, failure_transport, clock) = retrying();
    let bus = test.create_bus(&[SECOND_MESSAGE], DUMMY_IS_ASYNC);
    let [first, second, failure] = messages();

    let step = enveloped(Arc::clone(&second), vec![on_failure(&failure)]);
    dispatch(&bus, &first, vec![chain(&[&step])]);
    test.run_schedule_worker(&bus);
    clock.sleep(1.0).unwrap();
    test.run_schedule_worker(&bus);

    assert_eq!(0, test.failure_envelopes().len());

    clock.sleep(1.0).unwrap();
    test.run_schedule_worker(&bus);

    let mut attempted = test.state().attempted.clone();
    attempted.retain(|message| message.class() != DUMMY_MESSAGE);
    assert_same_messages(&[&second, &second, &second, &failure], &attempted);
    let envelope = test.failure_envelope();
    assert_failed_message(&second, &envelope);
    assert_eq!(
        Some(handling_error(SECOND_MESSAGE)),
        error_details(&envelope)
    );
    let sent = sent(&failure_transport);
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&first, sent[0].get_message()));
}

#[test]
fn testTheFailureMessageOfADelayedMessageIsDispatchedOnceWhenTheMessageThatDispatchedItFailsForGoodInAWorker()
 {
    let (test, failure_transport, clock) = retrying();
    let [first, second, failure] = messages();
    let delayed = Envelope::new(Arc::clone(&second), vec![on_failure(&failure)]);
    test.delays(&first, delayed);
    let bus = test.create_bus(&[SECOND_MESSAGE], DUMMY_IS_ASYNC);

    dispatch(&bus, &first, vec![]);
    test.run_worker(&bus);
    clock.sleep(1.0).unwrap();
    test.run_worker(&bus);

    assert_eq!(0, test.failure_envelopes().len());

    clock.sleep(1.0).unwrap();
    test.run_worker(&bus);

    test.assert_attempted(&[&first, &second, &first, &second, &first, &second, &failure]);
    assert_failed_message(&second, &test.failure_envelope());
    let sent = sent(&failure_transport);
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&first, sent[0].get_message()));
}

#[test]
fn testTheFailureMessageOfAChainStaysWhenTheMessageIsRetriedAfterItsNextStepCouldNotBeSent() {
    let (mut test, _, clock) = retrying();
    test.failure_transport = None;
    test.retry_strategy = Some(retry_strategy(1, 0));
    let flaky = in_memory(None, None);
    test.senders.set(
        "flaky",
        FlakySender::new(Arc::clone(&flaky) as _, 1, "The transport is unavailable."),
    );
    let routing: Routing<'_> = &[(DUMMY_MESSAGE, &["async"]), (SECOND_MESSAGE, &["flaky"])];
    let bus = test.create_bus(&[], routing);
    let [first, second, failure] = messages();

    dispatch(&bus, &first, vec![chain(&[&second]), on_failure(&failure)]);
    test.run_worker(&bus);
    clock.sleep(1.0).unwrap();
    test.run_worker(&bus);
    test.run_worker_of(&bus, 1, "flaky", &flaky);

    let failure_of = |envelope: &Envelope| {
        let stamp = envelope.last_of::<DispatchOnFailureStamp>(DispatchOnFailureStamp::CLASS);
        Arc::clone(stamp.unwrap().get_message())
    };
    let async_sent = sent(&test.transport);
    assert_eq!(2, async_sent.len());
    assert!(Arc::ptr_eq(&failure, &failure_of(&async_sent[1])));
    let flaky_sent = sent(&flaky);
    assert_eq!(1, flaky_sent.len());
    assert!(Arc::ptr_eq(&failure, &failure_of(&flaky_sent[0])));
    assert!(Arc::ptr_eq(&second, test.state().handled.last().unwrap()));
    assert_eq!(0, test.failure_envelopes().len());
}

/// A test whose first message delays the second one, which fails.
fn delaying(first: &Object, second: &Object, failure: &Object) -> (Test, Arc<MessageBus>) {
    let test = Test::new();
    let delayed = Envelope::new(Arc::clone(second), vec![on_failure(failure)]);
    test.delays(first, delayed);
    let bus = test.create_bus(&[SECOND_MESSAGE], &[]);
    (test, bus)
}

#[test]
fn testTheFailureMessageOfADelayedMessageIsDispatchedOnceAndTheCallerGetsItsFailure() {
    let [first, second, failure] = messages();
    let (test, bus) = delaying(&first, &second, &failure);

    dispatch_failing(DELAYED_FAILED, &bus, &first, vec![]);

    test.assert_handled(&[&first, &failure]);
    let envelope = test.failure_envelope();
    assert_failed_message(&second, &envelope);
    assert_eq!(
        Some(handling_error(SECOND_MESSAGE)),
        error_details(&envelope)
    );
    assert_eq!(Some("the_bus"), last_bus_name(&envelope).as_deref());
}

#[test]
fn testTheFailureMessageOfADelayedMessageIsDispatchedBeforeTheOneOfTheMessageThatDispatchedIt() {
    let [first, second, second_failure] = messages();
    let first_failure = dummy_message("failure");
    let (test, bus) = delaying(&first, &second, &second_failure);

    dispatch_failing(
        DELAYED_FAILED,
        &bus,
        &first,
        vec![on_failure(&first_failure)],
    );

    test.assert_handled(&[&first, &second_failure, &first_failure]);
    let envelopes = test.failure_envelopes();
    let failed: Vec<_> = envelopes.iter().map(failed_message).collect();
    assert_same_messages(&[&second, &first], &failed);
    let class = |envelope| error_details(envelope).unwrap().0;
    assert_eq!("RuntimeException", class(&envelopes[0]));
    assert_eq!(DELAYED_FAILED, class(&envelopes[1]));
}

#[test]
fn testTheDelayedMessagesOfAFailureMessageAreHandled() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], &[]);
    let [first, next, failure] = messages();

    let with_chain = enveloped(Arc::clone(&failure), vec![chain(&[&next])]);
    dispatch_failing(HANDLER_FAILED, &bus, &first, vec![on_failure(&with_chain)]);

    test.assert_handled(&[&failure, &next]);
}

/// The failure envelope is caused by `failed` and in the same flow.
#[track_caller]
fn assert_caused_by(failed: &Envelope, envelope: &Envelope) {
    assert!(message_id(failed).is_some());
    assert_eq!(message_id(failed), causation_id(envelope));
    assert!(correlation_id(failed).is_some());
    assert_eq!(correlation_id(failed), correlation_id(envelope));
}

fn handler_failed(error: &Throwable) -> &HandlerFailedException {
    downcast::<HandlerFailedException>(error).unwrap()
}

#[test]
fn testTheFailureMessageCarriesTheFlowContextOfTheMessageThatFailed() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], &[]);
    let [first, _, failure] = messages();

    let error = dispatch_failing(HANDLER_FAILED, &bus, &first, vec![on_failure(&failure)]);

    let failed = handler_failed(&error).get_envelope();
    assert_caused_by(failed, &test.failure_envelope());
}

#[test]
fn testTheFailureMessageCarriesTheFlowContextOfTheMessageThatFailedInAWorker() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_ASYNC);
    let [first, _, failure] = messages();

    let sent = dispatch(&bus, &first, vec![tenant("acme"), on_failure(&failure)]);
    test.run_worker(&bus);

    let envelope = test.failure_envelope();
    assert_caused_by(&sent, &envelope);
    assert_eq!(vec!["acme"], stamp_values(&envelope, TENANT));
}

#[test]
fn testTheFailureMessageKeepsThePropagatedStampsItCarries() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_ASYNC);
    let failure = enveloped(third_message(), vec![tenant("own")]);

    let stamps = vec![tenant("acme"), on_failure(&failure)];
    dispatch(&bus, &dummy_message("first"), stamps);
    test.run_worker(&bus);

    let envelope = test.failure_envelope();
    assert_eq!(vec!["own"], stamp_values(&envelope, TENANT));
}

#[test]
fn testTheFailureMessageOfADelayedMessageNamesTheDelayedMessageAsItsCause() {
    let [first, second, failure] = messages();
    let (test, bus) = delaying(&first, &second, &failure);

    let error = dispatch_failing(DELAYED_FAILED, &bus, &first, vec![]);

    let error = downcast::<DelayedMessageHandlingException>(&error).unwrap();
    let wrapped = error.get_wrapped_exceptions(Some(HANDLER_FAILED), false);
    let delayed = handler_failed(&wrapped[0].1).get_envelope();
    assert_caused_by(delayed, &test.failure_envelope());
}

#[test]
fn testFailureMessageIsUntrustedWhenTheMessageThatFailedInAWorkerIs() {
    let mut test = Test::new();
    test.transport = in_memory(Some(Arc::new(PhpSerializer::new())), None);
    let bus = test.create_bus(&[SECOND_MESSAGE], SECOND_IS_ASYNC);

    dispatch(&bus, &second_message(), vec![on_failure(&third_message())]);
    test.run_worker(&bus);

    assert_eq!(vec![false], trust(&test.failure_envelope()));
}

#[test]
fn testFailureMessageIsUntrustedWhenTheMessageThatFailedSynchronouslyIs() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], &[]);
    let [first, _, failure] = messages();

    let stamps = vec![stamp(TrustStamp::untrusted()), on_failure(&failure)];
    dispatch_failing(HANDLER_FAILED, &bus, &first, stamps);

    assert_eq!(vec![false], trust(&test.failure_envelope()));
}

#[test]
fn testFailureMessageTravelsThroughATransportUsingTheSymfonySerializer() {
    let mut test = Test::new();
    test.transport = in_memory(Some(Arc::new(Serializer::create().unwrap())), None);
    let routing: Routing<'_> = &[(DUMMY_MESSAGE, &["async"]), (THIRD_MESSAGE, &["async"])];
    let bus = test.create_bus(&[DUMMY_MESSAGE], routing);
    let first = object(&DUMMY, &[("message", "first")]);
    let failure = enveloped(object(&THIRD, &[]), vec![stamp(DelayStamp::new(0))]);

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker_of(&bus, 2, "async", &test.transport);

    assert_equal_messages(&[(THIRD_MESSAGE, "")], &test.state().handled);
    let mut received = test.failure_envelopes();
    received.retain(|envelope| envelope.last(ReceivedStamp::CLASS).is_some());
    assert_eq!(1, received.len());
    assert_equal_messages(&[(DUMMY_MESSAGE, "first")], &[failed_message(&received[0])]);
    assert_eq!(
        Some(handling_error(DUMMY_MESSAGE)),
        error_details(&received[0])
    );
}

/// A test whose synchronous transport has this number of retries and this
/// failure transport.
fn synchronous(max_retries: i64) -> (Test, Arc<InMemoryTransport>) {
    let failure_transport = in_memory(None, None);
    let mut test = Test::new();
    let strategy = MultiplierRetryStrategy::new(max_retries, 0, 1.0, 0, 0.1).unwrap();
    test.sync_retry_strategy = Some(Arc::new(strategy));
    test.sync_failure_sender = Some(Arc::clone(&failure_transport) as Sender);
    (test, failure_transport)
}

#[test]
fn testFailureMessageTakesThePlaceOfTheFailureTransportOfASynchronousTransport() {
    let (test, failure_transport) = synchronous(2);
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_SYNC);
    let [first, _, failure] = messages();

    let envelope = dispatch(&bus, &first, vec![on_failure(&failure)]);

    assert_eq!(None, original_receiver_name(&envelope));
    assert_eq!(
        Some(handling_error(DUMMY_MESSAGE)),
        error_details(&envelope)
    );
    assert_eq!(0, sent(&failure_transport).len());
    test.assert_attempted(&[&first, &first, &first, &failure]);
    let envelope = test.failure_envelope();
    assert_failed_message(&first, &envelope);
    assert_eq!(
        Some(handling_error(DUMMY_MESSAGE)),
        error_details(&envelope)
    );
    assert_eq!(Some("the_bus"), last_bus_name(&envelope).as_deref());
    assert_eq!(0, trust(&envelope).len());
}

#[test]
fn testASynchronousTransportSendsTheMessageToItsFailureTransportWhenItsFailureMessageCannotBeDispatched()
 {
    let (mut test, failure_transport) = synchronous(0);
    test.sync_retry_strategy = None;
    let bus = test.create_bus(&[DUMMY_MESSAGE, THIRD_MESSAGE], DUMMY_IS_SYNC);
    let [first, _, failure] = messages();

    let envelope = dispatch(&bus, &first, vec![on_failure(&failure)]);

    assert_eq!(Some("sync"), original_receiver_name(&envelope).as_deref());
    let sent = sent(&failure_transport);
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&first, sent[0].get_message()));
    test.assert_attempted(&[&first, &failure]);
    test.failure_envelope();
    assert_eq!(vec![Value::from(THIRD_MESSAGE)], test.failure_classes());
}

#[test]
fn testFailureMessageTakesThePlaceOfTheFailureTransportWhenAStepOfAChainFailsInASynchronousTransport()
 {
    let (mut test, failure_transport) = synchronous(0);
    test.sync_retry_strategy = None;
    let bus = test.create_bus(&[SECOND_MESSAGE], DUMMY_IS_SYNC);
    let [first, second, failure] = messages();

    let stamps = vec![chain(&[&second]), on_failure(&failure)];
    let envelope = dispatch(&bus, &first, stamps);

    assert_eq!(None, error_details(&envelope));
    test.assert_attempted(&[&first, &second, &failure]);
    assert_failed_message(&second, &test.failure_envelope());
    assert_eq!(0, sent(&failure_transport).len());
}

#[test]
fn testFailureMessageIsDispatchedOnceWhenASynchronousTransportGivesUp() {
    let (mut test, _) = synchronous(2);
    test.sync_failure_sender = None;
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_SYNC);
    let [first, _, failure] = messages();

    dispatch_failing(HANDLER_FAILED, &bus, &first, vec![on_failure(&failure)]);

    test.assert_attempted(&[&first, &first, &first, &failure]);
    assert_failed_message(&first, &test.failure_envelope());
}

#[test]
fn testFailureMessageIsDispatchedAndTheMessageDroppedWithoutAFailureTransportInAWorker() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_ASYNC);
    let [first, _, failure] = messages();

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker(&bus);

    test.assert_attempted(&[&first, &failure]);
    test.failure_envelope();
    assert_eq!(1, rejected(&test.transport));
    assert_eq!(0, test.transport.get(None).unwrap().len());
}

#[test]
fn testFailureMessageTakesThePlaceOfTheFailureTransportInAWorker() {
    let (test, failure_transport) = Test::with_failure_transport();
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_ASYNC);
    let [first, _, failure] = messages();

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker(&bus);

    test.assert_attempted(&[&first, &failure]);
    assert_failed_message(&first, &test.failure_envelope());
    assert_eq!(1, rejected(&test.transport));
    assert_eq!(0, sent(&failure_transport).len());
}

#[test]
fn testAFailureMessageChosenByAnUnverifiedMessageCannotReachAHandlerThatRequiresASignature() {
    let (mut test, failure_transport) = Test::with_failure_transport();
    test.transport = in_memory(Some(Arc::new(PhpSerializer::new())), None);
    let bus = test.create_bus(&[DUMMY_MESSAGE, SECOND_MESSAGE], SECOND_IS_ASYNC);
    let command = dummy_command();

    dispatch_failing(
        HANDLER_FAILED,
        &bus,
        &dummy_message("in-process"),
        vec![on_failure(&command)],
    );

    // a failure message dispatched in this process is trusted
    test.assert_handled(&[&command]);

    test.state().handled.clear();
    test.state().attempted.clear();
    dispatch(&bus, &second_message(), vec![on_failure(&dummy_command())]);
    test.run_worker(&bus);

    assert_equal_messages(&[(SECOND_MESSAGE, "")], &test.state().attempted);
    assert_eq!(vec![Value::from(DUMMY_COMMAND)], test.failure_classes());
    assert_eq!(1, sent(&failure_transport).len());
}

#[test]
fn testTheMessageIsSentToTheFailureTransportWhenItsFailureMessageCannotBeDispatchedInAWorker() {
    let (test, failure_transport) = Test::with_failure_transport();
    let bus = test.create_bus(&[DUMMY_MESSAGE, THIRD_MESSAGE], DUMMY_IS_ASYNC);
    let [first, _, failure] = messages();

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker(&bus);

    test.assert_attempted(&[&first, &failure]);
    assert_eq!(vec![Value::from(THIRD_MESSAGE)], test.failure_classes());
    let sent = sent(&failure_transport);
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&first, sent[0].get_message()));
    assert_eq!(Some("async"), original_receiver_name(&sent[0]).as_deref());
}

#[test]
fn testAFailureMessageSentToAFailureTransportByItsSynchronousTransportCountsAsDispatched() {
    let (mut test, failure_transport) = Test::with_failure_transport();
    test.sync_failure_sender = Some(Arc::clone(&failure_transport) as Sender);
    let routing: Routing<'_> = &[(DUMMY_MESSAGE, &["async"]), (THIRD_MESSAGE, &["sync"])];
    let bus = test.create_bus(&[DUMMY_MESSAGE, THIRD_MESSAGE], routing);
    let [first, _, failure] = messages();

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker(&bus);

    test.assert_attempted(&[&first, &failure]);
    assert_eq!(0, test.failure_classes().len());
    let sent = sent(&failure_transport);
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&failure, sent[0].get_message()));
}

#[test]
fn testTheFailureMessageIsDispatchedOnceWhenTheFailureTransportIsConsumedAfterwards() {
    let (test, failure_transport) = Test::with_failure_transport();
    let bus = test.create_bus(&[DUMMY_MESSAGE], DUMMY_IS_ASYNC);
    let [first, _, failure] = messages();

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker(&bus);
    test.run_worker_of(&bus, 1, "failed", &failure_transport);

    test.assert_handled(&[&failure]);
    test.failure_envelope();
}

#[test]
fn testTheFailureMessageIsDispatchedWhenAMessageRetriedFromTheFailureTransportFailsAgain() {
    let (test, failure_transport) = Test::with_failure_transport();
    let bus = test.create_bus(&[DUMMY_MESSAGE, THIRD_MESSAGE], DUMMY_IS_ASYNC);
    let [first, _, failure] = messages();

    dispatch(&bus, &first, vec![on_failure(&failure)]);
    test.run_worker(&bus);

    assert_eq!(1, sent(&failure_transport).len());
    test.assert_handled(&[]);

    test.state().failing = vec![DUMMY_MESSAGE];
    test.run_worker_of(&bus, 1, "failed", &failure_transport);

    test.assert_attempted(&[&first, &failure, &first, &failure]);
    test.assert_handled(&[&failure]);
    assert_failed_message(&first, &test.failure_envelopes()[1]);
    assert_eq!(1, sent(&failure_transport).len());
    assert_eq!(1, rejected(&failure_transport));
    assert_eq!(0, failure_transport.get(None).unwrap().len());
}

#[test]
fn testFailureMessageTakesThePlaceOfTheFailureTransportWhenAStepOfAChainFailsInAWorker() {
    let (test, failure_transport) = Test::with_failure_transport();
    let bus = test.create_bus(&[SECOND_MESSAGE], SECOND_IS_ASYNC);
    let [first, second, third] = messages();
    let failure = dummy_message("failure");

    let stamps = vec![chain(&[&second, &third]), on_failure(&failure)];
    dispatch(&bus, &first, stamps);
    test.run_worker(&bus);
    test.run_worker_of(&bus, 1, "failed", &failure_transport);

    test.assert_attempted(&[&first, &second, &failure]);
    assert_failed_message(&second, &test.failure_envelope());
    assert_eq!(0, sent(&failure_transport).len());
}

#[test]
fn testNothingIsDispatchedWhenTheChainSucceeds() {
    let test = Test::new();
    let bus = test.create_bus(&[], SECOND_IS_ASYNC);
    let [first, second, third] = messages();

    let failure = dummy_message("failure");
    let stamps = vec![chain(&[&second, &third]), on_failure(&failure)];
    dispatch(&bus, &first, stamps);
    test.run_worker_of(&bus, 2, "async", &test.transport);

    test.assert_handled(&[&first, &second, &third]);
    assert_eq!(0, test.failure_envelopes().len());
}

#[test]
fn testAFailingFailureMessageDoesNotLoopAndDoesNotHideTheOriginalFailure() {
    let test = Test::new();
    let bus = test.create_bus(&[DUMMY_MESSAGE, SECOND_MESSAGE], &[]);
    let [first, failure, _] = messages();

    let error = dispatch_failing(HANDLER_FAILED, &bus, &first, vec![on_failure(&failure)]);

    let failed = handler_failed(&error);
    assert!(Arc::ptr_eq(&first, failed.get_envelope().get_message()));
    let previous = error.previous().unwrap();
    assert_eq!(
        handling_failed(DUMMY_MESSAGE),
        previous.message().to_string_lossy()
    );
    test.assert_attempted(&[&first, &failure]);
    test.assert_handled(&[]);
    test.failure_envelope();
}
