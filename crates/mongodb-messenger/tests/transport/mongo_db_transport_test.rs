//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Tests\Transport\MongoDbTransportTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Tests/Transport/MongoDbTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_mongodb_messenger::stamp::MongoDbReceivedStamp;
use php2rs_rustfony_mongodb_messenger::transport::{MongoDbTransport, SentBatch};
use symfony_messenger::stamp::stamp;
use symfony_messenger::transport::receiver::ReceiverInterface;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_php_mongodb::{Document, ObjectId};

use crate::support::{Call, MockConnection, Sent, StubSerializer, dummy, encoded, message_id};

/// `createDocument()`.
fn create_document() -> Document {
    Document::new().with("_id", ObjectId::new())
}

#[test]
fn testGetFromQueuesConsumesFromTheGivenQueues() {
    let connection = MockConnection::with_documents([create_document(), create_document()]);
    let serializer = StubSerializer::decoding(|| Ok(dummy("Hi", vec![])));

    let transport = MongoDbTransport::new(connection.clone(), serializer);

    let queue_names = vec!["foo".to_owned(), "bar".to_owned()];
    let envelopes = transport
        .as_queue_receiver()
        .unwrap()
        .get_from_queues(&queue_names, Some(2))
        .unwrap();
    assert_eq!(2, envelopes.len());
    assert_eq!(
        vec![
            Call::Get(Some(queue_names.clone())),
            Call::Get(Some(queue_names))
        ],
        connection.calls()
    );
}

#[test]
fn testSendBatch() {
    let ids = ["5f0c7a2b9d1e4c3a2b1f0e9d", "5f0c7a2b9d1e4c3a2b1f0e9e"];
    let connection = Arc::new(MockConnection {
        batch: Mutex::new(SentBatch {
            ids: vec![
                (Key::Int(0), ObjectId::parse(ids[0]).unwrap()),
                (Key::Int(1), ObjectId::parse(ids[1]).unwrap()),
            ],
            exceptions: vec![],
        }),
        ..MockConnection::default()
    });
    let serializer = StubSerializer::encoding(|_| encoded("...", None));

    let transport = MongoDbTransport::new(connection.clone(), serializer);

    let envelopes = transport
        .as_batch_sender()
        .unwrap()
        .send_batch(vec![
            (Key::Int(0), dummy("a", vec![])),
            (Key::Int(1), dummy("b", vec![])),
        ])
        .unwrap();

    assert_eq!(Some(ids[0]), message_id(&envelopes[0].1).as_deref());
    assert_eq!(Some(ids[1]), message_id(&envelopes[1].1).as_deref());
    assert_eq!(
        vec![Call::SendBatch(vec![
            (Key::Int(0), Sent::new("...", &[], 0, None)),
            (Key::Int(1), Sent::new("...", &[], 0, None)),
        ])],
        connection.calls()
    );
}

#[test]
fn testKeepalive() {
    let connection = Arc::new(MockConnection::default());

    let transport = MongoDbTransport::new(connection.clone(), StubSerializer::unused());

    let envelope = dummy(
        "Hi",
        vec![stamp(MongoDbReceivedStamp::new("some_id", None))],
    );
    transport
        .as_keepalive_receiver()
        .unwrap()
        .keepalive(&envelope, Some(30))
        .unwrap();

    assert_eq!(
        vec![Call::Keepalive("some_id".to_owned(), Some(30))],
        connection.calls()
    );
}
