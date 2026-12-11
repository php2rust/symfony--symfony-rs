//! Upstream: symfony/messenger Tests/Transport/InMemory/InMemoryTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::Value;
use symfony_clock::php::{DateTimeImmutable, DateTimeZone};
use symfony_clock::{MockClock, MockNow, PsrClockInterface};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_messenger::container::ServiceMap;
use symfony_messenger::event::WorkerRunningEvent;
use symfony_messenger::event_listener::SendFailedMessageToFailureTransportListener;
use symfony_messenger::exception::{ExceptionClass, MessengerException};
use symfony_messenger::middleware::DecodeFailedMessageMiddleware;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::worker::{RunOptions, WorkerOptions};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface, Worker};

use crate::support::{
    StubSerializer, an_envelope_stamp, dummy_message, envelope_lists_equal, envelopes_equal,
    same_envelopes, std_class, string_array,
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

    clock.sleep(0.1).unwrap();
    assert!(transport.get(None).unwrap().is_empty());

    clock.sleep(0.5).unwrap();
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
        first
            .get_message()
            .instance_of(ExceptionClass::MessageDecodingFailed(php_value::PhpArray::new()).fqcn())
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
        failed[0]
            .get_message()
            .instance_of(ExceptionClass::MessageDecodingFailed(php_value::PhpArray::new()).fqcn())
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
