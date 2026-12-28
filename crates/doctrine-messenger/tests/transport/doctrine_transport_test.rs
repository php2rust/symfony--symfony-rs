//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineTransportTest.php.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::{
    ConnectionInterface, DoctrineReceivedStamp, DoctrineTransport,
};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::TransportInterface;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::BatchSenderInterface;
use symfony_messenger::transport::serialization::SerializerInterface;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockDbal, MockSerializer, assert_object_equals, dummy,
    empty_schema, list_of, map, object_serializer, std_class,
};

/// `getTransport($serializer, $connection)`.
fn get_transport(
    serializer: Option<Arc<dyn SerializerInterface>>,
    connection: &Arc<MockConnection>,
) -> DoctrineTransport {
    DoctrineTransport::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        serializer.unwrap_or_else(|| Arc::new(MockSerializer::new())),
    )
}

/// `createDoctrineEnvelope()`.
fn create_doctrine_envelope() -> Value {
    Value::Array(map(vec![
        ("id", Value::Int(1)),
        ("body", Value::from("{\"message\": \"Hi\"}")),
        (
            "headers",
            Value::Array(map(vec![("type", Value::from(DUMMY_MESSAGE))])),
        ),
    ]))
}

#[test]
fn testItIsATransport() {
    let transport: Arc<dyn TransportInterface> =
        Arc::new(get_transport(None, &Arc::new(MockConnection::new())));

    assert_eq!(DoctrineTransport::CLASS, transport.class());
}

#[test]
fn testReceivesMessages() {
    let decoded_message = dummy("Decoded.");
    let decoded = Arc::clone(&decoded_message);
    let serializer = MockSerializer {
        decode: Box::new(move |_| Ok(Envelope::new(Arc::clone(&decoded), Vec::new()))),
        ..MockSerializer::new()
    };
    serializer.mock.on(
        "decode",
        Expect::once().with(vec![Value::Array(map(vec![
            ("body", Value::from("body")),
            (
                "headers",
                Value::Array(map(vec![("my", Value::from("header"))])),
            ),
        ]))]),
    );
    let connection = Arc::new(MockConnection::new());
    let transport = get_transport(Some(Arc::new(serializer)), &connection);

    let doctrine_envelope = Value::Array(map(vec![
        ("id", Value::from("5")),
        ("body", Value::from("body")),
        (
            "headers",
            Value::Array(map(vec![("my", Value::from("header"))])),
        ),
    ]));

    connection.on(
        "get",
        Expect::any().returns(list_of(vec![doctrine_envelope])),
    );

    let envelopes = transport.get(None).unwrap();
    assert!(Arc::ptr_eq(&decoded_message, envelopes[0].get_message()));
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
                create_doctrine_envelope(),
                create_doctrine_envelope(),
            ])),
    );

    let transport = get_transport(Some(serializer), &connection);

    let envelopes = transport.all(Some(50)).unwrap();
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
            .returns(create_doctrine_envelope()),
    );

    let transport = get_transport(Some(serializer), &connection);

    let envelope = transport.find(&Value::from("5")).unwrap().unwrap();
    assert_object_equals(&dummy("Hi"), envelope.get_message());
}

#[test]
fn testConfigureSchema() {
    let connection = Arc::new(MockConnection::new());
    let transport = get_transport(None, &connection);

    let schema = empty_schema();
    let dbal_connection = MockDbal::new();

    let mut is_same_database_checker =
        |_: &php2rs_rustfony_doctrine_messenger::transport::connection::ExecuteStatement<'_>| true;
    connection.on("configureSchema", Expect::once());

    transport
        .configure_schema(schema, &dbal_connection, &mut is_same_database_checker)
        .unwrap();
}

#[test]
fn testKeepalive() {
    let connection = Arc::new(MockConnection::new());
    let transport = get_transport(None, &connection);

    let stamps: Vec<Stamp> = vec![stamp(DoctrineReceivedStamp::new("1"))];
    let envelope = Envelope::new(std_class(), stamps);

    connection.on("keepalive", Expect::once().with(vec![Value::from("1")]));

    transport.keepalive(&envelope, None).unwrap();
}

#[test]
fn testSendBatch() {
    let serializer = MockSerializer {
        encode: Box::new(|_| Ok(map(vec![("body", Value::from("..."))]))),
        ..MockSerializer::new()
    };

    let message = list_of(vec![
        Value::from("..."),
        Value::Array(PhpArray::new()),
        Value::Int(0),
    ]);
    let mut ids = PhpArray::new();
    ids.insert(1, Value::from("16"));
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "sendBatch",
        Expect::once()
            .with(vec![list_of(vec![message.clone(), message])])
            .returns(ids),
    );

    let envelopes = get_transport(Some(Arc::new(serializer)), &connection)
        .send_batch(vec![
            (Key::Int(0), Envelope::new(dummy("a"), Vec::new())),
            (Key::Int(1), Envelope::new(dummy("b"), Vec::new())),
        ])
        .unwrap();

    let id = |i: usize| {
        envelopes[i]
            .1
            .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
            .map(|stamp| stamp.get_id().clone())
    };
    assert_eq!(None, id(0));
    assert_eq!(Some(Value::from("16")), id(1));
}
