//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Tests\Transport\MongoDbTransportIntegrationTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Tests/Transport/MongoDbTransportIntegrationTest.php

//! It needs a server at `MONGODB_URI` (`mongodb://localhost:27017` by
//! default), and skips without one.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_mongodb_messenger::stamp::MongoDbSessionStamp;
use php2rs_rustfony_mongodb_messenger::transport::{
    Client, ClientInterface, CollectionInterface, Connection, ConnectionInterface,
    MongoDbTransport, WriteOptions,
};
use symfony_clock::{MockClock, PsrClockInterface};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{BatchSendFailedException, downcast};
use symfony_messenger::stamp::{DelayStamp, RedeliveryStamp, stamp};
use symfony_messenger::transport::SetupableTransportInterface;
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, MessageCountAwareInterface,
    QueueReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, SenderInterface};
use symfony_php_mongodb::{Bson, CommandSubscriber, Document, ObjectId, WriteConcern, WriteError};

use crate::support::{
    TRANSPORT_EXCEPTION, dummy, message_id, message_of, messages_of, php_serializer, received,
};

const DATABASE: &str = "messenger_tests";
const COLLECTION: &str = "messenger_messages";

/// The tests share a collection.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Test {
    client: Client,
    connection: Arc<Connection>,
    transport: MongoDbTransport,
    _guard: MutexGuard<'static, ()>,
}

fn options(options: &[(&str, Value)]) -> PhpArray {
    options.iter().cloned().collect()
}

impl Test {
    /// `setUp()`; `None` without a server.
    fn set_up() -> Option<Self> {
        let guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let uri =
            std::env::var("MONGODB_URI").unwrap_or_else(|_| "mongodb://localhost:27017".to_owned());
        let client = Client::new(&uri);
        if client
            .get_manager()
            .execute_command(DATABASE, Document::new().with("ping", 1))
            .is_err()
        {
            eprintln!("Skipped: MongoDB server not found.");
            return None;
        }

        let connection = connect(&client, &[], None);
        connection.delete_all().unwrap();
        Some(Self {
            client,
            transport: MongoDbTransport::new(connection.clone(), php_serializer()),
            connection,
            _guard: guard,
        })
    }

    fn connect(&self, options: &[(&str, Value)]) -> Arc<Connection> {
        connect(&self.client, options, None)
    }

    /// `createConnection($clock)`.
    fn connect_at(&self, clock: &Arc<MockClock>) -> Arc<Connection> {
        let options = [("redeliver_timeout", Value::Int(5))];
        connect(&self.client, &options, Some(clock.clone()))
    }

    fn collection(&self, name: &str) -> Arc<dyn CollectionInterface> {
        self.client.get_collection(DATABASE, name)
    }

    /// `countInserts($callback)`.
    fn count_inserts(&self, callback: impl FnOnce()) -> usize {
        #[derive(Default)]
        struct Subscriber(AtomicUsize);

        impl CommandSubscriber for Subscriber {
            fn command_started(&self, command_name: &str) {
                if command_name == "insert" {
                    self.0.fetch_add(1, Ordering::SeqCst);
                }
            }
        }

        let counter = Arc::new(Subscriber::default());
        let subscriber: Arc<dyn CommandSubscriber> = counter.clone();
        let manager = self.client.get_manager();
        manager.add_subscriber(Arc::clone(&subscriber));
        callback();
        manager.remove_subscriber(&subscriber);

        counter.0.load(Ordering::SeqCst)
    }
}

impl Drop for Test {
    /// `tearDown()`.
    fn drop(&mut self) {
        let _ = self.connection.delete_all();
    }
}

fn connect(
    client: &Client,
    given: &[(&str, Value)],
    clock: Option<Arc<dyn PsrClockInterface>>,
) -> Arc<Connection> {
    let dsn = format!("mongodb://localhost/{DATABASE}");
    Arc::new(Connection::from_dsn(&dsn, &options(given), Some(client), clock).unwrap())
}

fn transport(connection: &Arc<Connection>) -> MongoDbTransport {
    MongoDbTransport::new(connection.clone(), php_serializer())
}

fn clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("now", None).unwrap())
}

fn hi() -> Envelope {
    dummy("Hi", vec![])
}

fn later(message: &str) -> Envelope {
    dummy(message, vec![stamp(DelayStamp::new(60_000))])
}

fn sleep_ms(milliseconds: u64) {
    std::thread::sleep(Duration::from_millis(milliseconds));
}

/// `$transport->get()`, which gives one message.
fn get_one(transport: &MongoDbTransport) -> Envelope {
    let mut envelopes = transport.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    envelopes.remove(0)
}

fn count(transport: &MongoDbTransport) -> usize {
    transport.get(None).unwrap().len()
}

/// `$transport->find($envelope->last(TransportMessageIdStamp::class)->getId())`.
fn find(transport: &MongoDbTransport, envelope: &Envelope) -> Option<Envelope> {
    let id = message_id(envelope).unwrap();
    transport.find(&Value::from(id)).unwrap()
}

macro_rules! set_up {
    () => {
        match Test::set_up() {
            Some(test) => test,
            None => return,
        }
    };
}

#[test]
fn testSendGetAckRoundtrip() {
    let test = set_up!();
    let sent_envelope = test.transport.send(hi()).unwrap();
    assert!(message_id(&sent_envelope).is_some());
    assert_eq!(1, test.transport.get_message_count().unwrap());

    let envelope = get_one(&test.transport);
    assert_eq!("Hi", message_of(&envelope));

    // the message is locked for other consumers while it is handled
    assert_eq!(0, count(&test.transport));

    test.transport.ack(&envelope).unwrap();
    assert_eq!(0, test.transport.get_message_count().unwrap());
}

#[test]
fn testReject() {
    let test = set_up!();
    test.transport.send(hi()).unwrap();

    let envelope = get_one(&test.transport);

    test.transport.reject(&envelope).unwrap();
    assert_eq!(0, test.transport.get_message_count().unwrap());
}

#[test]
fn testSendWithDelay() {
    let test = set_up!();
    test.transport.send(later("Later")).unwrap();

    assert_eq!(0, test.transport.get_message_count().unwrap());
    assert_eq!(0, count(&test.transport));
}

#[test]
fn testMessageIsRedeliveredAfterTheRedeliverTimeout() {
    let test = set_up!();
    test.transport.send(hi()).unwrap();

    assert_eq!(1, count(&test.transport));
    assert_eq!(0, count(&test.transport));

    let impatient_connection = test.connect(&[("redeliver_timeout", Value::Int(0))]);
    let impatient_transport = transport(&impatient_connection);

    sleep_ms(2);
    assert_eq!(1, count(&impatient_transport));
}

#[test]
fn testKeepaliveRenewsTheLease() {
    let test = set_up!();
    let clock = clock();
    let consumer = transport(&test.connect_at(&clock));
    let other_consumer = transport(&test.connect_at(&clock));

    consumer.send(hi()).unwrap();
    let envelope = get_one(&consumer);

    clock.sleep(4).unwrap();
    consumer.keepalive(&envelope, Some(5)).unwrap();

    clock.sleep(4).unwrap();
    assert_eq!(0, count(&other_consumer));

    clock.sleep(2).unwrap();
    assert_eq!(1, count(&other_consumer));
}

#[test]
fn testKeepaliveDoesNotRenewTheLeaseOfAMessageClaimedByAnotherConsumer() {
    let test = set_up!();
    let clock = clock();
    let consumer = transport(&test.connect_at(&clock));
    let other_connection = test.connect_at(&clock);

    consumer.send(hi()).unwrap();
    let envelope = get_one(&consumer);

    clock.sleep(6).unwrap();
    assert!(other_connection.get(None).unwrap().is_some());
    let reclaimed_at = PsrClockInterface::now(&*clock);

    clock.sleep(1).unwrap();
    consumer.keepalive(&envelope, None).unwrap();

    let id = ObjectId::parse(received(&envelope).get_id()).unwrap();
    let document = test
        .collection(COLLECTION)
        .find_one(Document::new().with("_id", id))
        .unwrap()
        .unwrap();
    assert_eq!(
        Some(&Bson::from(other_connection.get_unique_id())),
        document.get("deliveredTo")
    );
    assert_eq!(
        Some(&Bson::DateTime(
            reclaimed_at.get_timestamp() * 1000 + i64::from(reclaimed_at.get_microsecond() / 1000)
        )),
        document.get("deliveredAt")
    );
}

#[test]
fn testKeepaliveDoesNotRecreateAnAcknowledgedMessage() {
    let test = set_up!();
    test.transport.send(hi()).unwrap();
    let envelope = get_one(&test.transport);
    test.transport.ack(&envelope).unwrap();

    test.transport.keepalive(&envelope, None).unwrap();

    assert!(find(&test.transport, &envelope).is_none());
}

#[test]
fn testKeepaliveThrowsWhenTheIntervalIsLongerThanTheRedeliverTimeout() {
    let test = set_up!();
    let consumer = transport(&test.connect_at(&clock()));
    consumer.send(hi()).unwrap();
    let envelope = get_one(&consumer);

    let e = consumer.keepalive(&envelope, Some(10)).unwrap_err();

    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        "MongoDB redeliver_timeout (5s) cannot be smaller than the keepalive interval (10s).",
        e.message().to_string_lossy()
    );
}

#[test]
fn testAllAndFind() {
    let test = set_up!();
    test.transport.send(dummy("First", vec![])).unwrap();
    let sent_envelope = test.transport.send(dummy("Second", vec![])).unwrap();

    let envelopes = test.transport.all(None).unwrap();
    assert_eq!(vec!["First", "Second"], messages_of(&envelopes));

    assert_eq!(1, test.transport.all(Some(1)).unwrap().len());

    let found_envelope = find(&test.transport, &sent_envelope).unwrap();
    assert_eq!("Second", message_of(&found_envelope));
}

#[test]
fn testSendWithSession() {
    let test = set_up!();
    let session = MongoDbSessionStamp::new(test.client.start_session());

    test.transport
        .send(dummy("Hi", vec![stamp(session)]))
        .unwrap();

    assert_eq!(1, test.transport.get_message_count().unwrap());
}

/// Needs a replica set: a server alone has no transactions.
#[test]
fn a_message_is_sent_when_its_transaction_is_committed() {
    let test = set_up!();
    let hello = test
        .client
        .get_manager()
        .execute_command("admin", Document::new().with("hello", 1))
        .unwrap();
    if hello.get("setName").is_none() {
        eprintln!("Skipped: the server is not a replica set.");
        return;
    }
    // a transaction cannot always create the collection
    test.transport.setup().unwrap();

    let session = test.client.start_session();
    let in_session = |message| {
        dummy(
            message,
            vec![stamp(MongoDbSessionStamp::new(Arc::clone(&session)))],
        )
    };

    session.start_transaction().unwrap();
    test.transport.send(in_session("aborted")).unwrap();
    session.abort_transaction().unwrap();

    session.start_transaction().unwrap();
    test.transport.send(in_session("a")).unwrap();
    test.transport
        .send_batch(vec![(Key::Int(0), in_session("b"))])
        .unwrap();
    assert_eq!(0, test.transport.get_message_count().unwrap());
    session.commit_transaction().unwrap();

    assert!(!session.is_in_transaction());
    let envelopes = test.transport.all(None).unwrap();
    assert_eq!(vec!["a", "b"], messages_of(&envelopes));
}

fn keyed<const N: usize>(envelopes: [(&str, Envelope); N]) -> Vec<(Key, Envelope)> {
    envelopes
        .into_iter()
        .map(|(key, envelope)| (Key::from(key), envelope))
        .collect()
}

fn keys(envelopes: &[(Key, Envelope)]) -> Vec<Key> {
    envelopes.iter().map(|(key, _)| key.clone()).collect()
}

#[test]
fn testSendBatch() {
    let test = set_up!();
    let mut envelopes = Vec::new();
    let inserts = test.count_inserts(|| {
        envelopes = test
            .transport
            .send_batch(keyed([
                ("a", dummy("First", vec![])),
                ("b", later("Later")),
                ("c", dummy("Second", vec![])),
            ]))
            .unwrap();
    });

    assert_eq!(1, inserts);
    assert_eq!(["a", "b", "c"].map(Key::from).to_vec(), keys(&envelopes));
    let found = find(&test.transport, &envelopes[1].1).unwrap();
    assert_eq!("Later", message_of(&found));
    assert_eq!(2, test.transport.get_message_count().unwrap());
    assert_eq!(
        vec!["First", "Second"],
        messages_of(&test.transport.all(None).unwrap())
    );
}

#[test]
fn a_batch_larger_than_a_message_of_the_server_has_several_commands() {
    let test = set_up!();
    // the Rust driver takes 16 MB at once (PHP: 48 MB, two commands)
    let body = "x".repeat(10_000_000);
    let envelopes = (0..6)
        .map(|key| (Key::Int(key), dummy(&body, vec![])))
        .collect();

    let inserts = test.count_inserts(|| {
        test.transport.send_batch(envelopes).unwrap();
    });

    assert_eq!(6, inserts);
    assert_eq!(6, test.transport.get_message_count().unwrap());
    // the cursor reads one document of this size at a time
    let count = test.transport.all_lazily(None).flatten().count();
    assert_eq!(6, count);
}

#[test]
fn a_document_that_is_too_large_stops_the_batch() {
    let test = set_up!();
    let body = "x".repeat(17 * 1024 * 1024);

    let e = test
        .transport
        .send_batch(keyed([
            ("a", hi()),
            ("b", dummy(&body, vec![])),
            ("c", hi()),
        ]))
        .err()
        .unwrap();

    let e = downcast::<BatchSendFailedException>(&e).unwrap();
    // the extension sends no document of the message
    assert!(e.get_envelopes().is_empty());
    let message = e.get_exceptions()[0].1.message();
    let message = message.to_string_lossy();
    assert!(
        message.starts_with("Bulk write failed due to previous MongoDB\\Driver\\Exception\\RuntimeException: Document 0 is too large for the cluster."),
        "{message}"
    );
    assert_eq!(0, test.transport.get_message_count().unwrap());
}

#[test]
fn testSendBatchInsertsTheMessagesOfEachSessionTogether() {
    let test = set_up!();
    let session = test.client.start_session();
    let in_session = |message| {
        dummy(
            message,
            vec![stamp(MongoDbSessionStamp::new(Arc::clone(&session)))],
        )
    };

    let inserts = test.count_inserts(|| {
        test.transport
            .send_batch(vec![
                (Key::Int(0), dummy("a", vec![])),
                (Key::Int(1), in_session("b")),
                (Key::Int(2), in_session("c")),
                (Key::Int(3), dummy("d", vec![])),
            ])
            .unwrap();
    });

    assert_eq!(3, inserts);
    assert_eq!(
        vec!["a", "b", "c", "d"],
        messages_of(&test.transport.all(None).unwrap())
    );
}

#[test]
fn testSendBatchReportsTheMessagesTheServerRejected() {
    let test = set_up!();
    let name = "messenger_unique_bodies";
    let connection = test.connect(&[("collection", Value::from(name))]);
    let drop = || {
        // the server refuses to drop a collection that does not exist, before 7.0
        let _ = test
            .client
            .get_manager()
            .execute_command(DATABASE, Document::new().with("drop", name));
    };
    drop();
    test.collection(name)
        .create_index(Document::new().with("body", 1), true)
        .unwrap();

    let transport = transport(&connection);
    transport.send(dummy("b", vec![])).unwrap();

    let e = transport
        .send_batch(keyed([
            ("a", dummy("a", vec![])),
            ("b", dummy("b", vec![])),
            ("c", dummy("c", vec![])),
        ]))
        .err()
        .unwrap();

    let e = downcast::<BatchSendFailedException>(&e).unwrap();
    assert_eq!(["a", "c"].map(Key::from).to_vec(), keys(e.get_envelopes()));
    let [(key, exception)] = e.get_exceptions() else {
        panic!("one exception was expected");
    };
    assert_eq!(&Key::from("b"), key);
    assert!(exception.is_a(TRANSPORT_EXCEPTION));
    assert!(exception.message().to_string_lossy().contains("E11000"));
    let found = find(&transport, &e.get_envelopes()[1].1).unwrap();
    assert_eq!("c", message_of(&found));

    assert_eq!(3, connection.get_message_count().unwrap());
    drop();
}

#[test]
fn testGetFromQueuesClaimsAcrossSeveralQueuesWithASingleRequest() {
    let test = set_up!();
    let foo = test.connect(&[("queue_name", Value::from("foo"))]);
    let bar = test.connect(&[("queue_name", Value::from("bar"))]);
    foo.delete_all().unwrap();
    bar.delete_all().unwrap();

    transport(&foo).send(dummy("from-foo", vec![])).unwrap();
    sleep_ms(2);
    transport(&bar).send(dummy("from-bar", vec![])).unwrap();

    let names = vec![Bson::from("foo"), Bson::from("bar")];
    let filter = Document::new().with("queueName", Document::new().with("$in", names));
    assert_eq!(
        2,
        test.collection(COLLECTION).count_documents(filter).unwrap()
    );

    // the transport under test is bound to the "default" queue
    let queue_names = ["foo".to_owned(), "bar".to_owned()];
    let envelopes = test
        .transport
        .get_from_queues(&queue_names, Some(2))
        .unwrap();

    assert_eq!(vec!["from-foo", "from-bar"], messages_of(&envelopes));

    for envelope in &envelopes {
        test.transport.ack(envelope).unwrap();
    }
    foo.delete_all().unwrap();
    bar.delete_all().unwrap();
}

#[test]
fn testRetryIsSentBackToTheQueueTheMessageWasReceivedFrom() {
    let test = set_up!();
    let bar = test.connect(&[("queue_name", Value::from("bar"))]);
    bar.delete_all().unwrap();

    transport(&bar).send(dummy("from-bar", vec![])).unwrap();

    let queue_names = ["bar".to_owned()];
    let envelopes = test.transport.get_from_queues(&queue_names, None).unwrap();
    assert_eq!(1, envelopes.len());

    let retry = envelopes[0].clone().with(vec![
        stamp(RedeliveryStamp::new(1, None)),
        stamp(DelayStamp::new(100)),
    ]);
    test.transport.send(retry).unwrap();
    // the worker rejects the failed message right after the retry was sent
    test.transport.reject(&envelopes[0]).unwrap();

    // exactly one document remains, in the queue the message was received from
    let documents = test
        .collection(COLLECTION)
        .find(Document::new().with("queueName", "bar"), None)
        .unwrap()
        .count();
    assert_eq!(1, documents);

    sleep_ms(150);
    let retried_envelopes = test.transport.get_from_queues(&queue_names, None).unwrap();
    assert_eq!(vec!["from-bar"], messages_of(&retried_envelopes));
    assert_eq!(
        1,
        RedeliveryStamp::get_retry_count_from_envelope(&retried_envelopes[0])
    );

    test.transport.ack(&retried_envelopes[0]).unwrap();
    bar.delete_all().unwrap();
}

#[test]
fn testRejectRemovesAMessageThatWasNeverClaimed() {
    let test = set_up!();
    let failed = test.connect(&[("queue_name", Value::from("failed"))]);
    failed.delete_all().unwrap();

    // what a failure transport holds: documents inserted by send(), never claimed
    let failed_transport = transport(&failed);
    failed_transport.send(dummy("to-fail", vec![])).unwrap();

    // what messenger:failed:remove and the skip of messenger:failed:retry do
    let envelopes = failed_transport.all(Some(1)).unwrap();
    assert_eq!(1, envelopes.len());
    failed_transport.reject(&envelopes[0]).unwrap();

    assert_eq!(0, failed.get_message_count().unwrap());
    failed.delete_all().unwrap();
}

#[test]
fn testSetupCreatesTheIndex() {
    let test = set_up!();
    test.transport.setup().unwrap();

    let indexes = test
        .client
        .get_manager()
        .execute_read_command(DATABASE, Document::new().with("listIndexes", COLLECTION))
        .unwrap();

    let expected = Bson::from(
        Document::new()
            .with("availableAt", 1)
            .with("queueName", 1)
            .with("deliveredAt", 1),
    );
    assert!(
        indexes
            .iter()
            .any(|index| index.get("key") == Some(&expected))
    );
}

#[test]
fn a_command_error_of_a_write_is_a_bulk_write_exception() {
    let test = set_up!();
    let options = WriteOptions {
        session: None,
        write_concern: WriteConcern::Default,
    };

    let e = test
        .client
        .get_collection(DATABASE, "a$b")
        .insert_one(Document::new(), &options)
        .unwrap_err();

    assert_eq!("BulkWriteException", e.class);
    assert_ne!(0, e.code);
    assert_ne!("", e.message);
    assert_eq!(Vec::<WriteError>::new(), e.write_errors);
}
