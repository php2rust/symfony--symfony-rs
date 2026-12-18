//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineSenderTest.php.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineSenderTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_doctrine_messenger::transport::{ConnectionInterface, DoctrineSender};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp};
use symfony_messenger::transport::sender::SenderInterface;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, dummy, dummy_headers, map,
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
