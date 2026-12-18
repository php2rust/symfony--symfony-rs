//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Tests\Transport\BeanstalkdSenderTest.php.
//!
//! Upstream: symfony/beanstalkd-messenger Tests/Transport/BeanstalkdSenderTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_beanstalkd_messenger::transport::{BeanstalkdPriorityStamp, BeanstalkdSender};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::sender::SenderInterface;

use crate::support::{DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, dummy, map};

/// `['body' => '...', 'headers' => ['type' => DummyMessage::class]]`.
fn encoded() -> PhpArray {
    map(vec![
        ("body", Value::from("...")),
        ("headers", Value::Array(type_headers())),
    ])
}

fn type_headers() -> PhpArray {
    map(vec![("type", Value::from(DUMMY_MESSAGE))])
}

/// A serializer whose `encode()` is called once and gives `encoded`.
fn serializer() -> Arc<MockSerializer> {
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(|_| Ok(encoded()));
    serializer.mock.on("encode", Expect::once());
    Arc::new(serializer)
}

#[test]
fn testSend() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());

    let connection = MockConnection::new().on(
        "send",
        Expect::once()
            .with(vec![
                Value::from("..."),
                Value::Array(type_headers()),
                Value::Int(0),
                Value::Null,
            ])
            .returns("1"),
    );

    let sender = BeanstalkdSender::new(connection.connection(), Some(serializer()));
    let actual_envelope = sender.send(envelope).unwrap();

    let transport_message_id_stamp = actual_envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .expect("a TransportMessageIdStamp");
    assert_eq!(&Value::from("1"), transport_message_id_stamp.get_id());
}

#[test]
fn testSendWithDelay() {
    let envelope = Envelope::new(dummy("Oy"), vec![stamp(DelayStamp::new(500))]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Int(500),
            Value::Null,
        ]),
    );

    let sender = BeanstalkdSender::new(connection.connection(), Some(serializer()));
    sender.send(envelope).unwrap();
}

#[test]
fn testSendWithPriority() {
    let envelope = Envelope::new(dummy("Oy"), vec![stamp(BeanstalkdPriorityStamp::new(2))]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Int(0),
            Value::Int(2),
        ]),
    );

    let sender = BeanstalkdSender::new(connection.connection(), Some(serializer()));
    sender.send(envelope).unwrap();
}
