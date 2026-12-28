//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Tests\Transport\AmpSqlTransportTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Transport/AmpSqlTransportTest.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_amp_sql_messenger::transport::backend::SqliteBackend;
use php2rs_rustfony_amp_sql_messenger::transport::connection::Configuration;
use php2rs_rustfony_amp_sql_messenger::transport::{AmpSqlTransport, Connection};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::{DelayStamp, Stamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, MessageCountAwareInterface,
    ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{CloseableTransportInterface, SetupableTransportInterface};

use crate::support::{
    DatabaseFile, StubSerializer, delay, dummy, encoded_body, message_id, message_value,
    message_values, php_serializer, range,
};

fn create_transport_with(
    database: &DatabaseFile,
    options: Configuration,
    serializer: Arc<dyn SerializerInterface>,
) -> AmpSqlTransport {
    let pool = database.pool(2);
    AmpSqlTransport::new(
        Arc::new(Connection::new(
            Box::new(move || Ok(Arc::new(pool.clone()))),
            Box::new(SqliteBackend),
            options,
        )),
        serializer,
    )
}

fn create_transport(database: &DatabaseFile, options: Configuration) -> AmpSqlTransport {
    create_transport_with(database, options, php_serializer())
}

fn redeliver_timeout(redeliver_timeout: i64) -> Configuration {
    Configuration {
        redeliver_timeout,
        ..Configuration::default()
    }
}

fn delayed(milliseconds: i64) -> Vec<Stamp> {
    vec![stamp(DelayStamp::new(milliseconds))]
}

/// A list of messages, each with the delay.
fn messages(numbers: impl Iterator<Item = u32>, delay: Option<i64>) -> KeyedEnvelopes {
    (0..)
        .map(Key::Int)
        .zip(
            range(numbers)
                .iter()
                .map(|value| dummy(value, delay.map_or_else(Vec::new, delayed))),
        )
        .collect()
}

fn all(transport: &AmpSqlTransport) -> Vec<Envelope> {
    transport.all(None).unwrap()
}

#[test]
fn testSendReceiveAcknowledgeAndReject() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    let sent = transport.send(dummy("first", vec![])).unwrap();
    transport.send(dummy("second", vec![])).unwrap();

    assert!(matches!(message_id(&sent), Some(Value::Int(_))));
    assert_eq!(2, transport.get_message_count().unwrap());

    let received = transport.get(Some(2)).unwrap();
    assert_eq!(vec!["first", "second"], message_values(&received));
    assert_eq!(0, transport.get_message_count().unwrap());

    transport.ack(&received[0]).unwrap();
    transport.reject(&received[1]).unwrap();

    assert!(all(&transport).is_empty());
    transport.close().unwrap();
}

#[test]
fn testBinarySerializedBodyRoundTrips() {
    const SERIALIZED_BODY: &[u8] = b"binary\0body\xff";
    let database = DatabaseFile::new();
    let transport = create_transport_with(
        &database,
        Configuration::default(),
        Arc::new(StubSerializer {
            encode: Box::new(|| Ok(encoded_body(SERIALIZED_BODY))),
            decode: Box::new(|encoded_envelope| {
                assert_eq!(
                    Some(&Value::String(PhpString::from(SERIALIZED_BODY.to_vec()))),
                    encoded_envelope.get(&Key::from("body"))
                );
                Ok(dummy("binary", vec![]))
            }),
        }),
    );

    transport.send(dummy("binary", vec![])).unwrap();
    let received = transport.get(None).unwrap();

    assert_eq!("binary", message_value(&received[0]));
    transport.ack(&received[0]).unwrap();
    transport.close().unwrap();
}

#[test]
fn testNumericHeaderNameRoundTrips() {
    fn headers() -> PhpArray {
        PhpArray::list([Value::from("zero")])
    }
    let database = DatabaseFile::new();
    let transport = create_transport_with(
        &database,
        Configuration::default(),
        Arc::new(StubSerializer {
            encode: Box::new(|| {
                let mut encoded = encoded_body(b"body");
                encoded.insert("headers", Value::Array(headers()));
                Ok(encoded)
            }),
            decode: Box::new(|encoded_envelope| {
                assert_eq!(
                    Some(&Value::Array(headers())),
                    encoded_envelope.get(&Key::from("headers"))
                );
                Ok(dummy("numeric", vec![]))
            }),
        }),
    );

    transport.send(dummy("numeric", vec![])).unwrap();
    let received = transport.get(None).unwrap();

    assert_eq!("numeric", message_value(&received[0]));
    transport.ack(&received[0]).unwrap();
    transport.close().unwrap();
}

#[test]
fn testDelayedDelivery() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport.send(dummy("later", delayed(60_000))).unwrap();

    assert!(transport.get(None).unwrap().is_empty());
    assert_eq!(0, transport.get_message_count().unwrap());

    transport.send(dummy("delayed", delayed(1000))).unwrap();
    delay(1.05);
    let received = transport.get(Some(2)).unwrap();
    assert_eq!(vec!["delayed"], message_values(&received));
    transport.ack(&received[0]).unwrap();
    transport.close().unwrap();
}

#[test]
fn testRedeliveryAfterClaimTimeout() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, redeliver_timeout(0));

    transport.send(dummy("redelivered", vec![])).unwrap();
    let first = transport.get(None).unwrap();
    delay(0.01);
    let second = transport.get(None).unwrap();

    assert_eq!(message_id(&first[0]), message_id(&second[0]));
    transport.ack(&second[0]).unwrap();
    transport.close().unwrap();
}

#[test]
fn testKeepaliveExtendsClaim() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, redeliver_timeout(4));

    transport.send(dummy("kept-alive", vec![])).unwrap();
    let received = transport.get(None).unwrap();
    // the timings leave seconds of slack on each side: a loaded runner
    // that drifts must not push the keepalive past the initial claim,
    // nor the assertion below past the extended one
    delay(2.0);
    transport.keepalive(&received[0], Some(4)).unwrap();
    delay(2.5);

    assert!(transport.get(None).unwrap().is_empty());
    transport.ack(&received[0]).unwrap();
    transport.close().unwrap();
}

#[test]
fn testListingIncludesOnlyCurrentlyAvailableMessages() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport.send(dummy("claimed", vec![])).unwrap();
    transport.send(dummy("delayed", delayed(60_000))).unwrap();
    transport.send(dummy("available", vec![])).unwrap();
    transport.get(None).unwrap();

    assert_eq!(vec!["available"], message_values(&all(&transport)));
    transport.close().unwrap();
}

#[test]
fn testQueueIsolationAndFailureTransportOperations() {
    let database = DatabaseFile::new();
    let queue = |name: &str| {
        create_transport(
            &database,
            Configuration {
                queue_name: PhpString::from(name),
                ..Configuration::default()
            },
        )
    };
    let async_transport = queue("async");
    let failed = queue("failed");

    async_transport.send(dummy("async", vec![])).unwrap();
    let failed_message = failed.send(dummy("failed", vec![])).unwrap();
    let failed_id = message_id(&failed_message).unwrap();

    assert_eq!(1, async_transport.get_message_count().unwrap());
    assert_eq!(1, failed.get_message_count().unwrap());
    let failed_envelope = failed.find(&failed_id).unwrap().unwrap();
    assert_eq!("failed", message_value(&failed_envelope));
    assert!(async_transport.find(&failed_id).unwrap().is_none());
    assert_eq!(vec!["failed"], message_values(&all(&failed)));

    failed.reject(&failed_envelope).unwrap();
    assert_eq!(0, failed.get_message_count().unwrap());
    assert_eq!(1, async_transport.get_message_count().unwrap());
    async_transport.close().unwrap();
    failed.close().unwrap();
}

#[test]
fn testSetupIsIdempotent() {
    let database = DatabaseFile::new();
    let options = Configuration {
        auto_setup: false,
        ..Configuration::default()
    };
    let first = create_transport(&database, options.clone());
    let second = create_transport(&database, options);

    std::thread::scope(|scope| {
        let first_setup = scope.spawn(|| first.setup());
        let second_setup = scope.spawn(|| second.setup());
        first_setup.join().unwrap().unwrap();
        second_setup.join().unwrap().unwrap();
    });
    first.setup().unwrap();
    first.send(dummy("setup", vec![])).unwrap();

    assert_eq!(1, first.get_message_count().unwrap());
    first.close().unwrap();
    second.close().unwrap();
}

#[test]
fn testConcurrentConsumersClaimMessageOnlyOnce() {
    let database = DatabaseFile::new();
    let sender = create_transport(&database, Configuration::default());
    let first_consumer = create_transport(&database, Configuration::default());
    let second_consumer = create_transport(&database, Configuration::default());

    sender.setup().unwrap();
    sender.send(dummy("once", vec![])).unwrap();
    let claims = std::thread::scope(|scope| {
        let first = scope.spawn(|| first_consumer.get(None).unwrap());
        let second = scope.spawn(|| second_consumer.get(None).unwrap());
        let mut claims = first.join().unwrap();
        claims.extend(second.join().unwrap());
        claims
    });

    assert_eq!(1, claims.len());
    sender.ack(&claims[0]).unwrap();
    assert_eq!(0, sender.get_message_count().unwrap());
    sender.close().unwrap();
    first_consumer.close().unwrap();
    second_consumer.close().unwrap();
}

#[test]
fn testSendBatch() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    let sent = transport
        .send_batch(vec![
            (Key::from("a"), dummy("a", vec![])),
            (Key::from("b"), dummy("b", delayed(60_000))),
            (Key::from("c"), dummy("c", vec![])),
        ])
        .unwrap();

    let keys: Vec<Key> = sent.iter().map(|(key, _)| key.clone()).collect();
    assert_eq!(["a", "b", "c"].map(Key::from).to_vec(), keys);
    assert_eq!("b", message_value(&sent[1].1));
    assert!(message_id(&sent[0].1).is_none());
    assert_eq!(2, transport.get_message_count().unwrap());

    let received = transport.get(Some(3)).unwrap();
    assert_eq!(vec!["a", "c"], message_values(&received));
    transport.close().unwrap();
}

#[test]
fn testSendBatchSplitInSeveralStatements() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport.send_batch(messages(1..=150, None)).unwrap();

    assert_eq!(range(1..=150), message_values(&all(&transport)));
    transport.close().unwrap();
}

#[test]
fn testListingReadsTheMessagesInBatchesInTheOrderOfTheirAvailability() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport.send_batch(messages(1..=150, None)).unwrap();
    transport
        .send_batch(messages(151..=250, Some(-60_000)))
        .unwrap();

    assert_eq!(
        range((151..=250).chain(1..=150)),
        message_values(&all(&transport))
    );
    transport.close().unwrap();
}

#[test]
fn testListingReadsTheMessagesBatchByBatch() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport.send_batch(messages(1..=150, None)).unwrap();

    let messages = all(&transport);
    let mut listing = transport.all_lazily(None);
    let mut listed = vec![listing.next().unwrap().unwrap()];
    assert_eq!("1", message_value(&listed[0]));

    transport.reject(&messages[149]).unwrap();
    transport.send(dummy("151", vec![])).unwrap();

    listed.extend(listing.map(Result::unwrap));
    assert_eq!(range(1..=149), message_values(&listed));
    transport.close().unwrap();
}

/// Lists the messages of `transport`, and sends each again with `stamps`.
fn list_and_send_again(transport: &AmpSqlTransport, stamps: &[Stamp]) -> Vec<String> {
    let mut messages = Vec::new();
    for envelope in transport.all_lazily(None) {
        let envelope = envelope.unwrap();
        messages.push(message_value(&envelope));

        if messages.len() == 300 {
            break;
        }

        transport
            .send(Envelope::new(
                Arc::clone(envelope.get_message()),
                stamps.to_vec(),
            ))
            .unwrap();
    }
    messages
}

#[test]
fn testListingEndsWhenEachListedMessageIsSentAgain() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport.send_batch(messages(1..=150, None)).unwrap();

    assert_eq!(range(1..=150), list_and_send_again(&transport, &[]));
    transport.close().unwrap();
}

#[test]
fn testListingDoesNotListTheMessagesSentDuringTheListing() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, Configuration::default());

    transport
        .send_batch(messages(1..=150, Some(-60_000)))
        .unwrap();

    assert_eq!(
        range(1..=150),
        list_and_send_again(&transport, &delayed(-60_000))
    );
    transport.close().unwrap();
}

#[test]
fn testListingDoesNotListAgainTheMessagesReceivedDuringTheListing() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, redeliver_timeout(0));

    transport.send(dummy("first", vec![])).unwrap();
    transport.send(dummy("second", vec![])).unwrap();

    let mut listing = transport.all_lazily(None);
    let mut listed = vec![listing.next().unwrap().unwrap()];
    assert_eq!("first", message_value(&listed[0]));

    transport.get(Some(2)).unwrap();
    delay(0.1);

    listed.extend(listing.map(Result::unwrap));
    assert_eq!(vec!["first", "second"], message_values(&listed));
    transport.close().unwrap();
}

#[test]
fn testListingListsTheMessagesWhoseDeliveryTimedOutLast() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, redeliver_timeout(0));

    transport.send(dummy("timed out", vec![])).unwrap();
    transport.send(dummy("first", vec![])).unwrap();
    transport.send(dummy("second", vec![])).unwrap();
    transport.get(None).unwrap();
    delay(0.1);

    assert_eq!(
        vec!["first", "second", "timed out"],
        message_values(&all(&transport))
    );
    transport.close().unwrap();
}

#[test]
fn testListingListsTheMessagesWhoseDeliveryTimedOutByDeliveryDate() {
    let database = DatabaseFile::new();
    let transport = create_transport(&database, redeliver_timeout(0));

    transport.send_batch(messages(1..=100, None)).unwrap();
    transport
        .send_batch(messages(101..=150, Some(-60_000)))
        .unwrap();
    let received: HashMap<String, Envelope> = transport
        .get(Some(150))
        .unwrap()
        .into_iter()
        .map(|envelope| (message_value(&envelope), envelope))
        .collect();
    for value in ["3", "2", "1"] {
        delay(0.01);
        transport.keepalive(&received[value], None).unwrap();
    }
    delay(0.1);

    assert_eq!(
        range((101..=150).chain(4..=100).chain([3, 2, 1])),
        message_values(&all(&transport))
    );
    transport.close().unwrap();
}
