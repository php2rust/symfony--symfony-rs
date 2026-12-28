//! Upstream: symfony/messenger Tests/Transport/Serialization/InteropSerializerTest.php

use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{Result, ThrowableInterface as _, thrown};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, CausationStamp, CorrelationStamp, DelayStamp, ErrorDetailsStamp, HandledStamp,
    MessageIdStamp, ReceivedStamp, RedeliveryStamp, SentToFailureTransportStamp,
    SerializedMessageStamp, Stamp, TrustStamp,
};
use php2rs_rustfony_messenger::transport::serialization::{
    InteropSerializer, MessageType, MessageTypeAwareSerializerInterface as _, Serializer,
    SerializerInterface as _, StampHeaderMapperInterface,
};

use crate::claim_check_serializer_test::assert_message_type_deprecation;
use crate::failure_integration_test::assert_dummy_message;
use crate::php_serializer_test::decoding_failure;
use crate::serializer_test::{dummy, stamp_header};
use crate::support::{DUMMY_MESSAGE, string_array};

const NO_TYPE: &str =
    "Encoded envelope does not have a \"type\" header and the message type closure returned null.";

fn serializer(message_type: Option<MessageType>) -> InteropSerializer {
    LazyLock::force(&crate::serializer_test::DUMMY);
    InteropSerializer::new(Arc::new(Serializer::create().unwrap()), message_type)
}

fn hello(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy("Hello"), stamps)
}

/// `['body' => $body, 'headers' => $headers]`.
fn encoded(body: impl Into<Value>, headers: PhpArray) -> PhpArray {
    let mut encoded = PhpArray::new();
    encoded.insert("body", body.into());
    encoded.insert("headers", Value::Array(headers));
    encoded
}

const HELLO: &str = "{\"message\":\"Hello\"}";

fn typed(headers: &[(&str, &str)]) -> PhpArray {
    let mut all = vec![("type", DUMMY_MESSAGE)];
    all.extend_from_slice(headers);
    encoded(HELLO, string_array(&all))
}

fn headers_of(encoded: &PhpArray) -> PhpArray {
    match encoded.get(&"headers".into()) {
        Some(Value::Array(headers)) => headers.clone(),
        _ => PhpArray::new(),
    }
}

fn stamp_headers(encoded: &PhpArray) -> Vec<String> {
    headers_of(encoded)
        .iter()
        .map(|(name, _)| String::from_utf8_lossy(&name.bytes()).into_owned())
        .filter(|name| name.starts_with("X-Message-Stamp-"))
        .collect()
}

fn assert_message_ids(expected: &[&str], envelope: &Envelope) {
    let ids: Vec<Value> = envelope
        .all_of(MessageIdStamp::CLASS)
        .iter()
        .map(|stamp| Value::Array(stamp.properties()))
        .collect();
    let expected: Vec<Value> = expected
        .iter()
        .map(|id| {
            Value::Array(php2rs_compatibility_tools::value::PhpObject::properties(
                &MessageIdStamp::new(*id),
            ))
        })
        .collect();
    assert_eq!(expected, ids);
}

/// `static fn (array $encodedEnvelope) => str_contains($encodedEnvelope['body'], '"message"')
/// ? DummyMessage::class : null`.
fn tell_type() -> MessageType {
    MessageType::closure(|encoded_envelope| {
        let Some(Value::String(body)) = encoded_envelope.get(&"body".into()) else {
            panic!("the body is not a string");
        };
        Ok(body
            .to_string_lossy()
            .contains("\"message\"")
            .then(|| DUMMY_MESSAGE.to_owned()))
    })
}

/// `static fn () => throw new \LogicException('The type header must be used.')`.
fn never_told() -> MessageType {
    MessageType::closure(|_| {
        Err(thrown("LogicException", "The type header must be used.")) as Result<Option<String>>
    })
}

#[test]
fn testEncodeSendsNoStamps() {
    let serializer = serializer(None);

    let encoded = serializer
        .encode(&hello(vec![Arc::new(BusNameStamp::new("command.bus"))]))
        .unwrap();

    assert_eq!(Vec::<String>::new(), stamp_headers(&encoded));
    let decoded = serializer
        .decode(&encoded)
        .unwrap()
        .without_all(SerializedMessageStamp::CLASS);
    assert_dummy_message("Hello", decoded.get_message());
    assert_eq!(0, decoded.all().len());
}

#[test]
fn testEncodeKeepsStampsOfReceivedMessagesForRetries() {
    let serializer = serializer(None);

    let encoded = serializer
        .encode(&hello(vec![
            Arc::new(ReceivedStamp::new("async")),
            Arc::new(RedeliveryStamp::new(2, None)),
        ]))
        .unwrap();

    assert_eq!(
        2,
        RedeliveryStamp::get_retry_count_from_envelope(&serializer.decode(&encoded).unwrap())
    );
}

#[test]
fn testRetriesKeepOnlyTheStampsThatCountAndDescribeFailures() {
    let serializer = serializer(None);
    let error_details = ErrorDetailsStamp::create(&thrown("RuntimeException", "Handling failed."));

    let encoded = serializer
        .encode(&hello(vec![
            Arc::new(ReceivedStamp::new("async")),
            Arc::new(BusNameStamp::new("command.bus")),
            Arc::new(HandledStamp::new(Value::Null, "App\\Handler::__invoke")),
            Arc::new(DelayStamp::new(1000)),
            Arc::new(error_details.clone()),
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(RedeliveryStamp::new(0, None)),
        ]))
        .unwrap();

    assert_eq!(
        vec![
            stamp_header(ErrorDetailsStamp::CLASS),
            stamp_header(SentToFailureTransportStamp::CLASS),
            stamp_header(RedeliveryStamp::CLASS),
        ],
        stamp_headers(&encoded)
    );

    let envelope = serializer.decode(&encoded).unwrap();

    assert_eq!(0, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
    assert_eq!(
        Some("async".to_owned()),
        envelope
            .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
            .map(|stamp| stamp.get_original_receiver_name().to_owned())
    );
    assert!(
        error_details.equals(
            envelope
                .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
                .as_ref()
        )
    );
    assert_eq!(
        vec![
            ErrorDetailsStamp::CLASS,
            SentToFailureTransportStamp::CLASS,
            RedeliveryStamp::CLASS,
            SerializedMessageStamp::CLASS,
        ],
        envelope
            .all()
            .iter()
            .map(|(class, _)| class.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn testDecodeIgnoresNegativeRetryCounts() {
    let envelope = serializer(None)
        .decode(&typed(&[(
            &stamp_header(RedeliveryStamp::CLASS),
            "[{\"retryCount\":-1000000}]",
        )]))
        .unwrap();

    assert_dummy_message("Hello", envelope.get_message());
    assert!(envelope.last(RedeliveryStamp::CLASS).is_none());
    assert_eq!(0, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
}

#[test]
fn testDecodeIgnoresTheOtherStampsOfRetries() {
    let envelope = serializer(None)
        .decode(&typed(&[
            (
                &stamp_header(HandledStamp::CLASS),
                "[{\"result\":null,\"handlerName\":\"App\\\\Handler::__invoke\"}]",
            ),
            (
                &stamp_header(BusNameStamp::CLASS),
                "[{\"busName\":\"command.bus\"}]",
            ),
            (
                &stamp_header(RedeliveryStamp::CLASS),
                "[{\"retryCount\":1}]",
            ),
        ]))
        .unwrap();

    assert_dummy_message("Hello", envelope.get_message());
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
    assert!(envelope.last(HandledStamp::CLASS).is_none());
    assert!(envelope.last(BusNameStamp::CLASS).is_none());
}

#[test]
fn testEncodeSendsNoStampsOfReceivedMessagesRelayedToAnotherTransport() {
    let encoded = serializer(None)
        .encode(&hello(vec![
            Arc::new(ReceivedStamp::new("outbox")),
            Arc::new(BusNameStamp::new("command.bus")),
        ]))
        .unwrap();

    assert_eq!(Vec::<String>::new(), stamp_headers(&encoded));
}

#[test]
fn testDecodeIgnoresUnknownStamps() {
    let envelope = serializer(None)
        .decode(&typed(&[
            (&stamp_header("App\\Stamp\\UnknownStamp"), "[{}]"),
            (
                &stamp_header(RedeliveryStamp::CLASS),
                "[{\"retryCount\":1}]",
            ),
        ]))
        .unwrap();

    assert_dummy_message("Hello", envelope.get_message());
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
}

#[test]
fn testDecodeIgnoresTheStampsOfMessagesThatAreNotRetried() {
    let envelope = serializer(None)
        .decode(&typed(&[(
            &stamp_header(BusNameStamp::CLASS),
            "[{\"busName\":\"app_a.bus\"}]",
        )]))
        .unwrap();

    assert_dummy_message("Hello", envelope.get_message());
    assert!(envelope.last(BusNameStamp::CLASS).is_none());
}

#[test]
fn testDecodeUsesTheGivenMessageTypeWhenTheTypeHeaderIsMissing() {
    let envelope = serializer(Some(DUMMY_MESSAGE.into()))
        .decode(&encoded(HELLO, PhpArray::new()))
        .unwrap();

    assert_dummy_message("Hello", envelope.get_message());
}

#[test]
fn testDecodeResolvesTheMessageTypeWithTheGivenClosure() {
    let serializer = serializer(Some(tell_type()));

    assert_dummy_message(
        "Hello",
        serializer
            .decode(&php_array! { "body" => HELLO })
            .unwrap()
            .get_message(),
    );
    for body in [
        Value::from("{\"other\":\"Hello\"}"),
        Value::Array(php_array!["\"message\""]),
    ] {
        let mut encoded = PhpArray::new();
        encoded.insert("body", body);
        assert!(decoding_failure(&serializer.decode(&encoded).unwrap()).is_some());
    }
}

#[test]
fn testDecodeFailsWithAClearMessageWhenTheGivenClosureCannotTellTheMessageType() {
    let serializer = serializer(Some(MessageType::closure(|_| Ok(None))));
    let message = |envelope: &Envelope| {
        decoding_failure(envelope)
            .expect("a MessageDecodingFailedException")
            .message()
            .to_string_lossy()
            .into_owned()
    };

    let envelope = serializer.decode(&encoded(HELLO, PhpArray::new())).unwrap();
    assert_eq!(NO_TYPE, message(&envelope));

    let envelope = serializer
        .decode(&encoded(
            HELLO,
            string_array(&[(
                &stamp_header(RedeliveryStamp::CLASS),
                "[{\"retryCount\":2}]",
            )]),
        ))
        .unwrap();
    assert_eq!(NO_TYPE, message(&envelope));
    assert_eq!(2, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
}

#[test]
fn testTheTypeHeaderWinsOverTheGivenMessageType() {
    let envelope = serializer(Some(never_told())).decode(&typed(&[])).unwrap();

    assert_dummy_message("Hello", envelope.get_message());
}

#[test]
fn testGetMessageTypeUsesTheTypeHeaderThenTheGivenMessageType() {
    let get = |serializer: &InteropSerializer, encoded: &PhpArray| {
        let (message_type, deprecations) =
            symfony_deprecation_contracts::collect(|| serializer.get_message_type(encoded, true));
        assert_message_type_deprecation(InteropSerializer::CLASS, &deprecations);
        message_type
    };
    let dummy_message = Some(DUMMY_MESSAGE.to_owned());

    assert_eq!(
        dummy_message,
        get(
            &serializer(Some(DUMMY_MESSAGE.into())),
            &encoded(HELLO, PhpArray::new())
        )
    );

    let telling = serializer(Some(tell_type()));
    assert_eq!(
        dummy_message,
        get(&telling, &php_array! { "body" => HELLO })
    );
    assert_eq!(
        None,
        get(&telling, &php_array! { "body" => "{\"other\":\"Hello\"}" })
    );
    let mut invalid = PhpArray::new();
    invalid.insert("body", Value::Array(php_array!["\"message\""]));
    assert_eq!(None, get(&telling, &invalid));

    assert_eq!(
        dummy_message,
        get(&serializer(Some(never_told())), &typed(&[]))
    );
}

#[test]
fn testIdentityStampsTravelAsPlainHeaders() {
    let serializer = serializer(None);

    let encoded = serializer
        .encode(&hello(vec![
            Arc::new(MessageIdStamp::new("message-id")),
            Arc::new(CorrelationStamp::new("correlation-id")),
            Arc::new(CausationStamp::new("causation-id")),
        ]))
        .unwrap();

    assert_eq!(
        string_array(&[
            ("type", DUMMY_MESSAGE),
            ("Content-Type", "application/json"),
            ("message_id", "message-id"),
            ("correlation_id", "correlation-id"),
            ("causation_id", "causation-id"),
        ]),
        headers_of(&encoded)
    );

    let envelope = serializer.decode(&encoded).unwrap();
    let single = |class: &str, expected: Stamp| {
        let stamps = envelope.all_of(class);
        assert_eq!(1, stamps.len());
        assert_eq!(expected.properties(), stamps[0].properties());
    };

    assert_message_ids(&["message-id"], &envelope);
    single(
        CorrelationStamp::CLASS,
        Arc::new(CorrelationStamp::new("correlation-id")),
    );
    single(
        CausationStamp::CLASS,
        Arc::new(CausationStamp::new("causation-id")),
    );
}

#[test]
fn testRetriesKeepOneStampOfEachMappedClass() {
    let serializer = serializer(None);

    let mut encoded = serializer
        .encode(&hello(vec![
            Arc::new(ReceivedStamp::new("async")),
            Arc::new(RedeliveryStamp::new(1, None)),
            Arc::new(MessageIdStamp::new("message-id")),
        ]))
        .unwrap();

    let mut headers = headers_of(&encoded);
    assert_eq!(
        Some(&Value::from("message-id")),
        headers.get(&"message_id".into())
    );
    assert_message_ids(&["message-id"], &serializer.decode(&encoded).unwrap());

    headers.insert(
        stamp_header(MessageIdStamp::CLASS),
        Value::from("[{\"id\":\"message-id\"}]"),
    );
    encoded.insert("headers", Value::Array(headers));

    assert_message_ids(&["message-id"], &serializer.decode(&encoded).unwrap());
}

/// `createMapper($headers, $stamps, $received)`.
#[derive(Default)]
struct Mapper {
    headers: PhpArray,
    stamps: Vec<Stamp>,
    received: Mutex<Vec<PhpArray>>,
    /// `$this->seen`: the classes of the stamps of the last envelope.
    seen: Mutex<Vec<String>>,
}

impl StampHeaderMapperInterface for Mapper {
    fn to_headers(&self, envelope: &Envelope) -> PhpArray {
        *self.seen.lock().unwrap() = envelope
            .all()
            .iter()
            .map(|(class, _)| class.clone())
            .collect();
        self.headers.clone()
    }

    fn to_stamps(&self, headers: &PhpArray) -> Vec<Stamp> {
        self.received.lock().unwrap().push(headers.clone());
        self.stamps.clone()
    }
}

fn mapper(headers: &[(&str, &str)], stamps: Vec<Stamp>) -> Arc<Mapper> {
    Arc::new(Mapper {
        headers: string_array(headers),
        stamps,
        ..Mapper::default()
    })
}

fn message_id(id: &str) -> Stamp {
    Arc::new(MessageIdStamp::new(id))
}

#[test]
fn testTheHeadersOfTheInnerSerializerWinOverTheHeadersOfMappers() {
    let serializer = serializer(None).with_stamp_header_mappers(vec![mapper(
        &[
            ("type", "App\\Message"),
            ("Content-Type", "text/plain"),
            (
                &stamp_header(RedeliveryStamp::CLASS),
                "[{\"retryCount\":9}]",
            ),
            ("tenant", "acme"),
        ],
        Vec::new(),
    )]);

    let encoded = serializer.encode(&hello(Vec::new())).unwrap();
    assert_eq!(
        string_array(&[
            ("type", DUMMY_MESSAGE),
            ("Content-Type", "application/json"),
            ("tenant", "acme"),
        ]),
        headers_of(&encoded)
    );

    let encoded = serializer
        .encode(&hello(vec![
            Arc::new(ReceivedStamp::new("async")),
            Arc::new(RedeliveryStamp::new(2, None)),
        ]))
        .unwrap();
    assert_eq!(
        2,
        RedeliveryStamp::get_retry_count_from_envelope(&serializer.decode(&encoded).unwrap())
    );
}

#[test]
fn testTheFirstMapperWins() {
    let serializer = serializer(None).with_stamp_header_mappers(vec![
        mapper(&[("message_id", "first")], vec![message_id("first")]),
        mapper(&[("message_id", "second")], vec![message_id("second")]),
    ]);

    assert_eq!(
        Some(&Value::from("first")),
        headers_of(&serializer.encode(&hello(Vec::new())).unwrap()).get(&"message_id".into())
    );
    assert_message_ids(&["first"], &serializer.decode(&typed(&[])).unwrap());
}

#[test]
fn testMappersReadTheHeadersAsReceived() {
    let mapper = mapper(&[], Vec::new());
    let serializer = serializer(Some(DUMMY_MESSAGE.into()))
        .with_stamp_header_mappers(vec![Arc::clone(&mapper) as _]);
    let headers = string_array(&[
        (
            &stamp_header(BusNameStamp::CLASS),
            "[{\"busName\":\"app_a.bus\"}]",
        ),
        ("tenant", "acme"),
    ]);

    serializer.decode(&encoded(HELLO, headers.clone())).unwrap();

    assert_eq!(vec![headers], *mapper.received.lock().unwrap());
}

#[test]
fn testDecodingFailuresKeepTheMappedStamps() {
    // provideDecodingFailures()
    for (name, message_type, encoded_envelope) in [
        (
            "invalid body",
            None,
            encoded(
                "{\"message\":",
                string_array(&[("type", DUMMY_MESSAGE), ("message_id", "message-id")]),
            ),
        ),
        (
            "no type header",
            None,
            encoded(HELLO, string_array(&[("message_id", "message-id")])),
        ),
        (
            "unknown type",
            Some(MessageType::closure(|_| Ok(None))),
            encoded(HELLO, string_array(&[("message_id", "message-id")])),
        ),
    ] {
        let envelope = serializer(message_type).decode(&encoded_envelope).unwrap();

        assert!(decoding_failure(&envelope).is_some(), "{name}");
        assert_message_ids(&["message-id"], &envelope);
    }
}

#[test]
fn testMappersDoNotSeeNonSendableStamps() {
    let mapper = mapper(&[], Vec::new());
    let serializer = serializer(None).with_stamp_header_mappers(vec![Arc::clone(&mapper) as _]);

    serializer
        .encode(&hello(vec![
            Arc::new(ReceivedStamp::new("async")),
            Arc::new(TrustStamp::trusted()),
            message_id("message-id"),
        ]))
        .unwrap();

    assert_eq!(
        vec![MessageIdStamp::CLASS.to_owned()],
        *mapper.seen.lock().unwrap()
    );
}

#[test]
fn testDecodeIgnoresNonSendableStampsReturnedByMappers() {
    let serializer = serializer(None).with_stamp_header_mappers(vec![mapper(
        &[],
        vec![
            Arc::new(ReceivedStamp::new("forged")),
            Arc::new(TrustStamp::trusted()),
            message_id("message-id"),
        ],
    )]);

    let envelope = serializer.decode(&typed(&[])).unwrap();

    assert!(envelope.last(ReceivedStamp::CLASS).is_none());
    assert!(envelope.last(TrustStamp::CLASS).is_none());
    assert_message_ids(&["message-id"], &envelope);
}

#[test]
fn testNoMapperDisablesMapping() {
    let serializer = serializer(None).with_stamp_header_mappers(Vec::new());

    let encoded = serializer
        .encode(&hello(vec![message_id("message-id")]))
        .unwrap();
    assert!(!headers_of(&encoded).contains_key(&"message_id".into()));
    assert!(
        serializer
            .decode(&typed(&[("message_id", "message-id")]))
            .unwrap()
            .last(MessageIdStamp::CLASS)
            .is_none()
    );
}
