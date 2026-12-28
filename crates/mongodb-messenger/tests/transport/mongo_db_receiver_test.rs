//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Tests\Transport\MongoDbReceiverTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Tests/Transport/MongoDbReceiverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_mongodb_messenger::stamp::MongoDbReceivedStamp;
use php2rs_rustfony_mongodb_messenger::transport::MongoDbReceiver;
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Throwable, downcast};
use symfony_messenger::stamp::{TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, MessageCountAwareInterface,
    QueueReceiverInterface, ReceiverInterface,
};
use symfony_php_mongodb::{Bson, Document, ObjectId};

use crate::support::{
    Call, LOGIC_EXCEPTION, MockConnection, StubSerializer, dummy, encoded, message_id, message_of,
    messages_of, php_serializer, received,
};

/// `createDocument($encodedEnvelope)`.
fn create_document_in(id: ObjectId, queue: &str, encoded_envelope: &PhpArray) -> Document {
    let text = |value: &Value| match value {
        Value::String(value) => value.to_str().unwrap().to_owned(),
        value => panic!("{value:?}"),
    };
    let mut headers = Document::new();
    if let Some(Value::Array(encoded)) = encoded_envelope.get(&Key::from("headers")) {
        for (name, value) in encoded.iter() {
            headers = headers.with(
                std::str::from_utf8(&name.bytes()).unwrap(),
                text(value).as_str(),
            );
        }
    }

    Document::new()
        .with("_id", id)
        .with(
            "body",
            text(encoded_envelope.get(&Key::from("body")).unwrap()).as_str(),
        )
        .with("headers", headers)
        .with("queueName", queue)
}

fn create_document(id: ObjectId, encoded_envelope: &PhpArray) -> Document {
    create_document_in(id, "default", encoded_envelope)
}

/// The document of `new Envelope(new DummyMessage($message))`.
fn message_document(id: ObjectId, message: &str) -> Document {
    create_document(
        id,
        &php_serializer().encode(&dummy(message, vec![])).unwrap(),
    )
}

fn queues(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// `new MessageDecodingFailedException($message)`.
fn decoding_failed(message: &str) -> Throwable {
    MessengerException::new(
        ExceptionClass::MessageDecodingFailed(PhpArray::new()),
        message,
    )
    .into_throwable()
}

fn failure_of(envelope: &Envelope) -> &MessengerException {
    let message: &dyn std::any::Any = &**envelope.get_message();
    message.downcast_ref().unwrap()
}

#[test]
fn testItReturnsTheDecodedMessageToTheHandler() {
    let id = ObjectId::new();
    let connection = MockConnection::with_documents([message_document(id, "Hi")]);

    let receiver = MongoDbReceiver::new(connection, php_serializer());
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(vec!["Hi"], messages_of(&envelopes));
    assert_eq!(id.to_string(), received(&envelopes[0]).get_id());
    assert_eq!(Some(id.to_string()), message_id(&envelopes[0]));
}

#[test]
fn testGetReplacesExistingTransportMessageIdStamps() {
    let serializer = php_serializer();
    let id = ObjectId::new();
    let envelope = dummy(
        "Hi",
        vec![
            stamp(TransportMessageIdStamp::new(Value::from("1"))),
            stamp(TransportMessageIdStamp::new(Value::from("2"))),
        ],
    );
    let document = create_document(id, &serializer.encode(&envelope).unwrap());

    let receiver = MongoDbReceiver::new(MockConnection::with_documents([document]), serializer);
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes[0].all_of(TransportMessageIdStamp::CLASS).len());
    assert_eq!(Some(id.to_string()), message_id(&envelopes[0]));
}

#[test]
fn testItReturnsEmptyWhenThereAreNoMessages() {
    let receiver = MongoDbReceiver::new(
        Arc::new(MockConnection::default()),
        StubSerializer::unused(),
    );

    assert!(receiver.get(None).unwrap().is_empty());
}

#[test]
fn testItReturnsTheDecodedMessageFromTheGivenQueues() {
    let id = ObjectId::new();
    let connection = MockConnection::with_documents([message_document(id, "Hi")]);

    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let queue_names = queues(&["foo", "bar"]);
    let envelopes = receiver.get_from_queues(&queue_names, None).unwrap();

    assert_eq!(vec!["Hi"], messages_of(&envelopes));
    assert_eq!(id.to_string(), received(&envelopes[0]).get_id());
    assert_eq!(vec![Call::Get(Some(queue_names))], connection.calls());
}

#[test]
fn testItReturnsEmptyFromTheGivenQueuesWhenThereAreNoMessages() {
    let receiver = MongoDbReceiver::new(
        Arc::new(MockConnection::default()),
        StubSerializer::unused(),
    );

    let envelopes = receiver.get_from_queues(&queues(&["foo", "bar"]), None);

    assert!(envelopes.unwrap().is_empty());
}

#[test]
fn testItFetchesSeveralMessagesFromTheGivenQueues() {
    let connection = MockConnection::with_documents([
        message_document(ObjectId::new(), "Hi"),
        message_document(ObjectId::new(), "Ho"),
    ]);

    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let queue_names = queues(&["foo", "bar"]);
    let envelopes = receiver.get_from_queues(&queue_names, Some(2)).unwrap();

    assert_eq!(vec!["Hi", "Ho"], messages_of(&envelopes));
    assert_eq!(
        vec![
            Call::Get(Some(queue_names.clone())),
            Call::Get(Some(queue_names))
        ],
        connection.calls()
    );
}

/// A connection with three messages.
fn three_messages() -> Arc<MockConnection> {
    let document = message_document(ObjectId::new(), "Hi");
    MockConnection::with_documents([document.clone(), document.clone(), document])
}

#[test]
fn testItClaimsMessagesAsTheyAreConsumed() {
    let connection = three_messages();

    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let mut envelopes = receiver.get_lazily(Some(&queues(&["foo"])), 3).unwrap();
    assert_eq!(0, connection.calls().len());

    envelopes.next().unwrap().unwrap();
    assert_eq!(1, connection.calls().len());

    envelopes.next().unwrap().unwrap();
    assert_eq!(2, connection.calls().len());
}

#[test]
fn testItClaimsMessagesFromTheConfiguredQueueAsTheyAreConsumed() {
    let connection = three_messages();

    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let mut envelopes = receiver.get_lazily(None, 3).unwrap();
    assert_eq!(0, connection.calls().len());

    envelopes.next().unwrap().unwrap();
    assert_eq!(vec![Call::Get(None)], connection.calls());
}

#[rstest]
#[case::zero(0)]
#[case::negative(-1)]
fn testItFetchesAtLeastOneMessageWhenTheFetchSizeIsNotPositive(#[case] fetch_size: i64) {
    let connection = three_messages();
    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());

    assert_eq!(1, receiver.get(Some(fetch_size)).unwrap().len());
    assert_eq!(1, connection.calls().len());
}

#[rstest]
#[case::zero(0)]
#[case::negative(-1)]
fn testItFetchesAtLeastOneMessageFromTheGivenQueuesWhenTheFetchSizeIsNotPositive(
    #[case] fetch_size: i64,
) {
    let connection = three_messages();
    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let queue_names = queues(&["foo", "bar"]);

    let envelopes = receiver.get_from_queues(&queue_names, Some(fetch_size));

    assert_eq!(1, envelopes.unwrap().len());
    assert_eq!(vec![Call::Get(Some(queue_names))], connection.calls());
}

#[test]
fn testItStampsTheQueueTheMessageWasClaimedFrom() {
    let serializer = php_serializer();
    let encoded_envelope = serializer.encode(&dummy("Hi", vec![])).unwrap();
    let document = create_document_in(ObjectId::new(), "bar", &encoded_envelope);

    let receiver = MongoDbReceiver::new(MockConnection::with_documents([document]), serializer);
    let envelopes = receiver.get_from_queues(&queues(&["bar"]), None).unwrap();

    assert_eq!(Some("bar"), received(&envelopes[0]).get_queue_name());
}

#[test]
fn testItReturnsTheEncodedEnvelopeWhenDecodingFails() {
    let id = ObjectId::new();
    let encoded_envelope = encoded("foo", Some(&[("type", "App\\Missing")]));
    let connection = MockConnection::with_documents([create_document(id, &encoded_envelope)]);

    let serializer = StubSerializer::decoding(|| Err(decoding_failed("Class not found.")));
    let receiver = MongoDbReceiver::new(connection.clone(), serializer);
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    let failure = failure_of(&envelopes[0]);
    assert_eq!("Class not found.", failure.message.to_string_lossy());
    assert_eq!(Some(&encoded_envelope), failure.encoded_envelope());
    assert_eq!(id.to_string(), received(&envelopes[0]).get_id());
    assert_eq!(Some(id.to_string()), message_id(&envelopes[0]));
    assert_eq!(vec![Call::Get(None)], connection.calls());
}

#[test]
fn testListingKeepsTheMessagesThatCannotBeDecoded() {
    let id = ObjectId::new();
    let document = create_document(id, &encoded("foo", None));
    let connection = Arc::new(MockConnection {
        documents: std::sync::Mutex::new([document.clone()].into()),
        found: Some(document),
        ..MockConnection::default()
    });

    let serializer = StubSerializer::decoding(|| Err(decoding_failed("")));
    let receiver = MongoDbReceiver::new(connection.clone(), serializer);

    let is_failure = |envelope: &Envelope| failure_of(envelope).encoded_envelope().is_some();
    assert!(is_failure(&receiver.all(None).unwrap()[0]));
    let found = receiver
        .find(&Value::from(id.to_string()))
        .unwrap()
        .unwrap();
    assert!(is_failure(&found));
    assert_eq!(
        vec![Call::FindAll(None), Call::Find(id.to_string())],
        connection.calls()
    );
}

/// `new Envelope(new DummyMessage('Hi'), [new MongoDbReceivedStamp('some_id')])`.
fn received_envelope() -> Envelope {
    dummy(
        "Hi",
        vec![stamp(MongoDbReceivedStamp::new("some_id", None))],
    )
}

fn assert_no_stamp(e: &Throwable) {
    assert!(e.is_a(LOGIC_EXCEPTION));
    assert!(downcast::<MessengerException>(e).is_some());
    assert_eq!(
        "No MongoDbReceivedStamp found on the Envelope.",
        e.message().to_string_lossy()
    );
}

#[test]
fn testAck() {
    let connection = Arc::new(MockConnection::default());

    let receiver = MongoDbReceiver::new(connection.clone(), StubSerializer::unused());
    receiver.ack(&received_envelope()).unwrap();

    assert_eq!(vec![Call::Ack("some_id".to_owned())], connection.calls());
}

#[test]
fn testAckThrowsWithoutStamp() {
    let receiver = MongoDbReceiver::new(
        Arc::new(MockConnection::default()),
        StubSerializer::unused(),
    );

    assert_no_stamp(&receiver.ack(&dummy("Hi", vec![])).unwrap_err());
}

#[test]
fn testReject() {
    let connection = Arc::new(MockConnection::default());

    let receiver = MongoDbReceiver::new(connection.clone(), StubSerializer::unused());
    receiver.reject(&received_envelope()).unwrap();

    assert_eq!(vec![Call::Reject("some_id".to_owned())], connection.calls());
}

#[test]
fn testKeepalive() {
    let connection = Arc::new(MockConnection::default());

    let receiver = MongoDbReceiver::new(connection.clone(), StubSerializer::unused());
    receiver.keepalive(&received_envelope(), Some(30)).unwrap();

    assert_eq!(
        vec![Call::Keepalive("some_id".to_owned(), Some(30))],
        connection.calls()
    );
}

#[test]
fn testKeepaliveThrowsWithoutStamp() {
    let receiver = MongoDbReceiver::new(
        Arc::new(MockConnection::default()),
        StubSerializer::unused(),
    );

    assert_no_stamp(&receiver.keepalive(&dummy("Hi", vec![]), None).unwrap_err());
}

#[test]
fn testAll() {
    let connection = MockConnection::with_documents([
        message_document(ObjectId::new(), "Hi"),
        message_document(ObjectId::new(), "Ho"),
    ]);

    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let envelopes = receiver.all(Some(50)).unwrap();

    assert_eq!(vec!["Hi", "Ho"], messages_of(&envelopes));
    assert_eq!(vec![Call::FindAll(Some(50))], connection.calls());
}

#[test]
fn testFind() {
    let id = ObjectId::new();
    let connection = Arc::new(MockConnection {
        found: Some(message_document(id, "Hi")),
        ..MockConnection::default()
    });

    let receiver = MongoDbReceiver::new(connection.clone(), php_serializer());
    let found = receiver.find(&Value::from(id.to_string())).unwrap();

    assert_eq!("Hi", message_of(&found.unwrap()));
    assert_eq!(vec![Call::Find(id.to_string())], connection.calls());
}

#[test]
fn testFindReturnsNullWhenThereIsNoMatch() {
    let receiver = MongoDbReceiver::new(
        Arc::new(MockConnection::default()),
        StubSerializer::unused(),
    );

    let found = receiver.find(&Value::from(ObjectId::new().to_string()));

    assert!(found.unwrap().is_none());
}

#[test]
fn testGetMessageCount() {
    let connection = Arc::new(MockConnection {
        message_count: 3,
        ..MockConnection::default()
    });

    let receiver = MongoDbReceiver::new(connection, StubSerializer::unused());

    assert_eq!(3, receiver.get_message_count().unwrap());
}

#[test]
fn a_document_without_a_body_or_headers_gives_null() {
    let connection =
        MockConnection::with_documents([Document::new().with("_id", Bson::from(ObjectId::new()))]);
    let serializer = StubSerializer::decoding(|| Err(decoding_failed("Empty.")));
    let envelopes = MongoDbReceiver::new(connection, serializer)
        .get(None)
        .unwrap();

    let expected: PhpArray = [("body", Value::Null), ("headers", Value::Null)]
        .into_iter()
        .collect();
    assert_eq!(
        Some(&expected),
        failure_of(&envelopes[0]).encoded_envelope()
    );
    assert_eq!(None, received(&envelopes[0]).get_queue_name());
}
