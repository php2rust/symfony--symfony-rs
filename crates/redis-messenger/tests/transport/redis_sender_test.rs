//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisSenderTest.php.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisSenderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_redis_messenger::transport::{ConnectionInterface, RedisSender};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, downcast,
};
use symfony_messenger::stamp::{DelayStamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::sender::{BatchSenderInterface, SenderInterface};

use crate::support::{
    Expect, MockConnection, MockSerializer, dummy, dummy_headers, list_of, map, string_of,
};

#[test]
fn testSend() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());
    let mut encoded = PhpArray::new();
    encoded.insert("body", Value::from("..."));
    encoded.insert("headers", dummy_headers());

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "add",
        Expect::once()
            .with(vec![Value::from("..."), dummy_headers()])
            .returns("THE_MESSAGE_ID"),
    );

    let expected = envelope.clone();
    let serializer = Arc::new(MockSerializer {
        decode: Box::new(|_| unreachable!("decode is not called")),
        encode: Box::new(move |e| {
            assert!(Arc::ptr_eq(expected.get_message(), e.get_message()));
            Ok(encoded.clone())
        }),
    });

    let sender = RedisSender::new(
        Arc::clone(&connection) as Arc<dyn ConnectionInterface>,
        serializer,
    );

    let stamp = sender
        .send(envelope)
        .unwrap()
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS);

    let stamp = stamp.unwrap_or_else(|| {
        panic!(
            "A \"{}\" stamp should be added",
            TransportMessageIdStamp::CLASS
        )
    });
    assert_eq!(&Value::from("THE_MESSAGE_ID"), stamp.get_id());
}

fn message_id(envelope: &Envelope) -> Option<Value> {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map(|stamp| stamp.get_id().clone())
}

fn envelope(message: &str) -> Envelope {
    Envelope::new(dummy(message), Vec::new())
}

#[test]
fn testSendBatch() {
    let message = |body: &str, delay: i64| {
        list_of(vec![Value::from(body), dummy_headers(), Value::Int(delay)])
    };
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "addBatch",
        Expect::once()
            .with(vec![map(vec![
                ("a", message("body a", 0)),
                ("b", message("body b", 500)),
            ])])
            .returns(map(vec![
                ("a", Value::from("1-0")),
                ("b", Value::from("uniqid")),
            ])),
    );

    let serializer = Arc::new(MockSerializer {
        decode: Box::new(|_| unreachable!("decode is not called")),
        encode: Box::new(|envelope| {
            let properties = envelope.get_message().properties();
            let message = properties.values().next().map_or_default(string_of);
            let mut encoded = PhpArray::new();
            encoded.insert("body", Value::from(format!("body {message}").as_str()));
            encoded.insert("headers", dummy_headers());
            Ok(encoded)
        }),
    });

    let sent = RedisSender::new(connection, serializer)
        .send_batch(vec![
            (Key::from("a"), envelope("a")),
            (
                Key::from("b"),
                envelope("b").with(vec![stamp(DelayStamp::new(500))]),
            ),
        ])
        .unwrap();

    assert_eq!(2, sent.len());
    assert_eq!(
        (Key::from("a"), Key::from("b")),
        (sent[0].0.clone(), sent[1].0.clone())
    );
    assert_eq!(Some(Value::from("1-0")), message_id(&sent[0].1));
    assert_eq!(Some(Value::from("uniqid")), message_id(&sent[1].1));
}

#[test]
fn testSendBatchTellsWhichMessagesWereSent() {
    let exception =
        MessengerException::new(ExceptionClass::Transport, "WRONGTYPE").into_throwable();
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "addBatch",
        Expect::any().returns(map(vec![
            ("c", Value::from("1-1")),
            ("a", Value::from("1-0")),
        ])),
    );
    connection
        .batch_exceptions
        .lock()
        .unwrap()
        .push((Key::from("b"), Arc::clone(&exception)));

    let serializer = Arc::new(MockSerializer {
        decode: Box::new(|_| unreachable!("decode is not called")),
        encode: Box::new(|_| {
            let mut encoded = PhpArray::new();
            encoded.insert("body", Value::from("..."));
            Ok(encoded)
        }),
    });

    let e = RedisSender::new(connection, serializer)
        .send_batch(
            ["a", "b", "c"]
                .map(|name| (Key::from(name), envelope(name)))
                .to_vec(),
        )
        .expect_err("An exception should have been thrown.");
    let e = downcast::<BatchSendFailedException>(&e).expect("a BatchSendFailedException");

    let sent = e.get_envelopes();
    assert_eq!(2, sent.len());
    assert_eq!(
        (Key::from("a"), Key::from("c")),
        (sent[0].0.clone(), sent[1].0.clone())
    );
    assert_eq!(Some(Value::from("1-0")), message_id(&sent[0].1));
    assert_eq!(Some(Value::from("1-1")), message_id(&sent[1].1));
    assert_eq!(1, e.get_exceptions().len());
    assert_eq!(Key::from("b"), e.get_exceptions()[0].0);
    assert!(Arc::ptr_eq(&exception, &e.get_exceptions()[0].1));
}
