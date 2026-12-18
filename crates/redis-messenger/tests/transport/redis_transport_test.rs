//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisTransportTest.php.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisTransportTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::stamp;
use symfony_messenger::transport::TransportInterface;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_redis_messenger::transport::{ConnectionInterface, RedisReceivedStamp, RedisTransport};

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, assert_object_equals, dummy, entry,
    envelope_json, json_encode, list_of, map, message_data, object_serializer,
};

fn get_transport(
    serializer: Option<Arc<dyn SerializerInterface>>,
    connection: Option<&Arc<MockConnection>>,
) -> RedisTransport {
    let serializer = serializer.unwrap_or_else(|| {
        Arc::new(MockSerializer {
            decode: Box::new(|_| Ok(Envelope::new(dummy(""), Vec::new()))),
            encode: Box::new(|_| Ok(PhpArray::new())),
        })
    });
    let connection: Arc<dyn ConnectionInterface> = match connection {
        Some(connection) => Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        None => Arc::new(MockConnection::new()),
    };
    RedisTransport::new(connection, Some(serializer))
}

fn create_redis_envelope() -> Value {
    entry(
        "1-0",
        message_data(&envelope_json(
            "{\"message\": \"Hi\"}",
            map(vec![("type", Value::from(DUMMY_MESSAGE))]),
        )),
    )
}

#[test]
fn testItIsATransport() {
    let transport = get_transport(None, None);

    let _: &dyn TransportInterface = &transport;
}

#[test]
fn testReceivesMessages() {
    let decoded_message = dummy("Decoded.");
    let returned = Envelope::new(Arc::clone(&decoded_message), Vec::new());
    let expected = map(vec![
        ("body", Value::from("body")),
        ("headers", map(vec![("my", Value::from("header"))])),
    ]);
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let decode_calls = Arc::clone(&calls);
    let serializer = Arc::new(MockSerializer {
        decode: Box::new(move |encoded| {
            decode_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            assert_eq!(expected, Value::Array(encoded.clone()));
            Ok(returned.clone())
        }),
        encode: Box::new(|_| Ok(PhpArray::new())),
    });
    let connection = Arc::new(MockConnection::new());
    let redis_envelope = entry(
        "5",
        message_data(&json_encode(&map(vec![
            ("body", Value::from("body")),
            ("headers", map(vec![("my", Value::from("header"))])),
        ]))),
    );
    connection.on("get", Expect::any().returns(list_of(vec![redis_envelope])));
    let transport = get_transport(Some(serializer), Some(&connection));

    let envelopes = transport.get(None).unwrap();
    assert!(Arc::ptr_eq(&decoded_message, envelopes[0].get_message()));
    assert_eq!(1, calls.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn testAll() {
    let serializer = object_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAll",
        Expect::once()
            .with(vec![Value::Int(50)])
            .returns(list_of(vec![
                create_redis_envelope(),
                create_redis_envelope(),
            ])),
    );

    let transport = get_transport(Some(serializer), Some(&connection));

    let envelopes = transport.all(Some(50)).unwrap();
    assert_eq!(2, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
}

#[test]
fn testFind() {
    let serializer = object_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "find",
        Expect::once()
            .with(vec![Value::from("5")])
            .returns(create_redis_envelope()),
    );

    let transport = get_transport(Some(serializer), Some(&connection));

    let envelope = transport
        .find(&Value::from("5"))
        .unwrap()
        .expect("an envelope");
    assert_object_equals(&dummy("Hi"), envelope.get_message());
}

#[test]
fn testKeepalive() {
    let connection = Arc::new(MockConnection::new());
    let transport = get_transport(None, Some(&connection));

    connection.on(
        "keepalive",
        Expect::once().with(vec![Value::from("redisid-123")]),
    );

    transport
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(RedisReceivedStamp::new("redisid-123"))],
            ),
            None,
        )
        .unwrap();
}
