//! Upstream: symfony/messenger Tests/InteropSerializerIntegrationTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event_listener::{
    AddErrorDetailsStampListener, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener, StopWorkerOnIdleListener,
    StopWorkerOnMessageLimitListener,
};
use php2rs_rustfony_messenger::exception::{ExceptionClass, thrown};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::middleware::{
    AddBusNameStampMiddleware, DecodeFailedMessageMiddleware, FailedMessageProcessingMiddleware,
    FlowContextMiddleware, Middleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::retry::RetryStrategyInterface;
use php2rs_rustfony_messenger::stamp::{
    ErrorDetailsStamp, ReceivedStamp, RedeliveryStamp, SentToFailureTransportStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::outbox_sender::OutboxSender;
use php2rs_rustfony_messenger::transport::receiver::ListableReceiverInterface as _;
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::{
    InteropSerializer, Serializer, SerializerInterface,
};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface, RoutableMessageBus};
use symfony_event_dispatcher::EventDispatcher;

use crate::harness::{
    assert_equal_messages, correlation_id, in_memory, message_id, retry_strategy, run_worker,
    subscribe,
};
use crate::serializer_test::{dummy, stamp_header};
use crate::support::{
    DUMMY_MESSAGE, RecordingMiddleware, StubSerializer, handle_middleware, senders_map,
};

/// `$this->attempts`.
type Attempts = Arc<Mutex<Vec<Object>>>;

fn attempts(attempts: &Attempts) -> Vec<Object> {
    attempts.lock().unwrap().clone()
}

fn serializer() -> Arc<dyn SerializerInterface> {
    LazyLock::force(&crate::serializer_test::DUMMY);
    Arc::new(Serializer::create().unwrap())
}

/// `new InteropSerializer(Serializer::create())`.
fn interop() -> Arc<dyn SerializerInterface> {
    Arc::new(InteropSerializer::new(serializer(), None))
}

fn hello() -> Object {
    dummy("Hello")
}

/// `new SendMessageMiddleware(new SendersLocator([DummyMessage::class =>
/// ['orders']], ...))`.
fn sending_to(sender: Arc<dyn SenderInterface>) -> Middleware {
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("orders", sender);
    Arc::new(SendMessageMiddleware::new(
        Arc::new(SendersLocator::new(
            senders_map(&[(DUMMY_MESSAGE, &["orders"])]),
            Arc::new(senders),
        )),
        None,
        true,
    ))
}

fn create_bus_of_app_a(sender: Arc<dyn SenderInterface>) -> MessageBus {
    MessageBus::new(vec![
        Arc::new(AddBusNameStampMiddleware::new("app_a.bus")),
        sending_to(sender),
    ])
}

fn send_from_app_a(sender: Arc<dyn SenderInterface>) {
    create_bus_of_app_a(sender)
        .dispatch(hello(), Vec::new())
        .unwrap();
}

/// A handler that records its message, and throws while `$failing`.
fn recording(attempts: &Attempts, failing: &Arc<AtomicBool>, options: PhpArray) -> Middleware {
    let attempts = Arc::clone(attempts);
    let failing = Arc::clone(failing);
    handle_middleware(vec![(
        DUMMY_MESSAGE,
        vec![HandlerDescriptor::closure(
            move |args| {
                let Some(Value::Object(message)) = args.first() else {
                    panic!("no message");
                };
                attempts.lock().unwrap().push(Arc::clone(message));
                if failing.load(Ordering::SeqCst) {
                    return Err(thrown("RuntimeException", "Handling failed."));
                }
                Ok(Value::Null)
            },
            options,
        )],
    )])
}

fn retry_listener(
    transports: &[(&str, &Arc<InMemoryTransport>)],
    max_retries: i64,
) -> SendFailedMessageForRetryListener {
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    let mut strategies: ServiceMap<dyn RetryStrategyInterface> = ServiceMap::default();
    for (name, transport) in transports {
        senders.set(*name, Arc::clone(transport) as _);
        strategies.set(*name, retry_strategy(max_retries, 0));
    }
    SendFailedMessageForRetryListener::new(Arc::new(senders), Arc::new(strategies))
}

fn stopping_on_idle() -> Arc<EventDispatcher> {
    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(&dispatcher, StopWorkerOnIdleListener::new(None));
    dispatcher
}

fn consume_in_app_b(transport: &Arc<InMemoryTransport>, failing: bool) -> Attempts {
    let attempts = Attempts::default();
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![recording(
        &attempts,
        &Arc::new(AtomicBool::new(failing)),
        PhpArray::new(),
    )]));

    let dispatcher = Arc::new(EventDispatcher::new());
    // stops the worker if retries are never counted
    subscribe(
        &dispatcher,
        StopWorkerOnMessageLimitListener::new(10, None).unwrap(),
    );
    subscribe(&dispatcher, StopWorkerOnIdleListener::new(None));
    subscribe(&dispatcher, retry_listener(&[("orders", transport)], 2));

    let mut buses: ServiceMap<dyn MessageBusInterface> = ServiceMap::default();
    buses.set("app_b.bus", Arc::clone(&bus));
    run_worker(
        "orders",
        Arc::clone(transport) as _,
        Arc::new(RoutableMessageBus::new(Arc::new(buses), Some(bus))),
        &dispatcher,
        None,
    );
    attempts
}

#[test]
fn testAppConsumesAMessageSentByAnotherAppThroughABusItDoesNotHave() {
    let transport = in_memory(Some(interop()), None);

    send_from_app_a(Arc::clone(&transport) as _);
    let handled = consume_in_app_b(&transport, false);

    assert_equal_messages(&[(DUMMY_MESSAGE, "Hello")], &attempts(&handled));
    assert_eq!(1, transport.get_acknowledged().unwrap().len());
}

#[test]
fn testWithoutInteropSerializerTheBusOfTheSenderBreaksTheConsumer() {
    let transport = in_memory(Some(serializer()), None);

    send_from_app_a(Arc::clone(&transport) as _);
    let handled = consume_in_app_b(&transport, false);

    assert_equal_messages(&[], &attempts(&handled));
    assert_eq!(1, transport.get_rejected().unwrap().len());
}

#[test]
fn testConsumerRetriesAreCountedAndStop() {
    let transport = in_memory(Some(interop()), None);

    send_from_app_a(Arc::clone(&transport) as _);
    let handled = consume_in_app_b(&transport, true);

    assert_eq!(
        3,
        attempts(&handled).len(),
        "The message is handled once, then retried twice."
    );
    assert_eq!(
        3,
        transport.get_sent().unwrap().len(),
        "The message is sent by app A, then twice by app B for retries."
    );
}

#[test]
fn testFailureTransportKeepsTheRetriesAndTheOriginalTransportOfFailedMessages() {
    let transport = in_memory(Some(interop()), None);
    let failure_transport = in_memory(Some(interop()), None);

    send_from_app_a(Arc::clone(&transport) as _);

    let handled = Attempts::default();
    let failing = Arc::new(AtomicBool::new(true));
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![
        Arc::new(FailedMessageProcessingMiddleware::new(None)),
        recording(
            &handled,
            &failing,
            php_array! { "from_transport" => "orders" },
        ),
    ]));

    let dispatcher = stopping_on_idle();
    subscribe(&dispatcher, AddErrorDetailsStampListener::new());
    subscribe(
        &dispatcher,
        retry_listener(&[("orders", &transport), ("failed", &failure_transport)], 1),
    );
    let mut failure_senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    failure_senders.set("orders", Arc::clone(&failure_transport) as _);
    subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(
            Arc::new(failure_senders),
            None,
            Vec::new(),
        ),
    );

    let run = |name: &str, transport: &Arc<InMemoryTransport>| {
        run_worker(
            name,
            Arc::clone(transport) as _,
            Arc::clone(&bus),
            &dispatcher,
            None,
        );
    };
    run("orders", &transport);

    assert_eq!(
        2,
        attempts(&handled).len(),
        "The message is handled once, then retried once."
    );
    let failed = failure_transport.all(None).unwrap();
    assert_eq!(1, failed.len());
    assert_eq!(
        Some("orders".to_owned()),
        failed[0]
            .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            .map(|stamp| stamp.get_original_receiver_name().to_owned())
    );
    assert_eq!(
        Some("Handling failed.".to_owned()),
        failed[0]
            .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
            .map(|stamp| stamp.get_exception_message().to_string())
    );
    assert_eq!(
        0,
        RedeliveryStamp::get_retry_count_from_envelope(&failed[0])
    );

    // messenger:failed:retry consumes the failure transport one message at a time
    subscribe(
        &dispatcher,
        StopWorkerOnMessageLimitListener::new(1, None).unwrap(),
    );
    run("failed", &failure_transport);

    assert_eq!(3, attempts(&handled).len());
    let failed = failure_transport.all(None).unwrap();
    assert_eq!(1, failed.len());
    assert_eq!(
        1,
        RedeliveryStamp::get_retry_count_from_envelope(&failed[0])
    );

    failing.store(false, Ordering::SeqCst);
    run("failed", &failure_transport);

    // The handler of the original transport runs for the messages of the failure transport.
    assert_equal_messages(&[(DUMMY_MESSAGE, "Hello"); 4], &attempts(&handled));
    assert_eq!(0, failure_transport.all(None).unwrap().len());
}

#[test]
fn testTheOriginalTransportOfAFailureIsTrustedOnlyFromAFailureTransport() {
    let serializer = interop();
    let internal_serializer = StubSerializer::unused();

    let outcomes: Arc<Mutex<Vec<&str>>> = Arc::default();
    let handler = |transport: &'static str| {
        let outcomes = Arc::clone(&outcomes);
        HandlerDescriptor::closure(
            move |_| {
                outcomes.lock().unwrap().push(transport);
                Ok(Value::Null)
            },
            php_array! { "from_transport" => transport },
        )
    };
    let mut serializers: ServiceMap<dyn SerializerInterface> = ServiceMap::default();
    serializers.set("orders", Arc::clone(&serializer));
    serializers.set("internal", internal_serializer);
    let bus = MessageBus::new(vec![
        Arc::new(
            DecodeFailedMessageMiddleware::new(Arc::new(serializers))
                .with_failure_transport_names(Some(vec!["failed".to_owned()])),
        ),
        Arc::new(FailedMessageProcessingMiddleware::new(Some(vec![
            "failed".to_owned(),
        ]))),
        handle_middleware(vec![(
            DUMMY_MESSAGE,
            vec![handler("orders"), handler("internal")],
        )]),
    ]);

    // the sender of a message can write the headers of a retry from a failure transport
    let mut encoded = serializer
        .encode(&Envelope::new(hello(), Vec::new()))
        .unwrap();
    let Some(Value::Array(headers)) = encoded.get_mut(&"headers".into()) else {
        panic!("no headers");
    };
    headers.insert(
        stamp_header(RedeliveryStamp::CLASS),
        Value::from("[{\"retryCount\":0}]"),
    );
    headers.insert(
        stamp_header(SentToFailureTransportStamp::CLASS),
        Value::from("[{\"originalReceiverName\":\"internal\"}]"),
    );
    let dispatch = |encoded: &PhpArray| {
        let envelope = serializer
            .decode(encoded)
            .unwrap()
            .with_stamp(ReceivedStamp::new("orders"));
        bus.dispatch(envelope.into_object(), Vec::new())
    };
    dispatch(&encoded).unwrap();

    assert_eq!(vec!["orders"], *outcomes.lock().unwrap());

    encoded.insert("body", Value::from("not JSON"));
    let e = dispatch(&encoded).unwrap_err();
    assert!(e.is_a(ExceptionClass::MessageDecodingFailed(PhpArray::new()).fqcn()));
}

#[test]
fn testAppConsumesAMessageRelayedByTheOutboxOfAnotherApp() {
    let transport = in_memory(Some(interop()), None);
    let outbox = in_memory(None, None);
    let orders_sender: Arc<dyn SenderInterface> = Arc::new(OutboxSender::new(
        Arc::clone(&transport) as _,
        Arc::clone(&outbox) as _,
        "orders",
        "outbox",
        None,
    ));

    send_from_app_a(Arc::clone(&orders_sender));

    run_worker(
        "outbox",
        outbox,
        Arc::new(create_bus_of_app_a(orders_sender)),
        &stopping_on_idle(),
        None,
    );

    let handled = consume_in_app_b(&transport, false);

    assert_equal_messages(&[(DUMMY_MESSAGE, "Hello")], &attempts(&handled));
    assert_eq!(1, transport.get_acknowledged().unwrap().len());
}

#[test]
fn testTheConsumerKeepsTheIdentityOfTheMessage() {
    let transport = in_memory(Some(interop()), None);
    let sent = MessageBus::new(vec![
        Arc::new(FlowContextMiddleware::new(true, None)),
        sending_to(Arc::clone(&transport) as _),
    ])
    .dispatch(hello(), Vec::new())
    .unwrap();

    // what the handler receives as its `Envelope $envelope`
    let handled = Arc::new(RecordingMiddleware::default());
    let bus = MessageBus::new(vec![
        Arc::new(FlowContextMiddleware::new(true, None)),
        Arc::clone(&handled) as _,
    ]);
    run_worker(
        "orders",
        transport,
        Arc::new(bus),
        &stopping_on_idle(),
        None,
    );

    let handled = handled.envelopes();
    assert_eq!(1, handled.len());
    assert!(message_id(&sent).is_some());
    assert_eq!(message_id(&sent), message_id(&handled[0]));
    assert!(correlation_id(&sent).is_some());
    assert_eq!(correlation_id(&sent), correlation_id(&handled[0]));
}
