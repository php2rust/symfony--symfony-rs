//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisReceiverTest.php.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisReceiverTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_redis_messenger::transport::{
    ConnectionInterface, RedisReceivedStamp, RedisReceiver,
};
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Throwable};
use symfony_messenger::stamp::TransportMessageIdStamp;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{
    PhpSerializer, SerializerInterface, SigningSerializer,
};

use crate::support::{
    Expect, ExternalMessage, ExternalMessageSerializer, MockConnection, MockSerializer,
    assert_object_equals, default_serializer, dummy, dummy_headers, entry, envelope_json,
    json_encode, list_of, map, message_data, object_serializer,
};

const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// `json_encode(['body' => '{"message": "<message>"}', 'headers' => ['type' => DummyMessage::class]])`.
fn dummy_json(message: &str) -> String {
    envelope_json(&format!("{{\"message\": \"{message}\"}}"), dummy_headers())
}

/// A Redis entry of a `DummyMessage` encoded by the `Serializer`.
fn dummy_entry(id: impl Into<Value>, message: &str) -> Value {
    entry(id, message_data(&dummy_json(message)))
}

fn receiver(
    connection: &Arc<MockConnection>,
    serializer: Arc<dyn SerializerInterface>,
) -> RedisReceiver {
    RedisReceiver::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        Some(serializer),
    )
}

fn transport_message_id(envelope: &Envelope) -> Option<Value> {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map(|s| s.get_id().clone())
}

fn redis_received_id(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<RedisReceivedStamp>(RedisReceivedStamp::CLASS)
        .map(|s| s.get_id().to_owned())
}

fn external_entry() -> Value {
    entry(
        2,
        message_data(&json_encode(&map(vec![
            ("foo", Value::from("fooValue")),
            ("bar", map(vec![("baz", Value::from("bazValue"))])),
        ]))),
    )
}

fn external_message() -> php2rs_compatibility_tools::value::Object {
    let mut bar = PhpArray::new();
    bar.insert("baz", Value::from("bazValue"));
    Arc::new(ExternalMessage {
        foo: "fooValue".to_owned(),
        bar,
    })
}

fn serialized_entry() -> Value {
    let json = dummy_json("Hi");
    entry(
        3,
        map(vec![(
            "message",
            Value::String(php2rs_compatibility_tools::value::serialize::serialize(
                &Value::from(json.as_str()),
            )),
        )]),
    )
}

#[rstest]
#[case::case_0(dummy_entry(1, "Hi"), dummy("Hi"), object_serializer())]
#[case::entry_added_with_the_PHP_serializer_of_the_Redis_extension(
    serialized_entry(),
    dummy("Hi"),
    object_serializer()
)]
#[case::case_2(
    external_entry(),
    external_message(),
    Arc::new(ExternalMessageSerializer)
)]
fn testItReturnsTheDecodedMessageToTheHandler(
    #[case] redis_envelope: Value,
    #[case] expected_message: php2rs_compatibility_tools::value::Object,
    #[case] serializer: Arc<dyn SerializerInterface>,
) {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![redis_envelope.clone()])),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());
    let actual_envelope = &actual_envelopes[0];
    assert_object_equals(&expected_message, actual_envelope.get_message());

    let id = transport_message_id(actual_envelope).expect("TransportMessageIdStamp");
    let Value::Array(redis_envelope) = redis_envelope else {
        unreachable!()
    };
    assert_eq!(redis_envelope.get(&"id".into()), Some(&id));
}

#[test]
fn testGetUsesFetchSizeWhenProvided() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::once()
            .with(vec![Value::Int(7)])
            .returns(list_of(vec![dummy_entry(1, "Hi")])),
    );

    let receiver = receiver(&connection, object_serializer());
    let actual_envelopes = receiver.get(Some(7)).unwrap();

    assert_eq!(1, actual_envelopes.len());
}

#[test]
fn testItReturnsMultipleDecodedMessagesWhenAvailable() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![
            dummy_entry("1", "Hi"),
            dummy_entry("2", "Hello"),
        ])),
    );

    let receiver = receiver(&connection, object_serializer());

    let envelopes = receiver.get(Some(2)).unwrap();

    assert_eq!(2, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
    assert_object_equals(&dummy("Hello"), envelopes[1].get_message());
}

#[test]
fn testGetRefetchesAfterAllNullDataBatchWithoutGrowingTheStack() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::exactly(2).consecutive(vec![
            list_of(vec![entry("1", Value::Null), entry("2", Value::Null)]),
            Value::Null,
        ]),
    );
    connection.on("reject", Expect::exactly(2));

    let receiver = receiver(&connection, object_serializer());

    assert!(receiver.get(None).unwrap().is_empty());
}

#[rstest]
#[case::case_0(dummy_entry(1, "Hi"))]
#[case::case_1(external_entry())]
fn testItRejectTheMessageIfThereIsAMessageDecodingFailedException(#[case] redis_envelope: Value) {
    let serializer = Arc::new(MockSerializer {
        decode: Box::new(|_| {
            Err(
                MessengerException::new(ExceptionClass::MessageDecodingFailed(PhpArray::new()), "")
                    .into_throwable(),
            )
        }),
        encode: Box::new(|_| Ok(PhpArray::new())),
    });

    let connection = Arc::new(MockConnection::new());
    connection.on("get", Expect::any().returns(list_of(vec![redis_envelope])));

    let receiver = receiver(&connection, serializer);
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert_eq!(DECODING_FAILED, envelopes[0].get_message().class());
}

/// The depth of the stack is the address of a local variable here.
#[test]
fn testSkippingDeletedEntriesDoesNotGrowTheCallStack() {
    let connection = Arc::new(MockConnection::new());
    let depths = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&depths);
    connection.on(
        "get",
        Expect::any().callback(move |_| {
            let marker = 0_u8;
            let mut depths = seen.lock().unwrap();
            depths.push(std::ptr::from_ref(&marker).addr());

            Ok(if depths.len() > 10 {
                Value::Null
            } else {
                list_of(vec![entry(depths.len().to_string(), Value::Null)])
            })
        }),
    );
    connection.on("reject", Expect::exactly(10));

    let receiver = receiver(&connection, Arc::new(PhpSerializer::new()));
    assert!(receiver.get(None).unwrap().is_empty());
    let depths = depths.lock().unwrap();
    assert_eq!(depths.first(), depths.last());
}

#[test]
fn testItRejectsAStreamEntryThatIsNotAMessengerEnvelope() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![
            entry("1", message_data("12345")),
            entry("2", message_data("\"a string\"")),
            entry("3", message_data("false")),
            entry("4", message_data("foo")),
            entry("5", map(vec![("foo", Value::from("bar"))])),
            entry(
                "6",
                message_data("{\"body\":[\"foo\"],\"headers\":{\"type\":\"bar\"}}"),
            ),
        ])),
    );

    let receiver = receiver(&connection, Arc::new(PhpSerializer::new()));
    let envelopes = receiver.get(Some(6)).unwrap();

    assert_eq!(6, envelopes.len());

    for (i, envelope) in envelopes.iter().enumerate() {
        assert_eq!(DECODING_FAILED, envelope.get_message().class());
        assert_eq!(Some((i + 1).to_string()), redis_received_id(envelope));
    }
}

#[test]
fn testKeepalive() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "keepalive",
        Expect::once().with(vec![Value::from("redisid-123")]),
    );

    let receiver = receiver(&connection, object_serializer());
    receiver
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![symfony_messenger::stamp::stamp(RedisReceivedStamp::new(
                    "redisid-123",
                ))],
            ),
            None,
        )
        .unwrap();
}

#[test]
fn testAllReturnsAllMessages() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAllInBatches",
        Expect::any().returns(list_of(vec![
            dummy_entry("1", "Hi"),
            dummy_entry("2", "Hello"),
        ])),
    );

    let receiver = receiver(&connection, object_serializer());

    let envelopes = receiver.all(None).unwrap();
    assert_eq!(2, envelopes.len());

    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
    assert_object_equals(&dummy("Hello"), envelopes[1].get_message());

    assert!(transport_message_id(&envelopes[0]).is_some());
    assert!(redis_received_id(&envelopes[0]).is_some());
    assert!(transport_message_id(&envelopes[1]).is_some());
    assert!(redis_received_id(&envelopes[1]).is_some());
}

#[test]
fn testAllWithLimit() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAll",
        Expect::once()
            .with(vec![Value::Int(1)])
            .returns(list_of(vec![dummy_entry("1", "Hi")])),
    );

    let receiver = receiver(&connection, object_serializer());

    let envelopes = receiver.all(Some(1)).unwrap();
    assert_eq!(1, envelopes.len());
}

#[test]
fn testAllSkipsInvalidMessages() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAllInBatches",
        Expect::any().returns(list_of(vec![
            entry("1", Value::Null),
            entry("2", message_data("invalid-json")),
            entry("3", map(vec![("headers", Value::Array(PhpArray::new()))])),
            dummy_entry("4", "Hi"),
        ])),
    );

    let receiver = receiver(&connection, object_serializer());

    let envelopes = receiver.all(None).unwrap();
    assert_eq!(1, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
}

#[test]
fn testFindReturnsMessageById() {
    let connection = Arc::new(MockConnection::new());
    connection.on("find", Expect::any().returns(dummy_entry("123", "Hi")));

    let receiver = receiver(&connection, object_serializer());

    let envelope = receiver
        .find(&Value::from("123"))
        .unwrap()
        .expect("an envelope");
    assert_object_equals(&dummy("Hi"), envelope.get_message());
    assert!(transport_message_id(&envelope).is_some());
    assert!(redis_received_id(&envelope).is_some());
}

#[test]
fn testFindReturnsNullForNonExistentMessage() {
    let connection = Arc::new(MockConnection::new());
    connection.on("find", Expect::any().returns(Value::Null));

    let receiver = receiver(&connection, object_serializer());

    assert!(receiver.find(&Value::from("999")).unwrap().is_none());
}

#[test]
fn testFindReturnsNullForInvalidJson() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "find",
        Expect::any().returns(entry("123", message_data("invalid-json"))),
    );

    let receiver = receiver(&connection, object_serializer());

    assert!(receiver.find(&Value::from("123")).unwrap().is_none());
}

/// The `MessageDecodingFailedException` that the envelope holds.
fn decoding_failure(envelope: &Envelope) -> (&MessengerException, &PhpArray) {
    let exception = envelope
        .get_message()
        .downcast_ref::<MessengerException>()
        .expect("a MessengerException");
    let ExceptionClass::MessageDecodingFailed(encoded) = &exception.class else {
        panic!("a MessageDecodingFailedException")
    };
    (exception, encoded)
}

#[test]
fn testAStreamEntryThatIsNotAMessengerEnvelopeIsNotSentAgainAsAMessage() {
    let body = || Value::from("{\"message\":\"Hi\"}");
    // the serializer of the Redis extension can turn the fields of an entry into arrays
    let entries = [
        map(vec![
            ("message", Value::from("12345")),
            ("body", body()),
            ("headers", dummy_headers()),
        ]),
        map(vec![
            ("message", Value::from("foo")),
            ("body", Value::String(b"\xFF\xFE".as_slice().into())),
            ("headers", dummy_headers()),
        ]),
        map(vec![
            ("body", body()),
            ("headers", Value::from("{\"type\":")),
            ("note", dummy_headers()),
        ]),
        map(vec![("body", body()), ("headers", dummy_headers())]),
        map(vec![("message", dummy_headers()), ("body", body())]),
    ];
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(
            entries
                .iter()
                .enumerate()
                .map(|(i, data)| entry((i + 1).to_string().as_str(), data.clone()))
                .collect(),
        )),
    );

    let signing = |accept_unverified| {
        SigningSerializer::new(default_serializer(), "secret", None, accept_unverified).unwrap()
    };
    let receiver = receiver(&connection, Arc::new(signing(false)));
    let failure_transport_serializer = signing(true);
    let envelopes = receiver.get(Some(5)).unwrap();

    assert_eq!(entries.len(), envelopes.len());

    for (envelope, data) in envelopes.iter().zip(&entries) {
        // no serializer checked the entry: a failure transport that signs it again must not turn its fields into a message
        let again = failure_transport_serializer
            .decode(&failure_transport_serializer.encode(envelope).unwrap())
            .unwrap();
        assert_eq!(DECODING_FAILED, again.get_message().class());

        let Value::Array(data) = data else {
            unreachable!()
        };
        let mut strings = PhpArray::new();
        for (key, value) in data.iter() {
            if matches!(value, Value::String(_)) {
                strings.insert(key.clone(), value.clone());
            }
        }
        assert_eq!(&strings, decoding_failure(envelope).1);
    }
}

/// `new TransportException('Connection lost', 0, new \RuntimeException('Connection lost'))`.
fn connection_lost() -> Throwable {
    MessengerException::new(ExceptionClass::Transport, "Connection lost")
        .with_previous(Arc::new(Thrown::new(
            "RuntimeException",
            PhpString::from("Connection lost"),
            0,
        )))
        .into_throwable()
}

#[test]
fn testGetReturnsTheRestOfTheBatchWhenRejectingAnEntryWithoutDataFails() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![
            entry("1", Value::Null),
            dummy_entry("2", "Hi"),
        ])),
    );
    connection.on(
        "reject",
        Expect::once()
            .with(vec![Value::from("1")])
            .throws(connection_lost()),
    );

    let envelopes = receiver(&connection, object_serializer())
        .get(Some(2))
        .unwrap();

    assert_eq!(1, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
    assert_eq!(Some("2".to_owned()), redis_received_id(&envelopes[0]));
}

#[test]
fn testGetThrowsWhenRejectingTheOnlyEntryWithoutDataFails() {
    let exception = connection_lost();
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![entry("1", Value::Null)])),
    );
    connection.on(
        "reject",
        Expect::once()
            .with(vec![Value::from("1")])
            .throws(Arc::clone(&exception)),
    );

    let e = receiver(&connection, object_serializer())
        .get(None)
        .expect_err("An exception should have been thrown.");
    assert!(Arc::ptr_eq(&exception, &e));
}

const RAW_MESSAGE_BODY: &str = "{\"message\": \"Hi\"}";

/// `['body' => self::RAW_MESSAGE_BODY]`, with the `headers` field.
fn raw_xadd(headers: Option<&str>) -> Value {
    let mut fields = vec![("body", Value::from(RAW_MESSAGE_BODY))];
    if let Some(headers) = headers {
        fields.push(("headers", Value::from(headers)));
    }
    map(fields)
}

/// A serializer whose `decode()` is called once, with the raw body and
/// `headers`, and gives `new DummyMessage('Hi')`; and its call count.
fn raw_serializer(
    headers: Value,
) -> (
    Arc<dyn SerializerInterface>,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let expected = map(vec![
        ("body", Value::from(RAW_MESSAGE_BODY)),
        ("headers", headers),
    ]);
    let serializer = Arc::new(MockSerializer {
        decode: Box::new(move |encoded| {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            assert_eq!(expected, Value::Array(encoded.clone()));
            Ok(Envelope::new(dummy("Hi"), Vec::new()))
        }),
        encode: Box::new(|_| unreachable!("encode is not called")),
    });
    (serializer, calls)
}

/// What `get()` gives for one entry with these fields.
fn get_entry(data: Value, serializer: Arc<dyn SerializerInterface>) -> Envelope {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![entry("1", data)])),
    );
    let mut envelopes = receiver(&connection, serializer).get(None).unwrap();
    assert_eq!(1, envelopes.len());
    envelopes.remove(0)
}

fn assert_raw_envelope(envelope: &Envelope, calls: &std::sync::atomic::AtomicUsize) {
    assert_object_equals(&dummy("Hi"), envelope.get_message());
    assert!(transport_message_id(envelope).is_some());
    assert!(redis_received_id(envelope).is_some());
    assert_eq!(1, calls.load(std::sync::atomic::Ordering::SeqCst));
}

fn no_headers() -> Value {
    Value::Array(PhpArray::new())
}

#[test]
fn testGetReturnsRawXaddMessagesToTheHandler() {
    let (serializer, calls) = raw_serializer(no_headers());
    assert_raw_envelope(&get_entry(raw_xadd(None), serializer), &calls);
}

#[test]
fn testGetPassesTheRawXaddHeadersFieldToTheSerializer() {
    let (serializer, calls) = raw_serializer(dummy_headers());
    let data = raw_xadd(Some(&json_encode(&dummy_headers())));
    assert_raw_envelope(&get_entry(data, serializer), &calls);
}

#[test]
fn testGetIgnoresARawXaddHeadersFieldThatIsNotAJsonObject() {
    let (serializer, calls) = raw_serializer(no_headers());
    assert_raw_envelope(&get_entry(raw_xadd(Some("12345")), serializer), &calls);
}

fn assert_reported(data: Value) {
    let envelope = get_entry(data, object_serializer());
    assert_eq!(DECODING_FAILED, envelope.get_message().class());
    let (exception, _) = decoding_failure(&envelope);
    assert!(
        exception
            .message
            .to_string()
            .contains("Could not decode the Redis stream entry")
    );
    assert!(redis_received_id(&envelope).is_some());
}

#[test]
fn testGetReportsARawXaddHeadersFieldThatIsNotJson() {
    assert_reported(raw_xadd(Some("not-json")));
}

#[test]
fn testGetReportsAMessageFieldThatIsNotJson() {
    assert_reported(message_data("invalid-json"));
}

#[test]
fn testGetKeepsIntegersLargerThanPhpIntMaxIntact() {
    let decoded = Arc::new(std::sync::Mutex::new(None));
    let seen = Arc::clone(&decoded);
    let serializer = Arc::new(MockSerializer {
        decode: Box::new(move |encoded| {
            *seen.lock().unwrap() = Some(Value::Array(encoded.clone()));
            Ok(Envelope::new(dummy("Hi"), Vec::new()))
        }),
        encode: Box::new(|_| unreachable!("encode is not called")),
    });

    get_entry(message_data("{\"id\":9223372036854775808}"), serializer);

    assert_eq!(
        Some(map(vec![("id", Value::from("9223372036854775808"))])),
        *decoded.lock().unwrap()
    );
}

#[test]
fn testAllReturnsRawXaddMessages() {
    let (serializer, calls) = raw_serializer(no_headers());
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAllInBatches",
        Expect::any().returns(list_of(vec![entry("1", raw_xadd(None))])),
    );

    let envelopes = receiver(&connection, serializer).all(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert_raw_envelope(&envelopes[0], &calls);
}

/// What `find('123')` gives for an entry with these fields.
fn find_entry(data: Value, serializer: Arc<dyn SerializerInterface>) -> Envelope {
    let connection = Arc::new(MockConnection::new());
    connection.on("find", Expect::any().returns(entry("123", data)));

    receiver(&connection, serializer)
        .find(&Value::from("123"))
        .unwrap()
        .expect("an envelope")
}

#[test]
fn testFindReturnsRawXaddMessageById() {
    let (serializer, calls) = raw_serializer(no_headers());
    assert_raw_envelope(&find_entry(raw_xadd(None), serializer), &calls);
}

#[test]
fn testFindPassesTheRawXaddHeadersFieldToTheSerializer() {
    let (serializer, calls) = raw_serializer(dummy_headers());
    let data = raw_xadd(Some(&json_encode(&dummy_headers())));
    assert_raw_envelope(&find_entry(data, serializer), &calls);
}
