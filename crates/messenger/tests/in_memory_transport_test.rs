//! Upstream: symfony/messenger Tests/Transport/InMemory/InMemoryTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Value, clock, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::WorkerRunningEvent;
use php2rs_rustfony_messenger::event_listener::{
    SendFailedMessageToFailureTransportListener, StopWorkerOnMessageLimitListener,
};
use php2rs_rustfony_messenger::exception::{ExceptionClass, MessengerException};
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::{
    DecodeFailedMessageMiddleware, HandleMessageMiddleware, SendMessageMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    DelayStamp, ReceivedStamp, RedispatchStamp, Stamp, TransportMessageIdStamp, TrustStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::{
    ListableReceiverInterface, MessageCountAwareInterface, Receiver, ReceiverInterface,
};
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use php2rs_rustfony_messenger::worker::{RunOptions, WorkerOptions};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface, Worker};
use symfony_clock::php::{DateTimeImmutable, DateTimeZone};
use symfony_clock::{MockClock, MockNow, PsrClockInterface};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::php_serializer_test::load_fixtures;
use crate::support::{
    DUMMY_MESSAGE, StubSerializer, an_envelope_stamp, dummy_message, envelope_lists_equal,
    envelopes_equal, same_envelopes, same_stamp, std_class, string_array,
};

fn transport() -> InMemoryTransport {
    InMemoryTransport::new(None, None)
}

fn with_id(envelope: &Envelope, id: i64) -> Envelope {
    envelope.with_stamp(TransportMessageIdStamp::new(Value::Int(id)))
}

/// The serializer of the `*WithSerialization` tests: `encode()` checks
/// its envelope and gives `['foo' => 'ba']`, which `decode()` maps to
/// `envelope_decoded`.
fn foo_ba_serializer(envelope: &Envelope, envelope_decoded: &Envelope) -> Arc<StubSerializer> {
    let expected = with_id(envelope, 1);
    let decoded = envelope_decoded.clone();
    StubSerializer::new(
        move |encoded_envelope| {
            assert!(envelopes_equal(&expected, encoded_envelope));
            Ok(string_array(&[("foo", "ba")]))
        },
        move |encoded| {
            assert_eq!(&string_array(&[("foo", "ba")]), encoded);
            Ok(decoded.clone())
        },
    )
}

fn undecodable_serializer() -> Arc<StubSerializer> {
    StubSerializer::new(
        |_| Ok(string_array(&[("body", "undecodable")])),
        |encoded_envelope| {
            Ok(MessengerException::wrap_decoding_failure(
                encoded_envelope.clone(),
                "Cannot decode.",
            ))
        },
    )
}

#[test]
fn testSend() {
    let transport = transport();
    let envelope = Envelope::new(std_class(), Vec::new());
    transport.send(envelope.clone()).unwrap();
    assert!(envelope_lists_equal(
        &[with_id(&envelope, 1)],
        &transport.get_sent().unwrap()
    ));
}

#[test]
fn testSendWithSerialization() {
    let envelope = Envelope::new(std_class(), Vec::new());
    let envelope_decoded = Envelope::wrap(dummy_message("Hello."), Vec::new());
    let serializer = foo_ba_serializer(&envelope, &envelope_decoded);
    let serialize_transport = InMemoryTransport::new(Some(serializer), None);
    serialize_transport.send(envelope).unwrap();
    assert!(same_envelopes(
        &[envelope_decoded],
        &serialize_transport.get_sent().unwrap()
    ));
}

#[test]
fn testQueue() {
    let transport = transport();
    let envelope1 = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    let envelope2 = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    assert!(same_envelopes(
        &[envelope1.clone(), envelope2.clone()],
        &transport.get(Some(2)).unwrap()
    ));
    transport.ack(&envelope1).unwrap();
    assert!(same_envelopes(
        std::slice::from_ref(&envelope2),
        &transport.get(None).unwrap()
    ));
    transport.reject(&envelope2).unwrap();
    assert!(transport.get(None).unwrap().is_empty());
}

#[test]
fn testQueueWithDelay() {
    let transport = transport();
    let envelope1 = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    let envelope2 = Envelope::new(std_class(), Vec::new()).with_stamp(DelayStamp::new(10_000));
    transport.send(envelope2).unwrap();
    assert!(same_envelopes(&[envelope1], &transport.get(None).unwrap()));
}

#[test]
fn testQueueWithSubSecondDelay() {
    let clock = Arc::new(MockClock::new("2020-01-01 00:00:00", None).unwrap());
    let transport =
        InMemoryTransport::new(None, Some(Arc::clone(&clock) as Arc<dyn PsrClockInterface>));
    let envelope = transport
        .send(Envelope::new(std_class(), Vec::new()).with_stamp(DelayStamp::new(500)))
        .unwrap();

    clock.sleep(0.499).unwrap();
    assert!(transport.get(None).unwrap().is_empty());

    clock.sleep(0.001).unwrap();
    assert!(same_envelopes(&[envelope], &transport.get(None).unwrap()));
}

#[test]
fn testQueueWithDelayAcrossDstTransition() {
    // spring forward, fall back, and a day without a transition
    assert_delay_is_honored("2026-03-28 12:00:00", "2026-03-29 12:00:00");
    assert_delay_is_honored("2026-10-24 12:00:00", "2026-10-25 12:00:00");
    assert_delay_is_honored("2026-06-01 12:00:00", "2026-06-02 12:00:00");
}

fn assert_delay_is_honored(now: &str, target: &str) {
    let tz = DateTimeZone::new("Europe/Prague").unwrap();
    let now = DateTimeImmutable::new(now, Some(&tz)).unwrap();
    let target = DateTimeImmutable::new(target, Some(&tz)).unwrap();
    let timestamp = |date: &DateTimeImmutable| date.format("U").parse::<i64>().unwrap();

    // the delay is given in milliseconds rather than through DelayStamp::delayUntil(),
    // which reads the real clock on this branch
    let delay = (timestamp(&target) - timestamp(&now)) * 1000;

    // self::mockTime($now)
    let clock = Arc::new(MockClock::new(MockNow::Date(now), None).unwrap());
    let transport =
        InMemoryTransport::new(None, Some(Arc::clone(&clock) as Arc<dyn PsrClockInterface>));
    let envelope = transport
        .send(Envelope::new(std_class(), Vec::new()).with_stamp(DelayStamp::new(delay)))
        .unwrap();

    clock.sleep(delay / 1000 - 1).unwrap();
    assert!(
        transport.get(None).unwrap().is_empty(),
        "Message must not be available one second before {}.",
        target.format("c")
    );

    clock.sleep(2).unwrap();
    assert!(
        same_envelopes(&[envelope], &transport.get(None).unwrap()),
        "Message must be available one second after {}.",
        target.format("c")
    );
}

#[test]
fn testQueueWithSerialization() {
    let envelope = Envelope::new(std_class(), Vec::new());
    let envelope_decoded = Envelope::wrap(dummy_message("Hello."), Vec::new());
    let serializer = foo_ba_serializer(&envelope, &envelope_decoded);
    let serialize_transport = InMemoryTransport::new(Some(serializer), None);
    serialize_transport.send(envelope).unwrap();
    assert!(envelope_lists_equal(
        &[with_id(&envelope_decoded, 1)],
        &serialize_transport.get(None).unwrap()
    ));
}

#[test]
fn testGetUsesFetchSizeWhenProvided() {
    let transport = transport();
    let envelope1 = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    let envelope2 = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();

    assert!(same_envelopes(
        std::slice::from_ref(&envelope1),
        &transport.get(Some(1)).unwrap()
    ));
    assert!(same_envelopes(
        &[envelope1, envelope2],
        &transport.get(Some(2)).unwrap()
    ));
}

#[test]
fn testGetDecodesOnlyTheEnvelopesItReturns() {
    let decoded = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&decoded);
    let serializer = StubSerializer::new(
        |_| Ok(string_array(&[("body", "foo")])),
        move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(Envelope::new(dummy_message("Hello"), Vec::new()))
        },
    );

    let transport = InMemoryTransport::new(Some(serializer), None);
    for _ in 0..3 {
        transport
            .send(Envelope::new(std_class(), Vec::new()))
            .unwrap();
    }

    assert_eq!(1, transport.get(None).unwrap().len());
    assert_eq!(1, decoded.load(Ordering::SeqCst));
}

#[test]
fn testAcknowledgeSameMessageWithDifferentStamps() {
    let transport = transport();
    let envelope1 = transport
        .send(Envelope::new(std_class(), vec![an_envelope_stamp()]))
        .unwrap();
    let envelope2 = transport
        .send(Envelope::new(std_class(), vec![an_envelope_stamp()]))
        .unwrap();
    assert!(same_envelopes(
        &[envelope1.clone(), envelope2.clone()],
        &transport.get(Some(2)).unwrap()
    ));
    transport
        .ack(&envelope1.with([an_envelope_stamp()]))
        .unwrap();
    assert!(same_envelopes(
        std::slice::from_ref(&envelope2),
        &transport.get(None).unwrap()
    ));
    transport
        .reject(&envelope2.with([an_envelope_stamp()]))
        .unwrap();
    assert!(transport.get(None).unwrap().is_empty());
}

#[test]
fn testAck() {
    let transport = transport();
    let envelope = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    transport.ack(&envelope).unwrap();
    assert!(same_envelopes(
        &[envelope],
        &transport.get_acknowledged().unwrap()
    ));
}

#[test]
fn testAckWithSerialization() {
    let envelope = Envelope::new(std_class(), Vec::new());
    let envelope_decoded = Envelope::wrap(dummy_message("Hello."), Vec::new());
    let serializer = foo_ba_serializer(&envelope, &envelope_decoded);
    let serialize_transport = InMemoryTransport::new(Some(serializer), None);
    serialize_transport.ack(&with_id(&envelope, 1)).unwrap();
    assert!(same_envelopes(
        &[envelope_decoded],
        &serialize_transport.get_acknowledged().unwrap()
    ));
}

#[test]
fn testReject() {
    let transport = transport();
    let envelope = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    transport.reject(&envelope).unwrap();
    assert!(same_envelopes(
        &[envelope],
        &transport.get_rejected().unwrap()
    ));
}

#[test]
fn testRejectWithSerialization() {
    let envelope = Envelope::new(std_class(), Vec::new());
    let envelope_decoded = Envelope::wrap(dummy_message("Hello."), Vec::new());
    let serializer = foo_ba_serializer(&envelope, &envelope_decoded);
    let serialize_transport = InMemoryTransport::new(Some(serializer), None);
    serialize_transport.reject(&with_id(&envelope, 1)).unwrap();
    assert!(same_envelopes(
        &[envelope_decoded],
        &serialize_transport.get_rejected().unwrap()
    ));
}

#[test]
fn testAckAndRejectMessagesThatFailedToDecode() {
    let transport = InMemoryTransport::new(Some(undecodable_serializer()), None);
    transport
        .send(Envelope::new(dummy_message("Hello."), Vec::new()))
        .unwrap();
    transport
        .send(Envelope::new(dummy_message("Hello."), Vec::new()))
        .unwrap();

    let received = transport.get(Some(2)).unwrap();
    let [first, second] = received.as_slice() else {
        panic!("two envelopes expected");
    };
    assert!(
        first.get_message().instance_of(
            ExceptionClass::MessageDecodingFailed(
                php2rs_compatibility_tools::value::PhpArray::new()
            )
            .fqcn()
        )
    );
    transport.ack(first).unwrap();
    transport.reject(second).unwrap();

    assert!(transport.get(None).unwrap().is_empty());
}

#[test]
fn testWorkerSendsMessageThatFailedToDecodeToTheFailureTransport() {
    let serializer = undecodable_serializer();
    let transport = Arc::new(InMemoryTransport::new(
        Some(Arc::clone(&serializer) as Arc<dyn SerializerInterface>),
        None,
    ));
    let failure_transport = Arc::new(InMemoryTransport::new(None, None));

    let dispatcher = Arc::new(EventDispatcher::new());
    let mut failure_senders = ServiceMap::<dyn SenderInterface>::default();
    failure_senders.set(
        "transport",
        Arc::clone(&failure_transport) as Arc<dyn SenderInterface>,
    );
    dispatcher
        .add_subscriber(Arc::new(SendFailedMessageToFailureTransportListener::new(
            Arc::new(failure_senders),
            None,
            Vec::new(),
        )) as Arc<dyn EventSubscriber>)
        .unwrap();
    dispatcher
        .add_listener(
            WorkerRunningEvent::CLASS,
            Listener::closure(|event, _, _| {
                if let Some(event) = event.downcast_mut::<WorkerRunningEvent>()
                    && event.is_worker_idle()
                {
                    event.get_worker().stop();
                }
                Ok(())
            }),
            0,
        )
        .unwrap();
    let mut serializers = ServiceMap::<dyn SerializerInterface>::default();
    serializers.set("transport", serializer as Arc<dyn SerializerInterface>);
    let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![Arc::new(
        DecodeFailedMessageMiddleware::new(Arc::new(serializers)),
    )]));

    transport
        .send(Envelope::new(dummy_message("Hello."), Vec::new()))
        .unwrap();
    Worker::new(
        vec![("transport".to_owned(), Arc::clone(&transport) as Receiver)],
        bus,
        WorkerOptions {
            event_dispatcher: Some(dispatcher as Arc<dyn EventDispatcherInterface>),
            ..WorkerOptions::default()
        },
    )
    .run(&RunOptions {
        sleep: 0,
        ..RunOptions::default()
    })
    .unwrap();

    assert!(transport.get(None).unwrap().is_empty());
    let failed = failure_transport.get_sent().unwrap();
    assert_eq!(1, failed.len());
    assert!(
        failed[0].get_message().instance_of(
            ExceptionClass::MessageDecodingFailed(
                php2rs_compatibility_tools::value::PhpArray::new()
            )
            .fqcn()
        )
    );
}

#[test]
fn testReset() {
    let transport = transport();
    let envelope = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();
    transport.ack(&envelope).unwrap();
    transport.reject(&envelope).unwrap();

    transport.reset();

    assert!(
        transport.get(None).unwrap().is_empty(),
        "Should be empty after reset"
    );
    assert!(
        transport.get_acknowledged().unwrap().is_empty(),
        "Should be empty after reset"
    );
    assert!(
        transport.get_rejected().unwrap().is_empty(),
        "Should be empty after reset"
    );
    assert!(
        transport.get_sent().unwrap().is_empty(),
        "Should be empty after reset"
    );
}

#[test]
fn testQueueWithSubSecondDelayWithoutAClock() {
    let _clock = clock::mock(1_577_836_800);
    let transport = transport();
    let envelope = transport
        .send(Envelope::new(std_class(), Vec::new()).with_stamp(DelayStamp::new(500)))
        .unwrap();

    clock::usleep(100_000);
    assert!(transport.get(None).unwrap().is_empty());

    clock::usleep(500_000);
    assert!(same_envelopes(&[envelope], &transport.get(None).unwrap()));
}

#[test]
fn testARedispatchedMessageIsHandledWhenConsumedFromTheTransportItWasSentTo() {
    let calls = Arc::new(AtomicUsize::new(0));
    let transport = Arc::new(transport());
    let mut senders = ServiceMap::<dyn SenderInterface>::default();
    senders.set(
        "transport",
        Arc::clone(&transport) as Arc<dyn SenderInterface>,
    );
    let senders_map = vec![(DUMMY_MESSAGE.to_owned(), vec!["transport".to_owned()])];
    let counter = Arc::clone(&calls);
    let handler = HandlerDescriptor::closure(
        move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        },
        php_array![],
    );
    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(SendMessageMiddleware::new(
            Arc::new(SendersLocator::new(senders_map, Arc::new(senders))),
            None,
            true,
        )),
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                DUMMY_MESSAGE.to_owned(),
                vec![handler],
            )])),
            false,
            None,
        )),
    ]));
    let dispatcher = EventDispatcher::new();
    let message_limit = StopWorkerOnMessageLimitListener::new(1, None).unwrap();
    dispatcher.add_subscriber(Arc::new(message_limit)).unwrap();

    let stamps: Vec<Stamp> = vec![
        Arc::new(ReceivedStamp::new("scheduler_default")),
        Arc::new(TrustStamp::trusted()),
        Arc::new(RedispatchStamp::new()),
    ];
    bus.dispatch(dummy_message("Hello."), stamps).unwrap();
    Worker::new(
        vec![("transport".to_owned(), Arc::clone(&transport) as Receiver)],
        bus,
        WorkerOptions {
            event_dispatcher: Some(Arc::new(dispatcher)),
            ..WorkerOptions::default()
        },
    )
    .run(&RunOptions {
        sleep: 0,
        ..RunOptions::default()
    })
    .unwrap();

    assert_eq!(1, calls.load(Ordering::SeqCst));
    assert_eq!(0, transport.get_message_count().unwrap());
}

/// `$transport->send(new Envelope(new \stdClass(), $stamps))`.
fn send(transport: &InMemoryTransport, stamps: Vec<Stamp>) -> Envelope {
    transport.send(Envelope::new(std_class(), stamps)).unwrap()
}

/// `new DelayStamp(10_000)`.
fn delayed() -> Vec<Stamp> {
    vec![Arc::new(DelayStamp::new(10_000))]
}

#[test]
fn testGetMessageCount() {
    let transport = transport();
    assert_eq!(0, transport.get_message_count().unwrap());

    let envelope1 = send(&transport, vec![]);
    let envelope2 = send(&transport, delayed());
    assert_eq!(2, transport.get_message_count().unwrap());

    transport.ack(&envelope1).unwrap();
    assert_eq!(1, transport.get_message_count().unwrap());

    transport.reject(&envelope2).unwrap();
    assert_eq!(0, transport.get_message_count().unwrap());
}

#[test]
fn testAll() {
    let transport = transport();
    let all = |limit| transport.all(limit).unwrap();
    assert!(all(None).is_empty());

    let envelope1 = send(&transport, vec![]);
    let envelope2 = send(&transport, delayed());
    let envelope3 = send(&transport, vec![]);
    assert!(same_envelopes(
        &[envelope1.clone(), envelope2.clone(), envelope3.clone()],
        &all(None)
    ));
    assert!(same_envelopes(
        &[envelope1.clone(), envelope2.clone()],
        &all(Some(2))
    ));

    transport.ack(&envelope1).unwrap();
    transport.reject(&envelope3).unwrap();
    assert!(same_envelopes(&[envelope2], &all(None)));
    assert!(
        transport.get(None).unwrap().is_empty(),
        "Delayed messages are listed but not received"
    );
}

#[test]
fn testAllWithSerialization() {
    let envelope = Envelope::new(std_class(), Vec::new());
    let envelope_decoded = Envelope::wrap(dummy_message("Hello."), Vec::new());
    let serializer = foo_ba_serializer(&envelope, &envelope_decoded);
    let serialize_transport = InMemoryTransport::new(Some(serializer), None);
    serialize_transport.send(envelope).unwrap();

    let expected = with_id(&envelope_decoded, 1);
    assert!(envelope_lists_equal(
        std::slice::from_ref(&expected),
        &serialize_transport.all(None).unwrap()
    ));
    let found = serialize_transport.find(&Value::Int(1)).unwrap().unwrap();
    assert!(envelopes_equal(&expected, &found));
}

#[test]
fn testFind() {
    let transport = transport();
    let find = |id: Value| transport.find(&id).unwrap();
    assert!(find(Value::Int(1)).is_none());

    let envelope1 = send(&transport, vec![]);
    let envelope2 = send(&transport, vec![]);
    assert!(same_envelopes(
        &[envelope1.clone(), envelope2.clone()],
        &[
            find(Value::Int(1)).unwrap(),
            find(Value::from("2")).unwrap()
        ]
    ));
    assert!(find(Value::Int(3)).is_none());
    assert!(find(Value::from("foo")).is_none());
    assert!(find(Value::Array(php_array![])).is_none());

    transport.ack(&envelope1).unwrap();
    assert!(find(Value::Int(1)).is_none());
    transport.reject(&envelope2).unwrap();
    assert!(find(Value::Int(2)).is_none());
}

/// `$envelope->last(TrustStamp::class)`.
fn trust(envelope: &Envelope) -> Option<Stamp> {
    envelope.last(TrustStamp::CLASS)
}

/// `$envelope->last(TrustStamp::class)?->isTrusted()`.
fn is_trusted(envelope: &Envelope) -> Option<bool> {
    envelope
        .last_of::<TrustStamp>(TrustStamp::CLASS)
        .map(|stamp| stamp.is_trusted())
}

#[test]
fn testEnvelopesDispatchedInThisProcessAreHandedBackTrusted() {
    let transport = transport();
    send(&transport, vec![]);

    assert_eq!(Some(true), is_trusted(&transport.get(None).unwrap()[0]));
    assert_eq!(Some(true), is_trusted(&transport.all(None).unwrap()[0]));
    let found = transport.find(&Value::Int(1)).unwrap().unwrap();
    assert_eq!(Some(true), is_trusted(&found));
    assert!(trust(&transport.get_sent().unwrap()[0]).is_none());
}

#[test]
fn testEnvelopesReceivedFromATransportAreHandedBackWithTheirOwnTrust() {
    let transport = transport();
    let untrusted: Stamp = Arc::new(TrustStamp::untrusted());
    let trusted: Stamp = Arc::new(TrustStamp::trusted());
    let received_from = |transport: &str| Arc::new(ReceivedStamp::new(transport));
    send(&transport, vec![received_from("async")]);
    send(
        &transport,
        vec![received_from("async"), Arc::clone(&untrusted)],
    );
    send(
        &transport,
        vec![received_from("scheduler_default"), Arc::clone(&trusted)],
    );

    let envelopes = transport.get(Some(3)).unwrap();
    let [received, received_untrusted, received_trusted] = envelopes.as_slice() else {
        panic!("three envelopes expected");
    };

    assert!(trust(received).is_none());
    assert!(same_stamp(&untrusted, &trust(received_untrusted).unwrap()));
    assert!(same_stamp(&trusted, &trust(received_trusted).unwrap()));
}

#[test]
fn testEnvelopesAreNotTrustedWhenTheyAreSerialized() {
    load_fixtures();
    let transport = InMemoryTransport::new(Some(Arc::new(PhpSerializer::new())), None);
    transport
        .send(Envelope::new(dummy_message("Hello."), Vec::new()))
        .unwrap();

    assert!(trust(&transport.get(None).unwrap()[0]).is_none());
}
