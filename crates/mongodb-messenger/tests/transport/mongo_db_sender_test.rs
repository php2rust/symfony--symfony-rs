//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Tests\Transport\MongoDbSenderTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Tests/Transport/MongoDbSenderTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray};
use php2rs_rustfony_mongodb_messenger::stamp::MongoDbReceivedStamp;
use php2rs_rustfony_mongodb_messenger::transport::{MongoDbSender, SentBatch};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{BatchSendFailedException, downcast};
use symfony_messenger::stamp::{
    DelayStamp, RedeliveryStamp, SentToFailureTransportStamp, Stamp, stamp,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, SenderInterface};
use symfony_php_mongodb::ObjectId;

use crate::support::{
    Call, DUMMY_MESSAGE, MockConnection, Sent, StubSerializer, dummy, encoded, message_id,
    message_of, transport_exception,
};

const TYPE: &[(&str, &str)] = &[("type", DUMMY_MESSAGE)];

/// Sends a message that is encoded as `encoded`: the arguments of
/// `Connection::send()`.
fn send(stamps: Vec<Stamp>, encoded: PhpArray) -> Vec<Call> {
    let connection = Arc::new(MockConnection::default());
    let serializer = StubSerializer::encoding(move |_| encoded.clone());

    MongoDbSender::new(connection.clone(), serializer)
        .send(dummy("Oy", stamps))
        .unwrap();

    connection.calls()
}

#[test]
fn testSend() {
    let connection = Arc::new(MockConnection::default());
    let serializer = StubSerializer::encoding(|envelope| {
        assert_eq!("Oy", message_of(envelope));
        encoded("...", Some(TYPE))
    });

    let sender = MongoDbSender::new(connection.clone(), serializer);
    let envelope = sender.send(dummy("Oy", vec![])).unwrap();

    assert_eq!(Some(connection.id.to_string()), message_id(&envelope));
    assert_eq!(
        vec![Call::Send(Sent::new("...", TYPE, 0, None))],
        connection.calls()
    );
}

#[test]
fn testARedeliveryIsSentBackToTheQueueItWasReceivedFrom() {
    let calls = send(
        vec![
            stamp(MongoDbReceivedStamp::new("some_id", Some("bar".to_owned()))),
            stamp(RedeliveryStamp::new(1, None)),
            stamp(DelayStamp::new(500)),
        ],
        encoded("...", Some(TYPE)),
    );

    assert_eq!(
        vec![Call::Send(Sent::new("...", TYPE, 500, Some("bar")))],
        calls
    );
}

#[test]
fn testARedeliveryIsSentToTheTransportQueueWhenTheMessageWasNotClaimed() {
    let calls = send(
        vec![stamp(RedeliveryStamp::new(1, None))],
        encoded("...", None),
    );

    assert_eq!(vec![Call::Send(Sent::new("...", &[], 0, None))], calls);
}

#[test]
fn testARedeliverySentToTheFailureTransportIsSentToTheTransportQueue() {
    let calls = send(
        vec![
            stamp(MongoDbReceivedStamp::new("some_id", Some("bar".to_owned()))),
            stamp(RedeliveryStamp::new(1, None)),
            stamp(SentToFailureTransportStamp::new("default")),
        ],
        encoded("...", None),
    );

    assert_eq!(vec![Call::Send(Sent::new("...", &[], 0, None))], calls);
}

#[test]
fn testSendWithDelay() {
    let calls = send(
        vec![stamp(DelayStamp::new(500))],
        encoded("...", Some(TYPE)),
    );

    assert_eq!(vec![Call::Send(Sent::new("...", TYPE, 500, None))], calls);
}

#[test]
fn testSendBatch() {
    let retry: Vec<Stamp> = vec![
        stamp(MongoDbReceivedStamp::new("some_id", Some("bar".to_owned()))),
        stamp(RedeliveryStamp::new(1, None)),
        stamp(DelayStamp::new(500)),
    ];
    let envelopes = vec![
        (Key::from("a"), dummy("a", vec![])),
        (Key::from("b"), dummy("b", retry)),
    ];
    let (a, b) = (ObjectId::new(), ObjectId::new());

    let connection = Arc::new(MockConnection {
        batch: Mutex::new(SentBatch {
            ids: vec![(Key::from("a"), a), (Key::from("b"), b)],
            exceptions: vec![],
        }),
        ..MockConnection::default()
    });
    let serializer = StubSerializer::encoding(|envelope: &Envelope| {
        encoded(&format!("body {}", message_of(envelope)), Some(TYPE))
    });

    let sent = MongoDbSender::new(connection.clone(), serializer)
        .send_batch(envelopes)
        .unwrap();

    assert_eq!(
        vec![Call::SendBatch(vec![
            (Key::from("a"), Sent::new("body a", TYPE, 0, None)),
            (Key::from("b"), Sent::new("body b", TYPE, 500, Some("bar"))),
        ])],
        connection.calls()
    );
    assert_eq!(2, sent.len());
    assert_eq!(Key::from("a"), sent[0].0);
    assert_eq!(Some(a.to_string()), message_id(&sent[0].1));
    assert_eq!(Key::from("b"), sent[1].0);
    assert_eq!(Some(b.to_string()), message_id(&sent[1].1));
}

#[test]
fn testSendBatchTellsWhichMessagesWereSent() {
    let envelopes = vec![
        (Key::from("a"), dummy("a", vec![])),
        (Key::from("b"), dummy("b", vec![])),
    ];
    let id = ObjectId::new();
    let exception = transport_exception("Write failed.");

    let connection = Arc::new(MockConnection {
        batch: Mutex::new(SentBatch {
            ids: vec![(Key::from("a"), id)],
            exceptions: vec![(Key::from("b"), Arc::clone(&exception))],
        }),
        ..MockConnection::default()
    });
    let serializer = StubSerializer::encoding(|_| encoded("...", None));

    let e = MongoDbSender::new(connection, serializer)
        .send_batch(envelopes)
        .err()
        .unwrap();

    let e = downcast::<BatchSendFailedException>(&e).unwrap();
    assert_eq!(1, e.get_envelopes().len());
    assert_eq!(Key::from("a"), e.get_envelopes()[0].0);
    assert_eq!(Some(id.to_string()), message_id(&e.get_envelopes()[0].1));
    assert_eq!(1, e.get_exceptions().len());
    assert_eq!(Key::from("b"), e.get_exceptions()[0].0);
    assert!(Arc::ptr_eq(&exception, &e.get_exceptions()[0].1));
}

#[test]
fn testSendWithoutHeaders() {
    let calls = send(vec![], encoded("...", None));

    assert_eq!(vec![Call::Send(Sent::new("...", &[], 0, None))], calls);
}
