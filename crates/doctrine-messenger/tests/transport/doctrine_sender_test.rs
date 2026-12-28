//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineSenderTest.php.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineSenderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::dbal::DBAL_EXCEPTION;
use php2rs_rustfony_doctrine_messenger::transport::{ConnectionInterface, DoctrineSender};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::{BatchSenderInterface, SenderInterface};

use crate::support::{
    DUMMY_MESSAGE, EncodeFn, Expect, MockConnection, MockSerializer, dbal_exception, dummy,
    dummy_headers, list_of, map, string_of,
};

/// `['body' => '...', 'headers' => ['type' => DummyMessage::class]]`.
fn encoded() -> PhpArray {
    map(vec![
        ("body", Value::from("...")),
        ("headers", dummy_headers()),
    ])
}

fn sender(connection: &Arc<MockConnection>) -> DoctrineSender {
    let serializer = MockSerializer {
        encode: Box::new(|_| Ok(encoded())),
        ..MockSerializer::new()
    };
    serializer.mock.on("encode", Expect::once());
    DoctrineSender::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        Some(Arc::new(serializer)),
    )
}

#[test]
fn testSend() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "send",
        Expect::once()
            .with(vec![Value::from("..."), dummy_headers()])
            .returns("15"),
    );

    let sender = sender(&connection);
    let actual_envelope = sender.send(envelope).unwrap();

    let transport_message_id_stamp = actual_envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .expect("a TransportMessageIdStamp");
    assert_eq!(&Value::from("15"), transport_message_id_stamp.get_id());
    assert_eq!(DUMMY_MESSAGE, actual_envelope.get_message().class());
}

#[test]
fn testSendWithDelay() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new()).with_stamp(DelayStamp::new(500));

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "send",
        Expect::once().with(vec![Value::from("..."), dummy_headers(), Value::Int(500)]),
    );

    let sender = sender(&connection);
    sender.send(envelope).unwrap();
}

fn batch_sender(connection: &Arc<MockConnection>, encode: Box<EncodeFn>) -> DoctrineSender {
    DoctrineSender::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        Some(Arc::new(MockSerializer {
            encode,
            ..MockSerializer::new()
        })),
    )
}

/// `['body' => '...']`.
fn only_a_body() -> Box<EncodeFn> {
    Box::new(|_| Ok(map(vec![("body", Value::from("..."))])))
}

fn transport_message_id(envelope: &Envelope) -> Option<Value> {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map(|stamp| stamp.get_id().clone())
}

#[test]
fn testSendBatch() {
    let envelopes = vec![
        (Key::from("a"), Envelope::new(dummy("a"), Vec::new())),
        (
            Key::from("b"),
            Envelope::new(dummy("b"), Vec::new()).with_stamp(DelayStamp::new(500)),
        ),
    ];

    let message =
        |body: &str, delay| list_of(vec![Value::from(body), dummy_headers(), Value::Int(delay)]);
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "sendBatch",
        Expect::once()
            .with(vec![Value::Array(map(vec![
                ("a", message("body a", 0)),
                ("b", message("body b", 500)),
            ]))])
            .returns(map(vec![
                ("a", Value::from("15")),
                ("b", Value::from("16")),
            ])),
    );

    let sender = batch_sender(
        &connection,
        Box::new(|envelope| {
            let text = envelope
                .get_message()
                .properties()
                .values()
                .next()
                .map(string_of)
                .unwrap();
            Ok(map(vec![
                ("body", Value::from(format!("body {text}"))),
                ("headers", dummy_headers()),
            ]))
        }),
    );
    let sent = sender.send_batch(envelopes).unwrap();

    let ids: Vec<(Key, Option<Value>)> = sent
        .iter()
        .map(|(key, envelope)| (key.clone(), transport_message_id(envelope)))
        .collect();
    assert_eq!(
        vec![
            (Key::from("a"), Some(Value::from("15"))),
            (Key::from("b"), Some(Value::from("16"))),
        ],
        ids
    );
}

#[test]
fn testSendBatchWithoutIds() {
    let messages = [dummy("a"), dummy("b")];
    let envelopes = (0..)
        .map(Key::Int)
        .zip(messages.iter().cloned())
        .map(|(key, message)| (key, Envelope::new(message, Vec::new())))
        .collect();

    let connection = Arc::new(MockConnection::new());

    let sent = batch_sender(&connection, only_a_body())
        .send_batch(envelopes)
        .unwrap();
    assert_eq!(2, sent.len());
    for (i, (key, envelope)) in (0..).zip(&sent) {
        assert_eq!(&Key::Int(i), key);
        assert!(transport_message_id(envelope).is_none());
    }
    assert!(Arc::ptr_eq(&messages[0], sent[0].1.get_message()));
    assert!(Arc::ptr_eq(&messages[1], sent[1].1.get_message()));
}

#[test]
fn testSendBatchConvertsDbalExceptions() {
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "sendBatch",
        Expect::any().throws(dbal_exception(DBAL_EXCEPTION, "Server has gone away.")),
    );

    let Err(e) = batch_sender(&connection, only_a_body())
        .send_batch(vec![(Key::Int(0), Envelope::new(dummy("a"), Vec::new()))])
    else {
        panic!("sendBatch() should throw");
    };
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert_eq!("Server has gone away.", e.message().to_string());
}
