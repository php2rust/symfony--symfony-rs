//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisReceiverTest.php.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisReceiverTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException};
use symfony_messenger::stamp::TransportMessageIdStamp;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_redis_messenger::transport::{ConnectionInterface, RedisReceivedStamp, RedisReceiver};

use crate::support::{
    Expect, ExternalMessage, ExternalMessageSerializer, MockConnection, MockSerializer,
    assert_object_equals, dummy, dummy_headers, entry, envelope_json, json_encode, list_of, map,
    message_data, object_serializer,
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

fn external_message() -> php_value::Object {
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
            Value::String(php_value::serialize::serialize(&Value::from(json.as_str()))),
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
    #[case] expected_message: php_value::Object,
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
        "findAll",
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
        "findAll",
        Expect::any().returns(list_of(vec![
            entry("1", Value::Null),
            entry("2", message_data("invalid-json")),
            dummy_entry("3", "Hi"),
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
