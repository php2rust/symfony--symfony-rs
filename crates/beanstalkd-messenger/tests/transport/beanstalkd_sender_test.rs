//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Tests\Transport\BeanstalkdSenderTest.php.
//!
//! Upstream: symfony/beanstalkd-messenger Tests/Transport/BeanstalkdSenderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_beanstalkd_messenger::transport::{
    BeanstalkdPriorityStamp, BeanstalkdSender, BeanstalkdTubeStamp,
};
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{
    DelayStamp, ReceivedStamp, RedeliveryStamp, Stamp, TransportMessageIdStamp, stamp,
};
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::outbox_sender::OutboxSender;
use symfony_messenger::transport::receiver::ReceiverInterface;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::PhpSerializer;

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

#[test]
fn testSendWithSpecificTubeName() {
    let tube = "foo";
    let envelope = Envelope::new(dummy("Oy"), vec![stamp(BeanstalkdTubeStamp::new(tube))]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Int(0),
            Value::Null,
            Value::from(tube),
        ]),
    );

    let sender = BeanstalkdSender::new(connection.connection(), Some(serializer()));
    sender.send(envelope).unwrap();
}

#[rstest]
#[case::New_message(vec![], false)]
#[case::Message_relayed_by_an_outbox(vec![stamp(ReceivedStamp::new("outbox"))], false)]
#[case::Redispatched_failed_message(vec![stamp(RedeliveryStamp::new(1, None))], false)]
#[case::Retried_message(
    vec![stamp(ReceivedStamp::new("beanstalkd")), stamp(RedeliveryStamp::new(1, None))],
    true
)]
fn testSendKeepsTheHeadersOfRedeliveredMessagesOnly(
    #[case] stamps: Vec<Stamp>,
    #[case] keep_headers: bool,
) {
    let envelope = Envelope::new(dummy("Oy"), stamps);

    let connection = MockConnection::new().on(
        "send",
        Expect::once()
            .with(vec![
                Value::from("..."),
                Value::Array(type_headers()),
                Value::Int(0),
                Value::Null,
                Value::Null,
                Value::Bool(keep_headers),
            ])
            .returns("1"),
    );

    let sender = BeanstalkdSender::new(connection.connection(), Some(serializer()));
    sender.send(envelope).unwrap();
}

#[test]
fn testTubeStampIsKeptByAnOutbox() {
    let connection = MockConnection::new().on(
        "send",
        Expect::once().callback(|args| {
            assert_eq!(
                [Value::Int(0), Value::Null, Value::from("foo")].as_slice(),
                &args[2..5]
            );
            Ok(Value::from("1"))
        }),
    );

    let outbox = Arc::new(InMemoryTransport::new(
        Some(Arc::new(PhpSerializer::new())),
        None,
    ));
    let sender = OutboxSender::new(
        Arc::new(BeanstalkdSender::new(
            connection.connection(),
            Some(Arc::new(PhpSerializer::new())),
        )),
        outbox.clone(),
        "beanstalkd",
        "outbox",
        None,
    );
    sender
        .send(Envelope::new(
            dummy("Oy"),
            vec![stamp(BeanstalkdTubeStamp::new("foo"))],
        ))
        .unwrap();

    let stored = outbox.get(None).unwrap().remove(0);
    sender
        .send(stored.with(vec![stamp(ReceivedStamp::new("outbox"))]))
        .unwrap();
}
