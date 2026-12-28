//! Port of Symfony\Component\Messenger\Tests\Middleware\DecodeFailedMessageMiddlewareTest.php.
//!
//! Upstream: symfony/messenger Tests/Middleware/DecodeFailedMessageMiddlewareTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::{ContainerInterface, ServiceMap};
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, thrown,
};
use php2rs_rustfony_messenger::message::register_default_stamps_provider;
use php2rs_rustfony_messenger::middleware::{
    DecodeFailedMessageMiddleware, Middleware, MiddlewareInterface, StackInterface, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    AckStamp, BusNameStamp, DelayStamp, ReceivedStamp, RedeliveryStamp,
    SentToFailureTransportStamp, SerializedMessageStamp, Stamp, TransportMessageIdStamp,
    TrustStamp, stamp_as,
};
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, Serializer, SerializerInterface, SigningSerializer,
};
use rstest::rstest;

use crate::add_default_stamps_middleware_test::{
    CLASS as DEFAULT_STAMPS_PROVIDER_DUMMY_MESSAGE, DefaultStampsProviderDummyMessage,
};
use crate::php_serializer_test::load_fixtures;
use crate::support::{DUMMY_MESSAGE, dummy_message, std_class};

type DecodeFn = Box<dyn Fn(&PhpArray) -> Result<Envelope> + Send + Sync>;

/// `createMock(SerializerInterface::class)`: `decode()` answers with
/// `decode`, records its arguments and counts its calls.
struct MockSerializer {
    decode: DecodeFn,
    calls: Mutex<Vec<PhpArray>>,
}

impl MockSerializer {
    fn new(decode: DecodeFn) -> Arc<Self> {
        Arc::new(Self {
            decode,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn returning(envelope: Envelope) -> Arc<Self> {
        Self::new(Box::new(move |_| Ok(envelope.clone())))
    }

    fn throwing(throwable: Throwable) -> Arc<Self> {
        Self::new(Box::new(move |_| Err(Arc::clone(&throwable))))
    }

    fn calls(&self) -> Vec<PhpArray> {
        self.calls.lock().unwrap().clone()
    }
}

impl SerializerInterface for MockSerializer {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        self.calls.lock().unwrap().push(encoded_envelope.clone());
        (self.decode)(encoded_envelope)
    }

    fn encode(&self, _envelope: &Envelope) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }
}

/// `new InMemoryLocator([...])`.
fn locator(
    serializers: Vec<(&str, Arc<dyn SerializerInterface>)>,
) -> Arc<dyn ContainerInterface<dyn SerializerInterface>> {
    let mut map = ServiceMap::default();
    for (name, serializer) in serializers {
        map.set(name, serializer);
    }
    Arc::new(map)
}

/// The next middleware of the tests: keeps the envelope it got.
#[derive(Default)]
struct NextMiddleware {
    envelope: Mutex<Option<Envelope>>,
    calls: AtomicUsize,
}

impl NextMiddleware {
    fn envelope(&self) -> Option<Envelope> {
        self.envelope.lock().unwrap().clone()
    }
}

impl MiddlewareInterface for NextMiddleware {
    fn debug_type(&self) -> String {
        "NextMiddleware@anonymous".to_owned()
    }

    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.envelope.lock().unwrap() = Some(envelope.clone());
        Ok(envelope)
    }
}

fn stack_of(next: &Arc<NextMiddleware>) -> StackMiddleware {
    StackMiddleware::of(Arc::clone(next) as Middleware)
}

fn array(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

/// `['body' => 'body', 'headers' => $headers]`.
fn encoded(headers: PhpArray) -> PhpArray {
    array(vec![
        ("body", Value::from("body")),
        ("headers", Value::Array(headers)),
    ])
}

/// `MessageDecodingFailedException::wrap($encoded, $message, 0,
/// $previous)`.
fn wrap(encoded: PhpArray, message: &str, previous: Option<Throwable>) -> Envelope {
    let mut exception =
        MessengerException::new(ExceptionClass::MessageDecodingFailed(encoded), message);
    if let Some(previous) = previous {
        exception = exception.with_previous(previous);
    }
    Envelope::new(Arc::new(exception), vec![])
}

fn stamp(stamp: impl php2rs_rustfony_messenger::stamp::StampInterface) -> Stamp {
    Arc::new(stamp)
}

fn decoding_failed(message: &str) -> Throwable {
    Arc::new(MessengerException::new(
        ExceptionClass::MessageDecodingFailed(PhpArray::new()),
        message,
    ))
}

#[test]
fn testItDecodesSerializedEnvelope() {
    let decoded_envelope = Envelope::new(dummy_message("decoded"), vec![]);
    let serializer = MockSerializer::returning(decoded_envelope);
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "async",
        Arc::clone(&serializer) as Arc<dyn SerializerInterface>,
    )]));
    let next_middleware = Arc::new(NextMiddleware::default());

    let headers = array(vec![("type", Value::from(DUMMY_MESSAGE))]);
    let envelope = wrap(encoded(headers.clone()), "Could not decode.", None).with([
        stamp(ReceivedStamp::new("async")),
        stamp(AckStamp::new(|_, _| Ok(()))),
    ]);

    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    assert_eq!(vec![encoded(headers)], serializer.calls());
    let envelope = next_middleware.envelope().unwrap();
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    assert!(envelope.last(AckStamp::CLASS).is_some());
}

/// `null` or `['failed']`.
fn failed_names(given: bool) -> Option<Vec<String>> {
    given.then(|| vec!["failed".to_owned()])
}

#[rstest]
#[case(failed_names(false))]
#[case(failed_names(true))]
fn testItUsesOriginalTransportNameWhenRetryingFromFailureTransport(
    #[case] failure_transport_names: Option<Vec<String>>,
) {
    let decoded_envelope = Envelope::new(dummy_message("decoded"), vec![]);
    let serializer = MockSerializer::returning(decoded_envelope);
    // 'async' is the original transport, 'failed' is the failure transport
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "async",
        Arc::clone(&serializer) as Arc<dyn SerializerInterface>,
    )]))
    .with_failure_transport_names(failure_transport_names);
    let next_middleware = Arc::new(NextMiddleware::default());

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None).with([
        stamp(ReceivedStamp::new("failed")),
        stamp(SentToFailureTransportStamp::new("async")),
    ]);

    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    assert_eq!(vec![encoded(PhpArray::new())], serializer.calls());
    let envelope = next_middleware.envelope().unwrap();
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    assert!(envelope.last(SentToFailureTransportStamp::CLASS).is_some());
}

/// The middleware for one transport.
fn middleware_for(
    transport: &str,
    serializer: Arc<dyn SerializerInterface>,
) -> DecodeFailedMessageMiddleware {
    DecodeFailedMessageMiddleware::new(locator(vec![(transport, serializer)]))
}

#[test]
fn testItUsesTheSerializerOfTheReceivingTransportWhenTheMessageDoesNotComeFromAFailureTransport() {
    let serializer = MockSerializer::returning(Envelope::new(dummy_message("decoded"), vec![]));
    let async_serializer = MockSerializer::returning(Envelope::new(dummy_message("no"), vec![]));
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![
        ("interop", Arc::clone(&serializer) as _),
        ("async", Arc::clone(&async_serializer) as _),
    ]))
    .with_failure_transport_names(failed_names(true));
    let next_middleware = Arc::new(NextMiddleware::default());

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None).with([
        stamp(RedeliveryStamp::new(0, None)),
        stamp(SentToFailureTransportStamp::new("async")),
        stamp(ReceivedStamp::new("interop")),
    ]);
    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    assert_eq!(vec![encoded(PhpArray::new())], serializer.calls());
    assert_eq!(0, async_serializer.calls().len());
    assert_eq!(
        DUMMY_MESSAGE,
        next_middleware.envelope().unwrap().message_class()
    );
}

#[rstest]
#[case(failed_names(false))]
#[case(failed_names(true))]
fn testItRemovesTheFailureTransportStampOfARedispatchedFailure(
    #[case] failure_transport_names: Option<Vec<String>>,
) {
    let serializer = MockSerializer::returning(Envelope::new(dummy_message("decoded"), vec![]));
    let middleware =
        middleware_for("async", serializer).with_failure_transport_names(failure_transport_names);
    let next_middleware = Arc::new(NextMiddleware::default());

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None).with([
        stamp(SentToFailureTransportStamp::new("async")),
        stamp(RedeliveryStamp::new(1, None)),
    ]);
    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    let envelope = next_middleware.envelope().unwrap();
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    let sent = envelope.all_of(SentToFailureTransportStamp::CLASS);
    assert_eq!(0, sent.len());
    assert!(envelope.last(RedeliveryStamp::CLASS).is_some());
}

#[test]
fn testItDoesNotDuplicateTheStampsKeptByTheFailedEnvelope() {
    let serializer = Arc::new(Serializer::create().unwrap());
    let encoded_envelope = serializer
        .encode(&Envelope::new(
            crate::serializer_test::dummy("Hello"),
            vec![
                stamp(BusNameStamp::new("bus")),
                stamp(RedeliveryStamp::new(1, None)),
            ],
        ))
        .unwrap();

    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "async",
        serializer as Arc<dyn SerializerInterface>,
    )]));
    let next_middleware = Arc::new(NextMiddleware::default());

    let envelope = MessengerException::wrap_decoding_failure(encoded_envelope, "Could not decode.")
        .with([
            stamp(BusNameStamp::new("bus")),
            stamp(RedeliveryStamp::new(1, None)),
            stamp(SentToFailureTransportStamp::new("async")),
            stamp(RedeliveryStamp::new(0, None)),
            stamp(ReceivedStamp::new("failed")),
        ]);

    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    let envelope = next_middleware.envelope().unwrap();
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    assert_eq!(1, envelope.all_of(BusNameStamp::CLASS).len());
    let retry_counts: Vec<i64> = envelope
        .all_of(RedeliveryStamp::CLASS)
        .iter()
        .filter_map(|s| php2rs_rustfony_messenger::stamp::stamp_as::<RedeliveryStamp>(s))
        .map(RedeliveryStamp::get_retry_count)
        .collect();
    assert_eq!(vec![1, 0], retry_counts);
    assert_eq!(1, envelope.all_of(SentToFailureTransportStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(SerializedMessageStamp::CLASS).len());
}

/// `handleUnverifiedFailure($decodedMessage, $failureBusName,
/// $decodedStamps, $failureSerializer)`.
fn handle_unverified_failure(
    decoded_message: Object,
    failure_bus_name: &str,
    decoded_stamps: Vec<Stamp>,
    failure_serializer: &dyn SerializerInterface,
) -> Result<Envelope> {
    load_fixtures();
    let exception = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(array(vec![("body", Value::from("claim"))])),
        "Could not retrieve the claim.",
    );
    let failure_stamps = vec![
        stamp(BusNameStamp::new(failure_bus_name)),
        stamp(RedeliveryStamp::new(1, None)),
        stamp(TransportMessageIdStamp::new(Value::from("failed_id"))),
        stamp(SentToFailureTransportStamp::new("async")),
    ];
    let encoded_failure = PhpSerializer::new()
        .encode(&Envelope::new(Arc::new(exception), failure_stamps))
        .unwrap();
    let failure = failure_serializer.decode(&encoded_failure).unwrap();
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException",
        failure.message_class()
    );

    let mut stamps = vec![stamp(BusNameStamp::new("the_bus"))];
    stamps.extend(decoded_stamps);
    let serializer = MockSerializer::returning(Envelope::new(decoded_message, stamps));
    let next_middleware = Arc::new(NextMiddleware::default());
    middleware_for("async", serializer).handle(
        failure.with([
            stamp(TransportMessageIdStamp::new(Value::Int(42))),
            stamp(ReceivedStamp::new("async")),
            stamp(AckStamp::new(|_, _| Ok(()))),
        ]),
        &stack_of(&next_middleware),
    )?;
    Ok(next_middleware.envelope().unwrap())
}

/// `SigningSerializer::forMessageTypes(new PhpSerializer(), 'signing-key',
/// [DummyMessage::class])`.
fn for_message_types() -> SigningSerializer {
    let types = vec![DUMMY_MESSAGE.to_owned()];
    SigningSerializer::for_message_types(Arc::new(PhpSerializer::new()), "signing-key", types, None)
        .unwrap()
}

/// `new SigningSerializer(new PhpSerializer(), 'signing-key',
/// [DummyMessage::class])`, which is deprecated.
fn with_signed_message_types() -> SigningSerializer {
    let types = vec![DUMMY_MESSAGE.to_owned()];
    let (serializer, deprecations) = symfony_deprecation_contracts::collect(|| {
        SigningSerializer::with_signed_message_types(
            Arc::new(PhpSerializer::new()),
            "signing-key",
            types,
            None,
        )
    });
    assert_eq!(1, deprecations.len());
    serializer.unwrap()
}

fn bus_names(envelope: &Envelope) -> Vec<String> {
    envelope
        .all_of(BusNameStamp::CLASS)
        .iter()
        .filter_map(|s| stamp_as::<BusNameStamp>(s))
        .map(|stamp| stamp.get_bus_name().to_owned())
        .collect()
}

fn transport_ids(envelope: &Envelope) -> Vec<Value> {
    envelope
        .all_of(TransportMessageIdStamp::CLASS)
        .iter()
        .filter_map(|s| stamp_as::<TransportMessageIdStamp>(s))
        .map(|stamp| stamp.get_id().clone())
        .collect()
}

/// The envelope keeps only the local stamps of the failure.
fn assert_only_local_stamps(envelope: &Envelope) {
    assert_eq!(vec!["the_bus"], bus_names(envelope));
    assert_eq!(0, envelope.all_of(RedeliveryStamp::CLASS).len());
    let sent = envelope
        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        .unwrap();
    assert_eq!("async", sent.get_original_receiver_name());
    assert_eq!(vec![Value::Int(42)], transport_ids(envelope));
    assert_received_with_ack(envelope);
}

fn assert_received_with_ack(envelope: &Envelope) {
    let received = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS);
    assert_eq!("async", received.unwrap().get_transport_name());
    assert_eq!(1, envelope.all_of(AckStamp::CLASS).len());
}

#[test]
fn testItKeepsOnlyTheLocalStampsOfAnUnverifiedFailureThatDecodesToASignedMessage() {
    let envelope = handle_unverified_failure(
        dummy_message("decoded"),
        "the_bus",
        vec![],
        &for_message_types(),
    )
    .unwrap();

    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    assert_only_local_stamps(&envelope);
}

fn assert_rejected_on_another_bus(result: Result<Envelope>) {
    let error = result.unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException",
        error.class()
    );
    let message = error.message().to_string_lossy().into_owned();
    assert!(
        message.contains("the message belongs to the \"the_bus\" bus"),
        "{message}"
    );
}

fn trusted() -> Vec<Stamp> {
    vec![stamp(TrustStamp::trusted())]
}

#[test]
fn testItRejectsAnUnverifiedFailureOnAnotherBusThanTheSignedMessageItDecodesTo() {
    assert_rejected_on_another_bus(handle_unverified_failure(
        std_class(),
        "failed_bus",
        trusted(),
        &PhpSerializer::new(),
    ));
}

#[rstest]
#[case::message_type_that_requires_a_signature(dummy_message("decoded"), vec![])]
#[case::verified_message(std_class(), trusted())]
fn testItRejectsAnUnverifiedFailureOfAFailureTransportThatSignsMessageTypesOnAnotherBusThanTheSignedMessageItDecodesTo(
    #[case] decoded_message: Object,
    #[case] decoded_stamps: Vec<Stamp>,
) {
    assert_rejected_on_another_bus(handle_unverified_failure(
        decoded_message,
        "failed_bus",
        decoded_stamps,
        &with_signed_message_types(),
    ));
}

fn assert_keeps_the_stamps_of_an_unverified_failure(serializer: &dyn SerializerInterface) {
    let envelope =
        handle_unverified_failure(std_class(), "failed_bus", vec![], serializer).unwrap();

    assert_eq!("stdClass", envelope.message_class());
    assert_eq!(vec!["failed_bus"], bus_names(&envelope));
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
    assert_eq!(
        vec![Value::from("failed_id"), Value::Int(42)],
        transport_ids(&envelope)
    );
    assert_received_with_ack(&envelope);
}

#[test]
fn testItKeepsTheStampsOfAnUnverifiedFailureThatDecodesToAMessageWithoutSignature() {
    assert_keeps_the_stamps_of_an_unverified_failure(&PhpSerializer::new());
}

#[test]
fn testItKeepsTheStampsOfAnUnverifiedFailureOfAFailureTransportThatSignsMessageTypesThatDecodesToAMessageWithoutSignature()
 {
    assert_keeps_the_stamps_of_an_unverified_failure(&with_signed_message_types());
}

fn assert_keeps_only_the_local_stamps_of_a_verified_message(serializer: &dyn SerializerInterface) {
    let envelope =
        handle_unverified_failure(std_class(), "the_bus", trusted(), serializer).unwrap();

    assert_only_local_stamps(&envelope);
}

#[test]
fn testItKeepsOnlyTheLocalStampsOfAnUnverifiedFailureThatDecodesToAVerifiedMessage() {
    assert_keeps_only_the_local_stamps_of_a_verified_message(&PhpSerializer::new());
}

#[test]
fn testItKeepsOnlyTheLocalStampsOfAnUnverifiedFailureOfAFailureTransportThatSignsMessageTypesThatDecodesToAVerifiedMessage()
 {
    assert_keeps_only_the_local_stamps_of_a_verified_message(&with_signed_message_types());
}

#[rstest]
#[case::both_verified(Some(true), Some(true), Some(true))]
#[case::message_verified_failure_not(Some(false), Some(true), Some(false))]
#[case::message_verified_failure_not_checked(None, Some(true), Some(false))]
#[case::failure_verified_message_not(Some(true), Some(false), Some(false))]
#[case::failure_verified_message_not_checked(Some(true), None, Some(false))]
#[case::none_checked(None, None, None)]
fn testTheDecodedMessageIsTrustedOnlyWhenTheFailureThatCarriedItWasTrustedToo(
    #[case] failure_verified: Option<bool>,
    #[case] message_verified: Option<bool>,
    #[case] expected: Option<bool>,
) {
    let create_stamps = |verified: Option<bool>| -> Vec<Stamp> {
        verified
            .map(|verified| {
                stamp(if verified {
                    TrustStamp::trusted()
                } else {
                    TrustStamp::untrusted()
                })
            })
            .into_iter()
            .collect()
    };
    let decoded = Envelope::new(dummy_message("decoded"), create_stamps(message_verified));
    let next_middleware = Arc::new(NextMiddleware::default());

    let failure = array(vec![("body", Value::from("body"))]);
    let failure = wrap(failure, "Could not decode.", None)
        .with([stamp(ReceivedStamp::new("async"))])
        .with(create_stamps(failure_verified));
    middleware_for("async", MockSerializer::returning(decoded))
        .handle(failure, &stack_of(&next_middleware))
        .unwrap();

    let envelope = next_middleware.envelope().unwrap();
    assert!(envelope.all_of(TrustStamp::CLASS).len() <= 1);
    let trust = envelope.last_of::<TrustStamp>(TrustStamp::CLASS);
    assert_eq!(expected, trust.map(|stamp| stamp.is_trusted()));
}

#[test]
fn testItAddsTheDefaultStampsOfTheDecodedMessageThatTheEnvelopeDoesNotCarry() {
    register_default_stamps_provider::<DefaultStampsProviderDummyMessage>();
    // provideDefaultStamps()
    for (name, failed_stamps, decoded_stamps, expected_delay) in [
        ("missing", vec![], vec![], 1),
        (
            "carried by the failed envelope",
            vec![stamp(DelayStamp::new(5))],
            vec![],
            5,
        ),
        (
            "decoded with the message",
            vec![],
            vec![stamp(DelayStamp::new(5))],
            5,
        ),
    ] {
        let message = Arc::new(DefaultStampsProviderDummyMessage {
            message: "decoded".to_owned(),
        });
        let serializer = MockSerializer::returning(Envelope::new(message, decoded_stamps));
        let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
            "async",
            serializer as Arc<dyn SerializerInterface>,
        )]));
        let next_middleware = Arc::new(NextMiddleware::default());

        let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None)
            .with([stamp(ReceivedStamp::new("async"))])
            .with(failed_stamps);

        middleware
            .handle(envelope, &stack_of(&next_middleware))
            .unwrap();

        let envelope = next_middleware.envelope().unwrap();
        assert_eq!(
            DEFAULT_STAMPS_PROVIDER_DUMMY_MESSAGE,
            envelope.message_class(),
            "{name}"
        );
        let delays: Vec<i64> = envelope
            .all_of(DelayStamp::CLASS)
            .iter()
            .filter_map(|s| php2rs_rustfony_messenger::stamp::stamp_as::<DelayStamp>(s))
            .map(DelayStamp::get_delay)
            .collect();
        assert_eq!(vec![expected_delay], delays, "{name}");
    }
}

#[test]
fn testItThrowsWhenNoReceivedStampAndNoSentToFailureStamp() {
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![]));

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None);

    let error = middleware
        .handle(envelope, &StackMiddleware::new(None))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Messenger\\Exception\\LogicException"));
    assert!(error.message().to_string_lossy().contains("ReceivedStamp"));
}

#[test]
fn testItThrowsAnUnrecoverableFailureWhenDecodingThrows() {
    let thrown = decoding_failed("boom");
    let serializer = MockSerializer::throwing(Arc::clone(&thrown));
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "transport",
        serializer as Arc<dyn SerializerInterface>,
    )]));

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None)
        .with([stamp(ReceivedStamp::new("transport"))]);

    let e = middleware
        .handle(envelope, &StackMiddleware::new(None))
        .expect_err("An exception should have been thrown.");
    assert!(
        e.is_a("Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException")
    );
    assert_eq!("boom", e.message().to_string_lossy());
    assert!(Arc::ptr_eq(&thrown, &e.previous().unwrap()));
}

#[test]
fn testItThrowsTheUnrecoverableCauseWhenDecodingThrows() {
    let cause: Throwable = Arc::new(MessengerException::new(
        ExceptionClass::UnrecoverableMessageHandling,
        "Invalid signature.",
    ));
    let serializer = MockSerializer::throwing(Arc::new(
        MessengerException::new(
            ExceptionClass::MessageDecodingFailed(PhpArray::new()),
            "Invalid signature.",
        )
        .with_previous(Arc::clone(&cause)),
    ));
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "transport",
        serializer as Arc<dyn SerializerInterface>,
    )]));

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None)
        .with([stamp(ReceivedStamp::new("transport"))]);

    let e = middleware
        .handle(envelope, &StackMiddleware::new(None))
        .expect_err("An exception should have been thrown.");
    assert!(Arc::ptr_eq(&cause, &e));
}

#[test]
fn testItThrowsAnUnrecoverableFailureWhenTheInnerSerializerOfASigningSerializerThrows() {
    struct Inner;

    impl SerializerInterface for Inner {
        fn decode(&self, _encoded_envelope: &PhpArray) -> Result<Envelope> {
            Err(decoding_failed("boom"))
        }

        fn encode(&self, _envelope: &Envelope) -> Result<PhpArray> {
            Ok(array(vec![("body", Value::from("body"))]))
        }
    }

    crate::signing_serializer_test::load();
    let serializer = Arc::new(
        SigningSerializer::with_signed_message_types(
            Arc::new(Inner),
            "secret-key",
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .unwrap(),
    );
    let encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "transport",
        serializer as Arc<dyn SerializerInterface>,
    )]));

    let envelope = wrap(encoded, "boom", None).with([stamp(ReceivedStamp::new("transport"))]);

    let e = middleware
        .handle(envelope, &StackMiddleware::new(None))
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException")
    );
    assert!(e.message().to_string_lossy().contains("boom"));
}

#[test]
fn testItThrowsTheDecodingFailureWhenDecodingStillFails() {
    let failed = wrap(
        encoded(PhpArray::new()),
        "Could not decode.",
        Some(thrown("RuntimeException", "Class not found.")),
    );
    let serializer = MockSerializer::returning(failed.clone());
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "transport",
        serializer as Arc<dyn SerializerInterface>,
    )]));

    let e = middleware
        .handle(
            failed.with([stamp(ReceivedStamp::new("transport"))]),
            &StackMiddleware::new(None),
        )
        .expect_err("An exception should have been thrown.");
    let failure = failed
        .get_message()
        .downcast_ref::<MessengerException>()
        .unwrap();
    let thrown = php2rs_rustfony_messenger::exception::downcast::<MessengerException>(&e).unwrap();
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"));
    assert_eq!(failure.message, thrown.message);
    assert_eq!(failure.encoded_envelope(), thrown.encoded_envelope());
    assert!(Arc::ptr_eq(
        failure.previous.as_ref().unwrap(),
        thrown.previous.as_ref().unwrap()
    ));
}

#[test]
fn testItThrowsTheUnrecoverableCauseWhenDecodingStillFails() {
    let cause: Throwable = Arc::new(MessengerException::new(
        ExceptionClass::UnrecoverableMessageHandling,
        "Invalid signature.",
    ));
    let failed = wrap(
        encoded(PhpArray::new()),
        "Invalid signature.",
        Some(Arc::clone(&cause)),
    );
    let serializer = MockSerializer::returning(failed.clone());
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "transport",
        serializer as Arc<dyn SerializerInterface>,
    )]));

    let e = middleware
        .handle(
            failed.with([stamp(ReceivedStamp::new("transport"))]),
            &StackMiddleware::new(None),
        )
        .expect_err("An exception should have been thrown.");
    assert!(Arc::ptr_eq(&cause, &e));
}

#[test]
fn testItIgnoresRegularMessages() {
    let serializer = MockSerializer::returning(Envelope::new(dummy_message("never"), vec![]));
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "async",
        Arc::clone(&serializer) as Arc<dyn SerializerInterface>,
    )]));

    let envelope = Envelope::new(dummy_message("ok"), vec![]);

    middleware
        .handle(envelope, &StackMiddleware::new(None))
        .unwrap();
    assert_eq!(0, serializer.calls().len());
}
