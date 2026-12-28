//! Upstream: symfony/messenger Tests/Failure/FailedMessageRepositoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_messenger::command::FailureTransports;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::{ExceptionClass, MessengerException, Throwable};
use php2rs_rustfony_messenger::failure::{FailedMessageFilter, FailedMessageRepository};
use php2rs_rustfony_messenger::middleware::{DecodeFailedMessageMiddleware, Middleware};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, ReceivedStamp, RedeliveryStamp, SentToFailureTransportStamp, Stamp,
    TransportMessageIdStamp, TrustStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, SerializerInterface, SigningSerializer,
};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};

use crate::failed_messages_retry_command_test::sending_to;
use crate::failed_messages_show_command_test::{MockReceiver, listed, locator};
use crate::harness::texts;
use crate::php_serializer_test::{decoding_failure, dummy_message};
use crate::support::{
    DUMMY_MESSAGE, RecordingBus, StubSerializer, same_envelope, same_envelopes, same_stamp,
    std_class,
};

fn repository(transports: FailureTransports) -> FailedMessageRepository {
    FailedMessageRepository::new(transports, Some("global".to_owned()), None, None)
}

/// A repository whose `global` transport is `$receiver`.
fn global(receiver: &Arc<MockReceiver>) -> FailedMessageRepository {
    repository(locator(&[("global", receiver)]))
}

fn dispatching(
    receiver: &Arc<MockReceiver>,
    bus: Arc<dyn MessageBusInterface>,
) -> FailedMessageRepository {
    FailedMessageRepository::new(
        locator(&[("global", receiver)]),
        Some("global".to_owned()),
        None,
        Some(bus),
    )
}

fn stub() -> Arc<MockReceiver> {
    Arc::new(MockReceiver::stub())
}

/// `new Envelope(new DummyMessage('a'), $stamps)`.
fn envelope(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("a"), stamps)
}

fn dummy_messages() -> FailedMessageFilter {
    FailedMessageFilter::new(Some(DUMMY_MESSAGE.to_owned()), None, None)
}

#[track_caller]
fn assert_thrown<T>(
    class: &ExceptionClass,
    message: &str,
    result: std::result::Result<T, Throwable>,
) {
    let Err(e) = result else {
        panic!("nothing was thrown");
    };
    assert!(e.is_a(class.fqcn()), "{}", e.class());
    assert_eq!(message, e.message().to_string_lossy());
}

#[test]
fn testGetTransportNames() {
    let repository = FailedMessageRepository::new(
        locator(&[
            ("failure_receiver", &stub()),
            ("failure_receiver_another", &stub()),
        ]),
        Some("failure_receiver".to_owned()),
        None,
        None,
    );

    assert_eq!(
        vec!["failure_receiver", "failure_receiver_another"],
        repository.get_transport_names()
    );
    assert_eq!(
        Some("failure_receiver"),
        repository.get_global_transport_name()
    );
}

#[test]
fn testTheGlobalTransportIsUsedWhenNoneIsGiven() {
    let envelope = envelope(Vec::new());
    let receiver = Arc::new(MockReceiver::finding(Some(envelope.clone())));

    let repository = repository(locator(&[("global", &receiver), ("other", &stub())]));

    let found = repository.find(&Value::Int(42), None).unwrap().unwrap();
    assert!(same_envelope(&envelope, &found));
    assert_eq!(vec![Value::Int(42)], receiver.finds());
}

#[test]
fn testAnUnknownTransportIsRejected() {
    assert_thrown(
        &ExceptionClass::InvalidArgument,
        "The \"nope\" failure transport was not found. Available transports are: \"global\".",
        global(&stub()).get_receiver(Some("nope")),
    );
}

#[test]
fn testAMissingGlobalTransportIsRejected() {
    let repository =
        FailedMessageRepository::new(locator(&[("global", &stub())]), None, None, None);

    assert_thrown(
        &ExceptionClass::InvalidArgument,
        "No default failure transport is defined. Available transports are: \"global\".",
        repository.get_receiver(None),
    );
}

#[test]
fn testAllAppliesTheFilter() {
    let matching = listed(dummy_message("a"), 1, None);
    let other = listed(std_class(), 2, None);

    let receiver = Arc::new(MockReceiver::listing(vec![matching.clone(), other]));

    let envelopes = global(&receiver)
        .all(None, Some(&dummy_messages()), None)
        .unwrap();

    assert!(same_envelopes(&[matching], &envelopes));
    assert_eq!(vec![None], receiver.alls());
}

#[test]
fn testAllPassesTheLimitToTheReceiver() {
    let receiver = stub();

    let envelopes = global(&receiver).all(None, None, Some(10)).unwrap();

    assert_eq!(0, envelopes.len());
    assert_eq!(vec![Some(10)], receiver.alls());
}

/// `createListableReceiver($count, $matching, $calls, $read)`. A receiver
/// gives a list, so the number of envelopes read is not counted.
fn create_listable_receiver(count: i64, matching: &[i64]) -> Arc<MockReceiver> {
    Arc::new(MockReceiver::listing(
        (1..=count)
            .map(|i| {
                let message: Object = if matching.contains(&i) {
                    dummy_message(i.to_string())
                } else {
                    std_class()
                };
                listed(message, i, None)
            })
            .collect(),
    ))
}

#[test]
fn testAllAppliesTheLimitToTheMessagesThatMatchTheFilter() {
    let receiver = create_listable_receiver(250, &[120, 230, 240, 250]);

    let envelopes = global(&receiver)
        .all(None, Some(&dummy_messages()), Some(2))
        .unwrap();

    assert_eq!(vec!["120", "230"], texts(&envelopes));
    assert_eq!(vec![None], receiver.alls());
}

#[test]
fn testAllWithAFilterReadsTheReceiverOnce() {
    let receiver = create_listable_receiver(250, &[120, 230, 240, 250]);

    let envelopes = global(&receiver)
        .all(None, Some(&dummy_messages()), None)
        .unwrap();

    assert_eq!(vec!["120", "230", "240", "250"], texts(&envelopes));
    assert_eq!(vec![None], receiver.alls());
}

#[test]
fn testAllDoesNotReadTheTransportWhenTheLimitSelectsNoMatchingMessage() {
    for limit in [0, -1] {
        let receiver = stub();

        let envelopes = global(&receiver)
            .all(None, Some(&dummy_messages()), Some(limit))
            .unwrap();

        assert_eq!(0, envelopes.len(), "{limit}");
        assert_eq!(0, receiver.alls().len(), "{limit}");
    }
}

fn plain() -> Arc<MockReceiver> {
    Arc::new(MockReceiver {
        listable: false,
        ..MockReceiver::stub()
    })
}

#[test]
fn testAllRejectsANonListableTransportEagerly() {
    assert_thrown(
        &ExceptionClass::InvalidArgument,
        "The \"global\" failure transport does not support listing messages.",
        global(&plain()).all(None, None, None),
    );
}

#[test]
fn testCountReturnsNullWhenTheTransportCannotCount() {
    let counting = Arc::new(MockReceiver {
        count: Some(3),
        ..MockReceiver::stub()
    });
    let repository = FailedMessageRepository::new(
        locator(&[("counting", &counting), ("plain", &stub())]),
        Some("counting".to_owned()),
        None,
        None,
    );

    assert_eq!(Some(3), repository.count(None).unwrap());
    assert_eq!(None, repository.count(Some("plain")).unwrap());
}

#[test]
fn testSupportsListing() {
    let repository = FailedMessageRepository::new(
        locator(&[("listable", &stub()), ("plain", &plain())]),
        Some("listable".to_owned()),
        None,
        None,
    );

    assert!(repository.supports_listing(None).unwrap());
    assert!(!repository.supports_listing(Some("plain")).unwrap());
}

#[test]
fn testRemoveRejectsTheEnvelope() {
    let envelope = envelope(Vec::new());
    let receiver = stub();

    global(&receiver).remove(&envelope, None).unwrap();

    assert!(same_envelopes(
        &[envelope],
        &receiver.rejected.lock().unwrap()
    ));
}

fn transport_message_id(id: i64) -> Stamp {
    Arc::new(TransportMessageIdStamp::new(Value::Int(id)))
}

fn sent_to_failure_transport() -> Stamp {
    Arc::new(SentToFailureTransportStamp::new("async"))
}

#[test]
fn testGetMessageId() {
    assert_eq!(
        Value::Int(15),
        FailedMessageRepository::get_message_id(&envelope(vec![transport_message_id(15)]))
    );
    assert_eq!(
        Value::Null,
        FailedMessageRepository::get_message_id(&envelope(Vec::new()))
    );
}

#[test]
fn testPrepareForRedispatchStripsTheTransportStamps() {
    let envelope = envelope(vec![
        transport_message_id(15),
        sent_to_failure_transport(),
        Arc::new(ReceivedStamp::new("failed")),
        Arc::new(RedeliveryStamp::new(1, None)),
        Arc::new(BusNameStamp::new("the_bus")),
    ]);

    let prepared = FailedMessageRepository::prepare_for_redispatch(&envelope);

    for (count, class) in [
        (0, TransportMessageIdStamp::CLASS),
        (0, SentToFailureTransportStamp::CLASS),
        (0, ReceivedStamp::CLASS),
        // sendable stamps are kept, so the redispatched message keeps its history
        (1, RedeliveryStamp::CLASS),
        (1, BusNameStamp::CLASS),
    ] {
        assert_eq!(count, prepared.all_of(class).len(), "{class}");
    }
}

#[test]
fn testPrepareForRedispatchKeepsTellingWhetherTheEnvelopeIsTrusted() {
    let trust: Stamp = Arc::new(TrustStamp::trusted());
    let received: Stamp = Arc::new(ReceivedStamp::new("failed"));

    let prepared = FailedMessageRepository::prepare_for_redispatch(&envelope(vec![
        Arc::clone(&received),
        Arc::clone(&trust),
    ]));
    assert!(same_stamp(
        &trust,
        &prepared.last(TrustStamp::CLASS).unwrap()
    ));

    for stamps in [vec![received], Vec::new()] {
        let prepared = FailedMessageRepository::prepare_for_redispatch(&envelope(stamps));
        assert_eq!(
            Some(false),
            prepared
                .last_of::<TrustStamp>(TrustStamp::CLASS)
                .map(|stamp| stamp.is_trusted())
        );
    }
}

fn php_serializer() -> Arc<dyn SerializerInterface> {
    crate::signing_serializer_test::load();
    Arc::new(PhpSerializer::new())
}

fn signing_everything() -> Arc<dyn SerializerInterface> {
    Arc::new(SigningSerializer::new(php_serializer(), "signing-key", None, false).unwrap())
}

/// `new SigningSerializer(new PhpSerializer(), 'signing-key', [$class])`.
fn signing_message_type(class: &str) -> Arc<dyn SerializerInterface> {
    let (serializer, _) = symfony_deprecation_contracts::collect(|| {
        SigningSerializer::with_signed_message_types(
            php_serializer(),
            "signing-key",
            vec![class.to_owned()],
            None,
        )
    });
    Arc::new(serializer.unwrap())
}

/// `assertRedispatchToATransportThatSignsEverythingIsAccepted($failureSerializer, $expectAccepted)`.
fn assert_redispatch(
    name: &str,
    failure_serializer: &Arc<dyn SerializerInterface>,
    expect_accepted: bool,
) {
    let encoded = failure_serializer
        .encode(&envelope(vec![sent_to_failure_transport()]))
        .unwrap();
    let envelope = failure_serializer
        .decode(&encoded)
        .unwrap()
        .with_stamp(ReceivedStamp::new("failed"));

    let transport = Arc::new(InMemoryTransport::new(Some(signing_everything()), None));
    let bus = Arc::new(MessageBus::new(vec![sending_to(&transport)]));
    dispatching(&stub(), bus)
        .redispatch(&envelope, None)
        .unwrap();

    let sent = transport.get_sent().unwrap();
    assert_eq!(1, sent.len(), "{name}");
    assert_eq!(
        expect_accepted,
        decoding_failure(&sent[0]).is_none(),
        "{name}"
    );
    if expect_accepted {
        assert_eq!(DUMMY_MESSAGE, sent[0].message_class(), "{name}");
    }
}

#[test]
fn testRedispatchToATransportThatSignsEverythingIsAcceptedOnlyWhenTheFailureTransportVerifiedTheMessage()
 {
    // provideFailureTransportSerializers()
    assert_redispatch("signing every message", &signing_everything(), true);
    assert_redispatch("not signing", &php_serializer(), false);
}

#[test]
fn testRedispatchToATransportThatSignsEverythingFromAFailureTransportThatSignsMessageTypes() {
    // provideFailureTransportSerializersThatSignMessageTypes()
    assert_redispatch(
        "signing the message type",
        &signing_message_type(DUMMY_MESSAGE),
        true,
    );
    assert_redispatch(
        "signing other message types",
        &signing_message_type("stdClass"),
        false,
    );
}

#[test]
fn testRedispatchDispatchesTheStrippedEnvelopeThenAcksTheOriginal() {
    let envelope = envelope(vec![transport_message_id(15), sent_to_failure_transport()]);
    let bus = Arc::new(RecordingBus::default());
    let receiver = stub();

    dispatching(&receiver, Arc::clone(&bus) as _)
        .redispatch(&envelope, None)
        .unwrap();

    assert_eq!(1, receiver.acked());
    assert_eq!(0, receiver.rejected());
    let dispatched = bus.one();
    assert_eq!(
        0,
        dispatched.all_of(SentToFailureTransportStamp::CLASS).len()
    );
    assert!(Arc::ptr_eq(
        envelope.get_message(),
        dispatched.get_message()
    ));
}

/// `new DecodeFailedMessageMiddleware(...)` for the `async` transport,
/// then a sender to it.
fn decoding_bus(
    serializer: Arc<dyn SerializerInterface>,
    transport: &Arc<InMemoryTransport>,
) -> Arc<dyn MessageBusInterface> {
    let mut serializers: ServiceMap<dyn SerializerInterface> = ServiceMap::default();
    serializers.set("async", serializer);
    let decode: Middleware = Arc::new(DecodeFailedMessageMiddleware::new(Arc::new(serializers)));
    Arc::new(MessageBus::new(vec![decode, sending_to(transport)]))
}

#[test]
fn testRedispatchDecodesADecodingFailureWithTheSerializerOfItsOriginalTransport() {
    let serializer = php_serializer();
    let encoded = serializer.encode(&envelope(Vec::new())).unwrap();
    let envelope = MessengerException::wrap_decoding_failure(encoded, "Could not decode.")
        .with([sent_to_failure_transport(), transport_message_id(15)]);
    let transport = Arc::new(InMemoryTransport::new(None, None));
    let receiver = stub();

    dispatching(&receiver, decoding_bus(serializer, &transport))
        .redispatch(&envelope, None)
        .unwrap();

    assert_eq!(1, receiver.acked());
    let sent = transport.get_sent().unwrap();
    assert_eq!(vec!["a"], texts(&sent));
    assert_eq!(0, sent[0].all_of(SentToFailureTransportStamp::CLASS).len());
}

#[test]
fn testRedispatchDoesNotPutTheStampsOfAnUnverifiedFailureOnTheSignedMessageItDecodesTo() {
    let failure = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(php_array! { "body" => "claim" }),
        "Could not retrieve the claim.",
    );
    let encoded_failure = php_serializer()
        .encode(&Envelope::new(
            Arc::new(failure),
            vec![
                sent_to_failure_transport(),
                Arc::new(RedeliveryStamp::new(3, None)),
            ],
        ))
        .unwrap();
    let envelope = signing_message_type(DUMMY_MESSAGE)
        .decode(&encoded_failure)
        .unwrap()
        .with([transport_message_id(15)]);
    let serializer = StubSerializer::new(
        |_| panic!("encode() was not expected to be called"),
        |_| Ok(self::envelope(vec![Arc::new(BusNameStamp::new("the_bus"))])),
    );
    let transport = Arc::new(InMemoryTransport::new(None, None));

    dispatching(&stub(), decoding_bus(serializer, &transport))
        .redispatch(&envelope, None)
        .unwrap();

    let sent = transport.get_sent().unwrap();
    assert_eq!(1, sent.len());
    let bus_names: Vec<Object> = sent[0]
        .all_of(BusNameStamp::CLASS)
        .iter()
        .map(|stamp| Arc::clone(stamp) as Object)
        .collect();
    assert_eq!(1, bus_names.len());
    assert_eq!("the_bus", crate::harness::message_text(&bus_names[0]));
    assert_eq!(0, sent[0].all_of(RedeliveryStamp::CLASS).len());
}

#[test]
fn testRedispatchWithoutABusIsRejected() {
    assert_thrown(
        &ExceptionClass::Logic,
        "Cannot redispatch a failed message without a message bus.",
        global(&stub()).redispatch(&envelope(Vec::new()), None),
    );
}
