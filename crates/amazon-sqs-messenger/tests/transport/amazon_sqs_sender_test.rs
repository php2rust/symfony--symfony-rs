//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\AmazonSqsSenderTest.php.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/AmazonSqsSenderTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64};
use php2rs_rustfony_amazon_sqs_messenger::transport::{
    AmazonSqsFairQueueStamp, AmazonSqsFifoStamp, AmazonSqsSender, AmazonSqsXrayTraceHeaderStamp,
};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, downcast,
};
use symfony_messenger::stamp::{DelayStamp, ReceivedStamp, RedeliveryStamp, stamp};
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::outbox_sender::OutboxSender;
use symfony_messenger::transport::receiver::ReceiverInterface;
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::PhpSerializer;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, aws_thrown, dummy, lock, map,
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
fn testFifoRetriesHaveDistinctDeduplicationIds() {
    let envelope = Envelope::new(
        dummy("Oy"),
        vec![stamp(AmazonSqsFifoStamp::new(
            Some("orders".to_owned()),
            Some("order-42".to_owned()),
        ))],
    );
    let ids = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&ids);
    let connection = MockConnection::new().on(
        "send",
        Expect::exactly(4).callback(move |args| {
            assert_eq!(Some(&Value::from("orders")), args.get(3));
            lock(&seen).push(args[4].clone());
            Ok(Value::Null)
        }),
    );
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(|_| Ok(map(vec![("body", Value::from("order"))])));
    let sender = AmazonSqsSender::new(connection.connection(), Arc::new(serializer));

    for retry in [0, 1, 1, 2] {
        let envelope = if retry == 0 {
            envelope.clone()
        } else {
            envelope
                .clone()
                .with(vec![stamp(RedeliveryStamp::new(retry, None))])
        };
        sender.send(envelope).unwrap();
    }

    let ids = lock(&ids);
    assert_eq!(Value::from("order-42"), ids[0]);
    assert_ne!(ids[0], ids[1]);
    assert_eq!(ids[1], ids[2]);
    assert_ne!(ids[2], ids[3]);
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
fn testSendWithAmazonSqsFairQueueStamp() {
    let stamp_value = AmazonSqsFairQueueStamp::new("tenant-123");
    let envelope = Envelope::new(dummy("Oy"), Vec::new()).with(vec![stamp(stamp_value.clone())]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Null,
            Value::from(stamp_value.get_message_group_id()),
        ]),
    );

    let sender = AmazonSqsSender::new(connection.connection(), serializer("..."));
    sender.send(envelope).unwrap();
}

/// The debug records it gets.
#[derive(Default)]
struct DebugLogger(Mutex<Vec<(LogLevel, String)>>);

impl LoggerInterface for DebugLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        lock(&self.0).push((level, message.to_owned()));
    }
}

#[test]
fn testSendWithAmazonSqsFairQueueStampWontWorkAlongsideFifoStamp() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new()).with(vec![
        stamp(AmazonSqsFifoStamp::new(
            Some("testGroup".to_owned()),
            Some("testDeduplicationId".to_owned()),
        )),
        stamp(AmazonSqsFairQueueStamp::new("tenant-123")),
    ]);

    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Null,
            Value::from("testGroup"),
            Value::from("testDeduplicationId"),
        ]),
    );

    let logger = Arc::new(DebugLogger::default());
    let sender = AmazonSqsSender::new(connection.connection(), serializer("..."))
        .with_logger(Some(logger.clone()));
    sender.send(envelope).unwrap();

    let records = lock(&logger.0);
    assert_eq!(1, records.len());
    assert_eq!(LogLevel::Debug, records[0].0);
    assert!(records[0].1.contains("takes precedence"));
}

/// A serializer that gives `['body' => 'body '.$message]`, with the type
/// header.
fn batch_serializer() -> Arc<MockSerializer> {
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(|envelope| {
        let message = envelope
            .get_message()
            .properties()
            .values()
            .next()
            .and_then(Value::to_php_string)
            .unwrap();
        Ok(map(vec![
            (
                "body",
                Value::from(format!("body {}", message.to_string_lossy())),
            ),
            ("headers", Value::Array(type_headers())),
        ]))
    });
    Arc::new(serializer)
}

#[test]
fn testSendBatch() {
    let envelopes: KeyedEnvelopes = vec![
        (
            Key::from("a"),
            Envelope::new(dummy("a"), vec![stamp(DelayStamp::new(2500))]),
        ),
        (
            Key::from("b"),
            Envelope::new(
                dummy("b"),
                vec![
                    stamp(AmazonSqsFifoStamp::new(
                        Some("group".to_owned()),
                        Some("dedup".to_owned()),
                    )),
                    stamp(AmazonSqsXrayTraceHeaderStamp::new("trace")),
                ],
            ),
        ),
    ];

    let connection = MockConnection::new().on(
        "sendBatch",
        Expect::once().with(vec![Value::Array(map(vec![
            (
                "a",
                Value::Array(PhpArray::list([
                    Value::from("body a"),
                    Value::Array(type_headers()),
                    Value::Int(3),
                    Value::Null,
                    Value::Null,
                    Value::Null,
                ])),
            ),
            (
                "b",
                Value::Array(PhpArray::list([
                    Value::from("body b"),
                    Value::Array(type_headers()),
                    Value::Null,
                    Value::from("group"),
                    Value::from("dedup"),
                    Value::from("trace"),
                ])),
            ),
        ]))]),
    );

    let sender = AmazonSqsSender::new(connection.connection(), batch_serializer());

    let sent = sender.send_batch(envelopes.clone()).unwrap();
    assert_eq!(envelopes.len(), sent.len());
    for ((key, envelope), (sent_key, sent)) in envelopes.iter().zip(&sent) {
        assert_eq!(key, sent_key);
        assert!(Arc::ptr_eq(envelope.get_message(), sent.get_message()));
    }
}

#[test]
fn testSendBatchTellsWhichMessagesWereSent() {
    let envelopes: KeyedEnvelopes = vec![
        (Key::from("a"), Envelope::new(dummy("a"), Vec::new())),
        (Key::from("b"), Envelope::new(dummy("b"), Vec::new())),
    ];
    let exception = MessengerException::new(ExceptionClass::Transport, "Refused.").into_throwable();

    let connection = MockConnection::new();
    lock(&connection.exceptions).push((Key::from("b"), Arc::clone(&exception)));

    let sender = AmazonSqsSender::new(connection.connection(), batch_serializer());

    let e = sender.send_batch(envelopes.clone()).unwrap_err();
    let e = downcast::<BatchSendFailedException>(&e).expect("a BatchSendFailedException");
    let [(key, sent)] = e.get_envelopes() else {
        panic!("one envelope was sent");
    };
    assert_eq!(&Key::from("a"), key);
    assert!(Arc::ptr_eq(
        envelopes[0].1.get_message(),
        sent.get_message()
    ));
    let [(key, failure)] = e.get_exceptions() else {
        panic!("one envelope failed");
    };
    assert_eq!(&Key::from("b"), key);
    assert!(Arc::ptr_eq(&exception, failure));
}

#[test]
fn testItConvertsNetworkExceptionDuringSendBatchIntoTransportException() {
    let connection = MockConnection::new().on(
        "sendBatch",
        Expect::any().throws(aws_thrown(network_exception())),
    );

    let sender = AmazonSqsSender::new(connection.connection(), batch_serializer());

    let e = sender
        .send_batch(vec![(Key::Int(0), Envelope::new(dummy("Oy"), Vec::new()))])
        .unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert_eq!(
        PhpString::from("Could not contact remote server."),
        e.message()
    );
}

/// An outbox keeps the stamps of the bridge (upstream's changelog).
#[test]
fn an_outbox_keeps_the_stamps() {
    let connection = MockConnection::new().on(
        "send",
        Expect::once().with(vec![
            Value::from("..."),
            Value::Array(type_headers()),
            Value::Null,
            Value::from("group"),
            Value::from("dedup"),
            Value::from("trace"),
        ]),
    );
    let outbox = Arc::new(InMemoryTransport::new(
        Some(Arc::new(PhpSerializer::new())),
        None,
    ));
    let sender = OutboxSender::new(
        Arc::new(AmazonSqsSender::new(
            connection.connection(),
            serializer("..."),
        )),
        outbox.clone(),
        "sqs",
        "outbox",
        None,
    );
    sender
        .send(Envelope::new(
            dummy("Oy"),
            vec![
                stamp(AmazonSqsFifoStamp::new(
                    Some("group".to_owned()),
                    Some("dedup".to_owned()),
                )),
                stamp(AmazonSqsFairQueueStamp::new("tenant")),
                stamp(AmazonSqsXrayTraceHeaderStamp::new("trace")),
            ],
        ))
        .unwrap();

    let stored = outbox.get(None).unwrap().remove(0);
    sender
        .send(stored.with(vec![stamp(ReceivedStamp::new("outbox"))]))
        .unwrap();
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
