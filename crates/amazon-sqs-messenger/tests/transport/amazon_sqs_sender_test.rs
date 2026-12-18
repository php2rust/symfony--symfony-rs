//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\AmazonSqsSenderTest.php.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/AmazonSqsSenderTest.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, base64};
use symfony_amazon_sqs_messenger::transport::{
    AmazonSqsFifoStamp, AmazonSqsSender, AmazonSqsXrayTraceHeaderStamp,
};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::stamp;
use symfony_messenger::transport::sender::SenderInterface;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, aws_thrown, dummy, map,
    network_exception,
};

fn type_headers() -> PhpArray {
    map(vec![("type", Value::from(DUMMY_MESSAGE))])
}

/// A serializer whose `encode()` is called once and gives
/// `['body' => $body, 'headers' => ['type' => DummyMessage::class]]`.
fn serializer(body: &'static str) -> Arc<MockSerializer> {
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(move |_| {
        Ok(map(vec![
            ("body", Value::from(body)),
            ("headers", Value::Array(type_headers())),
        ]))
    });
    serializer.mock.on("encode", Expect::once());
    Arc::new(serializer)
}

#[test]
fn testSend() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![Value::from("..."), Value::Array(type_headers())]),
    );

    let sender = AmazonSqsSender::new(connection.connection(), serializer("..."));
    sender.send(envelope).unwrap();
}

#[test]
fn testSendWithAmazonSqsFifoStamp() {
    let stamp_value = AmazonSqsFifoStamp::new(
        Some("testGroup".to_owned()),
        Some("testDeduplicationId".to_owned()),
    );
    let envelope = Envelope::new(dummy("Oy"), Vec::new()).with(vec![stamp(stamp_value.clone())]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Null,
            Value::from(stamp_value.get_message_group_id().unwrap()),
            Value::from(stamp_value.get_message_deduplication_id().unwrap()),
        ]),
    );

    let sender = AmazonSqsSender::new(connection.connection(), serializer("..."));
    sender.send(envelope).unwrap();
}

#[test]
fn testSendWithAmazonSqsXrayTraceHeaderStamp() {
    let stamp_value = AmazonSqsXrayTraceHeaderStamp::new("traceHeader");
    let envelope = Envelope::new(dummy("Oy"), Vec::new()).with(vec![stamp(stamp_value.clone())]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::from(stamp_value.get_trace_id()),
        ]),
    );

    let sender = AmazonSqsSender::new(connection.connection(), serializer("..."));
    sender.send(envelope).unwrap();
}

#[test]
fn testSendEncodeBodyToRespectAmazonRequirements() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::String(PhpString::from(base64::encode(b"\x07"))),
            Value::Array(type_headers()),
        ]),
    );

    let sender = AmazonSqsSender::new(connection.connection(), serializer("\x07"));
    sender.send(envelope).unwrap();
}

#[test]
fn testItConvertsNetworkExceptionDuringSendIntoTransportException() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());

    let connection = MockConnection::new().on(
        "send",
        Expect::any().throws(aws_thrown(network_exception())),
    );

    let sender = AmazonSqsSender::new(connection.connection(), serializer("..."));

    let e = sender.send(envelope).unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert_eq!(
        PhpString::from("Could not contact remote server."),
        e.message()
    );
}
