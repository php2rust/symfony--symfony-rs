//! Upstream: symfony/messenger Tests/ChainIntegrationTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::event_listener::{
    SendFailedMessageForRetryListener, StopWorkerOnIdleListener,
};
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, thrown,
};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    AddBusNameStampMiddleware, ChainMiddleware, DispatchAfterCurrentBusMiddleware,
    FailedMessageProcessingMiddleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::retry::RetryStrategyInterface;
use php2rs_rustfony_messenger::stamp::{
    ChainStamp, DelayStamp, HandlerArgumentsStamp, RedeliveryStamp, Stamp, TransportNamesStamp,
    stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::outbox_sender::OutboxSender;
use php2rs_rustfony_messenger::transport::receiver::{
    ListableReceiverInterface as _, ReceiverInterface as _,
};
use php2rs_rustfony_messenger::transport::sender::{SenderInterface as _, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, Serializer, SerializerInterface, SigningSerializer,
};
use php2rs_rustfony_messenger::transport::sync::SyncTransport;
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface, RoutableMessageBus};
use symfony_clock::MockClock;
use symfony_event_dispatcher::EventDispatcher;

use crate::harness::{
    DUMMY_COMMAND, FlakySender, assert_equal_messages, assert_same_messages, dummy_command,
    in_memory, retry_strategy, run_worker, subscribe,
};
use crate::php_serializer_test::load_fixtures;
use crate::serializer_test::{DUMMY, SECOND, object};
use crate::support::{
    DUMMY_MESSAGE, Late, LateSenders, SECOND_MESSAGE, THIRD_MESSAGE, dummy_message, enveloped,
    handle_middleware, second_message, senders_map, third_message,
};

const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// What the handlers did.
#[derive(Default)]
struct Handled {
    messages: Vec<Object>,
    arguments: Vec<Vec<Value>>,
    /// The number of times the handler of each message class throws
    /// before it succeeds.
    failures: Vec<(&'static str, usize)>,
}

struct Test {
    state: Arc<Mutex<Handled>>,
    clock: Arc<MockClock>,
    receivers: Vec<(&'static str, Arc<InMemoryTransport>)>,
    senders: Arc<LateSenders>,
    retry_strategies: Arc<Late<dyn RetryStrategyInterface>>,
    transport: Arc<InMemoryTransport>,
}

impl Test {
    /// `setUp()`.
    fn new() -> Self {
        load_fixtures();
        let clock = Arc::new(MockClock::new("now", None).unwrap());
        let mut test = Self {
            state: Arc::default(),
            transport: in_memory(None, Some(&clock)),
            clock,
            receivers: Vec::new(),
            senders: Arc::default(),
            retry_strategies: Arc::default(),
        };
        test.set_transport(None);
        test
    }

    /// `$this->transport = $this->addTransport('async', $serializer)`.
    fn set_transport(&mut self, serializer: Option<Arc<dyn SerializerInterface>>) {
        self.transport = self.add_transport("async", serializer);
    }

    fn add_transport(
        &mut self,
        name: &'static str,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Arc<InMemoryTransport> {
        let transport = in_memory(serializer, Some(&self.clock));
        self.receivers.retain(|(receiver, _)| *receiver != name);
        self.receivers.push((name, Arc::clone(&transport)));
        self.senders.set(name, Arc::clone(&transport) as _);
        self.retry_strategies.set(name, retry_strategy(3, 1000));
        transport
    }

    fn fails_once(&self, class: &'static str) {
        self.state.lock().unwrap().failures.push((class, 1));
    }

    fn create_bus(&self, routing: &[(&str, &[&str])]) -> Arc<MessageBus> {
        self.create_bus_in(routing, &Arc::default())
    }

    fn create_bus_in(
        &self,
        routing: &[(&str, &[&str])],
        buses: &Arc<Late<dyn MessageBusInterface>>,
    ) -> Arc<MessageBus> {
        let handler = |options| {
            let state = Arc::clone(&self.state);
            HandlerDescriptor::closure(move |arguments| handle(&state, arguments), options)
        };
        let routing = senders_map(routing);
        let locator = Arc::new(SendersLocator::new(routing, Arc::clone(&self.senders) as _));
        let routable = RoutableMessageBus::new(Arc::clone(buses) as _, None);
        let bus = Arc::new(MessageBus::new(vec![
            Arc::new(AddBusNameStampMiddleware::new("the_bus")),
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
            Arc::new(FailedMessageProcessingMiddleware::new(None)),
            Arc::new(SendMessageMiddleware::new(
                Arc::clone(&locator) as _,
                None,
                true,
            )),
            Arc::new(ChainMiddleware::new(Arc::new(routable), locator)),
            handle_middleware(vec![
                (DUMMY_MESSAGE, vec![handler(PhpArray::new())]),
                (SECOND_MESSAGE, vec![handler(PhpArray::new())]),
                (THIRD_MESSAGE, vec![handler(PhpArray::new())]),
                (DUMMY_COMMAND, vec![handler(php_array!["sign" => true])]),
            ]),
        ]));
        buses.set("the_bus", Arc::clone(&bus) as _);
        bus
    }

    fn run_worker(&self, bus: &Arc<MessageBus>, transport_name: &str) {
        let dispatcher = Arc::new(EventDispatcher::new());
        subscribe(
            &dispatcher,
            SendFailedMessageForRetryListener::new(
                Arc::clone(&self.senders) as _,
                Arc::clone(&self.retry_strategies) as _,
            ),
        );
        subscribe(&dispatcher, StopWorkerOnIdleListener::new(None));
        let receivers = self.receivers.iter();
        let mut receiver = receivers.filter(|(name, _)| *name == transport_name);
        run_worker(
            transport_name,
            Arc::clone(&receiver.next().unwrap().1) as _,
            Arc::clone(bus) as _,
            &dispatcher,
            Some(&self.clock),
        );
    }

    fn handled(&self) -> Vec<Object> {
        self.state.lock().unwrap().messages.clone()
    }

    /// `$this->clock->sleep(2)`.
    fn sleep(&self) {
        self.clock.sleep(2.0).unwrap();
    }
}

/// The handler of every message.
fn handle(
    state: &Mutex<Handled>,
    arguments: &[Value],
) -> php2rs_rustfony_messenger::exception::Result<Value> {
    let [Value::Object(message), arguments @ ..] = arguments else {
        panic!("no message");
    };
    let mut state = state.lock().unwrap();
    let class = message.class();
    if let Some((_, failures)) = state
        .failures
        .iter_mut()
        .find(|(failing, failures)| *failing == class && *failures > 0)
    {
        *failures -= 1;
        return Err(thrown(
            "RuntimeException",
            format!("Handling \"{class}\" failed."),
        ));
    }
    state.messages.push(Arc::clone(message));
    state.arguments.push(arguments.to_vec());
    Ok(Value::Null)
}

/// `new ChainStamp(...$messages)`.
fn chain(messages: impl IntoIterator<Item = Object>) -> Stamp {
    stamp(ChainStamp::new(messages).unwrap())
}

/// `$bus->dispatch($message, $stamps)`.
fn dispatch(bus: &Arc<MessageBus>, message: &Object, stamps: Vec<Stamp>) {
    bus.dispatch(Arc::clone(message), stamps).unwrap();
}

fn count(envelopes: &php2rs_rustfony_messenger::exception::Result<Vec<Envelope>>) -> usize {
    envelopes.as_ref().unwrap().len()
}

/// The first, the second and the third message.
fn steps() -> [Object; 3] {
    [dummy_message("first"), second_message(), third_message()]
}

#[test]
fn testSynchronousChainIsHandledInOrderWithinTheDispatchCall() {
    let test = Test::new();
    let bus = test.create_bus(&[]);
    let [first, second, third] = steps();

    let next = [Arc::clone(&second), Arc::clone(&third)];
    let envelope = ChainStamp::envelope(Arc::clone(&first), next);
    dispatch(&bus, &envelope.into_object(), vec![]);

    assert_same_messages(&[&first, &second, &third], &test.handled());
    assert_eq!(0, count(&test.transport.get_sent()));
}

#[test]
fn testChainContinuesAfterAnAsynchronousStep() {
    let test = Test::new();
    let bus = test.create_bus(&[(SECOND_MESSAGE, &["async"])]);
    let [first, second, third] = steps();

    let next = chain([Arc::clone(&second), Arc::clone(&third)]);
    dispatch(&bus, &first, vec![next]);

    assert_same_messages(&[&first], &test.handled());
    let sent = test.transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&second, sent[0].get_message()));
    let rest = sent[0].last_of::<ChainStamp>(ChainStamp::CLASS).unwrap();
    assert_same_messages(&[&third], rest.get_messages());

    test.run_worker(&bus, "async");

    assert_same_messages(&[&first, &second, &third], &test.handled());
    assert_eq!(2, count(&test.transport.get_acknowledged()));
    assert_eq!(0, count(&test.transport.get(None)));
}

#[test]
fn testChainTravelsThroughATransportThatUsesTheSymfonySerializer() {
    let mut test = Test::new();
    test.set_transport(Some(Arc::new(Serializer::create().unwrap())));
    let bus = test.create_bus(&[(DUMMY_MESSAGE, &["async"])]);
    let delayed = enveloped(
        object(&DUMMY, &[("message", "third")]),
        vec![stamp(DelayStamp::new(1000))],
    );

    let envelope = ChainStamp::envelope(
        object(&DUMMY, &[("message", "first")]),
        [object(&SECOND, &[]), delayed],
    );
    dispatch(&bus, &envelope.into_object(), vec![]);
    test.run_worker(&bus, "async");
    test.sleep();
    test.run_worker(&bus, "async");

    assert_equal_messages(
        &[
            (DUMMY_MESSAGE, "first"),
            (SECOND_MESSAGE, ""),
            (DUMMY_MESSAGE, "third"),
        ],
        &test.handled(),
    );
    assert_eq!(0, count(&test.transport.get(None)));
}

#[test]
fn testNothingIsDispatchedWhenTheFirstStepFails() {
    let test = Test::new();
    test.fails_once(DUMMY_MESSAGE);
    let bus = test.create_bus(&[(SECOND_MESSAGE, &["async"])]);
    let [first, second, third] = steps();

    let error = bus
        .dispatch(first, vec![chain([second, third])])
        .expect_err("The failure of the first step should have been reported.");

    assert_eq!(HandlerFailedException::CLASS, error.class());
    assert_eq!(0, test.handled().len());
    assert_eq!(0, count(&test.transport.get_sent()));
}

#[test]
fn testChainStopsWhenASynchronousStepFails() {
    let test = Test::new();
    test.fails_once(SECOND_MESSAGE);
    let bus = test.create_bus(&[]);
    let [first, second, third] = steps();

    let error = bus
        .dispatch(Arc::clone(&first), vec![chain([second, third])])
        .expect_err("The failure of the second step should have been reported.");

    assert_eq!(DelayedMessageHandlingException::CLASS, error.class());
    assert_eq!(
        HandlerFailedException::CLASS,
        error.previous().unwrap().class()
    );
    assert_same_messages(&[&first], &test.handled());
}

#[test]
fn testAStepWithoutRouteIsSentToTheTransportThePreviousStepCameFromAndRetriedOnItsOwn() {
    let test = Test::new();
    test.fails_once(SECOND_MESSAGE);
    let bus = test.create_bus(&[(DUMMY_MESSAGE, &["async"])]);
    let [first, second, third] = steps();

    let next = chain([Arc::clone(&second), Arc::clone(&third)]);
    dispatch(&bus, &first, vec![next]);
    test.run_worker(&bus, "async");

    assert_same_messages(&[&first], &test.handled());
    let retried = test.transport.all(None).unwrap();
    assert_eq!(1, retried.len());
    assert!(Arc::ptr_eq(&second, retried[0].get_message()));
    assert_eq!(
        1,
        RedeliveryStamp::get_retry_count_from_envelope(&retried[0])
    );

    test.sleep();
    test.run_worker(&bus, "async");

    assert_same_messages(&[&first, &second, &third], &test.handled());
    assert_eq!(0, count(&test.transport.all(None)));
}

#[test]
fn testTheChainContinuesWhenTheMessageIsRetriedAfterItsNextStepCouldNotBeSent() {
    let mut test = Test::new();
    let flaky = test.add_transport("flaky", None);
    test.senders.set(
        "flaky",
        FlakySender::new(Arc::clone(&flaky) as _, 1, "The transport is unavailable."),
    );
    let bus = test.create_bus(&[(DUMMY_MESSAGE, &["async"]), (SECOND_MESSAGE, &["flaky"])]);
    let [first, second, _] = steps();

    dispatch(&bus, &first, vec![chain([Arc::clone(&second)])]);
    test.run_worker(&bus, "async");

    assert_same_messages(&[&first], &test.handled());
    let retried = test.transport.all(None).unwrap();
    assert_eq!(1, retried.len());
    assert!(Arc::ptr_eq(&first, retried[0].get_message()));

    test.sleep();
    test.run_worker(&bus, "async");
    test.run_worker(&bus, "flaky");

    assert!(Arc::ptr_eq(&second, test.handled().last().unwrap()));
    assert_eq!(0, count(&test.transport.all(None)));
    assert_eq!(0, count(&flaky.all(None)));
}

#[test]
fn testAStepWithoutRouteIsSentToTheSynchronousTransportThePreviousStepCameFrom() {
    let test = Test::new();
    test.fails_once(SECOND_MESSAGE);
    let buses: Arc<Late<dyn MessageBusInterface>> = Arc::default();
    let routable = RoutableMessageBus::new(Arc::clone(&buses) as _, None);
    let sync = SyncTransport::new(Arc::new(routable)).with_retry_strategy(retry_strategy(1, 0));
    test.senders.set("sync", Arc::new(sync));
    let bus = test.create_bus_in(&[(DUMMY_MESSAGE, &["sync"])], &buses);
    let [first, second, _] = steps();

    dispatch(&bus, &first, vec![chain([Arc::clone(&second)])]);

    assert_same_messages(&[&first, &second], &test.handled());
}

#[test]
fn testTheChainStartsWhereTheMessageIsHandledAndNotWhereItIsRelayed() {
    let mut test = Test::new();
    let outbox = test.add_transport("outbox", None);
    let sender = OutboxSender::new(
        Arc::clone(&test.transport) as _,
        Arc::clone(&outbox) as _,
        "async",
        "outbox",
        None,
    );
    test.senders.set("async", Arc::new(sender));
    let bus = test.create_bus(&[(DUMMY_MESSAGE, &["async"])]);
    let [first, second, _] = steps();

    dispatch(&bus, &first, vec![chain([Arc::clone(&second)])]);
    test.run_worker(&bus, "outbox");

    assert_eq!(0, test.handled().len());
    assert_eq!(0, count(&outbox.all(None)));

    test.run_worker(&bus, "async");

    assert_same_messages(&[&first], &test.handled());
    // the next step is sent to the transport of the previous one, through its outbox
    let stored = outbox.all(None).unwrap();
    assert_eq!(1, stored.len());
    assert!(Arc::ptr_eq(&second, stored[0].get_message()));

    test.run_worker(&bus, "outbox");
    test.run_worker(&bus, "async");

    assert_same_messages(&[&first, &second], &test.handled());
}

#[test]
fn testTheNextStepOfAnUntrustedStepIsRefusedByASigningTransport() {
    let mut test = Test::new();
    test.set_transport(Some(Arc::new(PhpSerializer::new())));
    let signing =
        SigningSerializer::new(Arc::new(PhpSerializer::new()), "signing-key", None, false);
    let signed = test.add_transport("signed", Some(Arc::new(signing.unwrap())));
    let bus = test.create_bus(&[(DUMMY_MESSAGE, &["async"]), (SECOND_MESSAGE, &["signed"])]);

    let no_transport = stamp(TransportNamesStamp::new(Vec::<String>::new()));
    dispatch(
        &bus,
        &dummy_message("trusted"),
        vec![chain([second_message()]), no_transport],
    );
    // a step dispatched in this process is trusted
    let step = signed.get(None).unwrap();
    assert_eq!(SECOND_MESSAGE, step[0].message_class());
    signed.reset();

    dispatch(
        &bus,
        &dummy_message("received"),
        vec![chain([second_message()])],
    );
    test.run_worker(&bus, "async");

    let refused = signed.get(None).unwrap();
    assert_eq!(DECODING_FAILED, refused[0].message_class());
    let failure = crate::php_serializer_test::decoding_failure(&refused[0]).unwrap();
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException",
        php2rs_rustfony_messenger::exception::ThrowableInterface::previous(&failure)
            .unwrap()
            .class()
    );
}

/// `new Envelope($command, [new TransportNamesStamp(['sync'])])`.
fn to_sync(command: Object) -> Object {
    enveloped(command, vec![stamp(TransportNamesStamp::new(["sync"]))])
}

#[test]
fn testAStepChosenByAnUnverifiedMessageCannotReachAHandlerThatRequiresASignature() {
    let mut test = Test::new();
    test.set_transport(Some(Arc::new(PhpSerializer::new())));
    let bus = test.create_bus(&[]);
    let sync = SyncTransport::new(Arc::clone(&bus) as _);
    test.senders.set("sync", Arc::new(sync));
    let trusted = dummy_message("trusted");
    let command = dummy_command();

    dispatch(&bus, &trusted, vec![chain([to_sync(Arc::clone(&command))])]);

    // a step dispatched in this process is trusted
    assert_same_messages(&[&trusted, &command], &test.handled());

    test.state.lock().unwrap().messages.clear();
    let stamps = vec![chain([to_sync(dummy_command())])];
    test.transport
        .send(Envelope::new(dummy_message("received"), stamps))
        .unwrap();
    test.run_worker(&bus, "async");

    assert_equal_messages(&[(DUMMY_MESSAGE, "received")], &test.handled());
}

#[test]
fn testTheForgedNonSendableStampsOfAStepAreNotDispatched() {
    let mut test = Test::new();
    test.set_transport(Some(Arc::new(PhpSerializer::new())));
    let bus = test.create_bus(&[]);
    let arguments = PhpArray::list([Value::from("forged")]);
    let step = enveloped(
        second_message(),
        vec![stamp(HandlerArgumentsStamp::new(arguments))],
    );
    // the object without its constructor, with this property
    let mut properties = PhpArray::new();
    properties.insert(
        format!("\0{}\0messages", ChainStamp::CLASS),
        Value::Array(PhpArray::list([Value::Object(step)])),
    );
    let forged = stamp(ChainStamp::from_properties(&properties).unwrap());

    test.transport
        .send(Envelope::new(dummy_message("first"), vec![forged]))
        .unwrap();
    test.run_worker(&bus, "async");

    assert_equal_messages(
        &[(DUMMY_MESSAGE, "first"), (SECOND_MESSAGE, "")],
        &test.handled(),
    );
    let state = test.state.lock().unwrap();
    assert_eq!(2, state.arguments.len());
    assert!(state.arguments.iter().all(Vec::is_empty));
}
