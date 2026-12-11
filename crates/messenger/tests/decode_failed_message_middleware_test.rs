//! Port of Symfony\Component\Messenger\Tests\Middleware\DecodeFailedMessageMiddlewareTest.php.
//!
//! Upstream: symfony/messenger Tests/Middleware/DecodeFailedMessageMiddlewareTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::container::{ContainerInterface, ServiceMap};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable, thrown};
use symfony_messenger::message::register_default_stamps_provider;
use symfony_messenger::middleware::{
    DecodeFailedMessageMiddleware, Middleware, MiddlewareInterface, StackInterface, StackMiddleware,
};
use symfony_messenger::stamp::{
    AckStamp, BusNameStamp, DelayStamp, ReceivedStamp, RedeliveryStamp,
    SentToFailureTransportStamp, SerializedMessageStamp, Stamp,
};
use symfony_messenger::transport::serialization::{
    Serializer, SerializerInterface, SigningSerializer,
};

use crate::add_default_stamps_middleware_test::{
    CLASS as DEFAULT_STAMPS_PROVIDER_DUMMY_MESSAGE, DefaultStampsProviderDummyMessage,
};
use crate::support::{DUMMY_MESSAGE, dummy_message};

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

fn stamp(stamp: impl symfony_messenger::stamp::StampInterface) -> Stamp {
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

#[test]
fn testItUsesOriginalTransportNameWhenRetryingFromFailureTransport() {
    let decoded_envelope = Envelope::new(dummy_message("decoded"), vec![]);
    let serializer = MockSerializer::returning(decoded_envelope);
    // 'async' is the original transport, 'failed' is the failure transport
    let middleware = DecodeFailedMessageMiddleware::new(locator(vec![(
        "async",
        Arc::clone(&serializer) as Arc<dyn SerializerInterface>,
    )]));
    let next_middleware = Arc::new(NextMiddleware::default());

    let envelope = wrap(encoded(PhpArray::new()), "Could not decode.", None).with([
        stamp(ReceivedStamp::new("failed")),
        stamp(SentToFailureTransportStamp::new("async")),
    ]);

    middleware
        .handle(envelope, &stack_of(&next_middleware))
        .unwrap();

    assert_eq!(vec![encoded(PhpArray::new())], serializer.calls());
    assert_eq!(
        DUMMY_MESSAGE,
        next_middleware.envelope().unwrap().message_class()
    );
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
        .filter_map(|s| symfony_messenger::stamp::stamp_as::<RedeliveryStamp>(s))
        .map(RedeliveryStamp::get_retry_count)
        .collect();
    assert_eq!(vec![1, 0], retry_counts);
    assert_eq!(1, envelope.all_of(SentToFailureTransportStamp::CLASS).len());
    assert_eq!(1, envelope.all_of(SerializedMessageStamp::CLASS).len());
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
            .filter_map(|s| symfony_messenger::stamp::stamp_as::<DelayStamp>(s))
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
    let serializer = Arc::new(SigningSerializer::new(
        Arc::new(Inner),
        "secret-key",
        vec![DUMMY_MESSAGE.to_owned()],
        None,
    ));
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
    let thrown = symfony_messenger::exception::downcast::<MessengerException>(&e).unwrap();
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
