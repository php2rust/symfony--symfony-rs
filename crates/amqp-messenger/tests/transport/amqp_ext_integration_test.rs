//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpExtIntegrationTest.php.
//!
//! The tests need a `RabbitMQ` broker at `MESSENGER_AMQP_DSN` (for example
//! `amqp://guest:guest@localhost:5672/%2f/messages`) and are skipped
//! without it. They run one at a time: they share the broker's queues.
//! `testItReceivesSignals` has no port: it runs a PHP script in a child
//! process and stops it with a pcntl signal. Nor has
//! `testClosingAPersistentTransportThatDidNotConsumeKeepsItsConnection`:
//! it checks the pool of persistent connections, which a Rust process
//! does not have.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpExtIntegrationTest.php

use std::collections::HashMap;
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::{AMQP_IMMEDIATE, AMQP_NOPARAM};
use php2rs_rustfony_amqp_messenger::transport::{
    AmqpReceivedStamp, AmqpReceiver, AmqpSender, AmqpStamp, AmqpTransport, Connection,
    ConnectionInterface,
};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, EventSubscriber};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_messenger::container::ServiceMap;
use symfony_messenger::event_listener::{
    SendFailedMessageForRetryListener, SendFailedMessageToFailureTransportListener,
    StopWorkerOnMessageLimitListener,
};
use symfony_messenger::exception::{BatchSendFailedException, downcast};
use symfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use symfony_messenger::middleware::HandleMessageMiddleware;
use symfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use symfony_messenger::stamp::{DelayStamp, RedeliveryStamp, Stamp, stamp};
use symfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use symfony_messenger::transport::sender::{KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_messenger::worker::{RunOptions, WorkerOptions};
use symfony_messenger::{Envelope, MessageBus, Worker};

use crate::support::{
    DUMMY_MESSAGE, assert_object_equals, create_serializer, dummy, list_of, map, map_value, serial,
};

/// `setUp()`: the DSN, or `None` to skip the test.
fn set_up() -> Option<(String, MutexGuard<'static, ()>)> {
    let dsn = std::env::var("MESSENGER_AMQP_DSN")
        .ok()
        .filter(|dsn| !dsn.is_empty());
    if dsn.is_none() {
        eprintln!("The \"MESSENGER_AMQP_DSN\" environment variable is required.");
    }
    dsn.map(|dsn| (dsn, serial()))
}

fn microtime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn connection(dsn: &str, options: &PhpArray) -> Arc<Connection> {
    let connection = Connection::from_dsn(dsn, options, None).unwrap();
    connection.setup().unwrap();
    connection.purge_queues().unwrap();
    Arc::new(connection)
}

fn sender(
    connection: &Arc<Connection>,
    serializer: Option<Arc<dyn SerializerInterface>>,
) -> AmqpSender {
    AmqpSender::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        serializer,
    )
}

fn receiver(
    connection: &Arc<Connection>,
    serializer: Option<Arc<dyn SerializerInterface>>,
) -> AmqpReceiver {
    AmqpReceiver::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        serializer,
    )
}

fn message(text: &str) -> Envelope {
    Envelope::new(dummy(text), Vec::new())
}

fn routing_key(key: &str) -> Stamp {
    stamp(AmqpStamp::new(
        Some(key.to_owned()),
        AMQP_NOPARAM,
        PhpArray::new(),
    ))
}

fn expiration(value: &str) -> Stamp {
    stamp(AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("expiration", Value::from(value))]),
    ))
}

fn retry(delay: i64) -> [Stamp; 2] {
    [
        stamp(DelayStamp::new(delay)),
        stamp(RedeliveryStamp::new(1, None)),
    ]
}

#[test]
fn testItSendsAndReceivesMessages() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let serializer = create_serializer();

    let connection = connection(&dsn, &PhpArray::new());

    let sender = sender(&connection, Some(Arc::clone(&serializer)));
    let receiver = receiver(&connection, Some(serializer));

    let first = message("First");
    let second = message("Second");
    sender.send(first.clone()).unwrap();
    sender.send(second.clone()).unwrap();

    let envelopes = receiver.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    let envelope = &envelopes[0];
    assert_object_equals(first.get_message(), envelope.get_message());
    assert!(envelope.last(AmqpReceivedStamp::CLASS).is_some());

    let envelopes = receiver.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    assert_object_equals(second.get_message(), envelopes[0].get_message());

    assert!(receiver.get(None).unwrap().is_empty());
}

#[test]
fn testItConsumesMessagesWithAPrefetchCount() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let serializer = create_serializer();

    let connection = connection(
        &dsn,
        &map(vec![
            ("prefetch_count", Value::Int(10)),
            ("read_timeout", Value::Float(0.5)),
        ]),
    );

    let sender = sender(&connection, Some(Arc::clone(&serializer)));
    let receiver = receiver(&connection, Some(serializer));

    for text in ["First", "Second", "Third"] {
        sender.send(message(text)).unwrap();
    }

    let envelopes = receiver.get(Some(2)).unwrap();
    assert_eq!(2, envelopes.len());
    assert_object_equals(&dummy("First"), envelopes[0].get_message());
    assert_object_equals(&dummy("Second"), envelopes[1].get_message());
    assert!(envelopes[0].last(AmqpReceivedStamp::CLASS).is_some());

    for envelope in &envelopes {
        receiver.ack(envelope).unwrap();
    }

    // the consumer stays registered from one call to the next
    let envelopes = receiver.get(Some(2)).unwrap();
    assert_eq!(1, envelopes.len());
    assert_object_equals(&dummy("Third"), envelopes[0].get_message());
    receiver.ack(&envelopes[0]).unwrap();

    // an empty queue returns once the read timeout expires
    assert!(receiver.get(Some(2)).unwrap().is_empty());

    connection.close().unwrap();
}

/// The one message that comes within `timeout` seconds; that one `get()`
/// gives for `0`.
fn receive_one(receiver: &dyn ReceiverInterface, timeout: u64) -> Envelope {
    let mut envelopes = if timeout == 0 {
        receiver.get(None).unwrap()
    } else {
        receive_envelopes(receiver, timeout)
    };
    assert_eq!(1, envelopes.len());
    envelopes.remove(0)
}

#[test]
fn testAConsumingTransportPublishesWhileTheBrokerPushesDeliveries() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let transport = create_transport(
        &dsn,
        &map(vec![
            ("prefetch_count", Value::Int(1)),
            ("confirm_timeout", Value::Int(2)),
            ("read_timeout", Value::Float(0.5)),
        ]),
    );

    transport.send(message("First")).unwrap();
    transport.send(message("Second")).unwrap();

    let first = receive_one(&*transport, 0);

    // this is how the worker retries a redelivered message: rejected first, published again afterwards;
    // the reject frees the prefetch slot and "Second" is pushed before the confirm of the publish arrives
    transport.reject(&first).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    transport
        .send(first.with([stamp(DelayStamp::new(500))]))
        .unwrap();

    let second = receive_one(&*transport, 0);
    assert_object_equals(&dummy("Second"), second.get_message());

    transport.ack(&second).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    transport.send(message("Third")).unwrap();

    let third = receive_one(&*transport, 2);
    assert_object_equals(&dummy("Third"), third.get_message());
    transport.ack(&third).unwrap();

    let retried = receive_one(&*transport, 2);
    assert_object_equals(&dummy("First"), retried.get_message());
    transport.ack(&retried).unwrap();

    transport.as_closeable().unwrap().close().unwrap();
}

fn keyed(messages: &[(&str, &str)]) -> KeyedEnvelopes {
    messages
        .iter()
        .map(|&(key, text)| (Key::from(key), message(text)))
        .collect()
}

fn keys<T>(list: &[(Key, T)]) -> Vec<Key> {
    list.iter().map(|(key, _)| key.clone()).collect()
}

#[test]
fn testItSendsABatchOfMessagesAndWaitsForTheirConfirmsOnce() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let serializer = create_serializer();

    let connection = connection(&dsn, &map(vec![("confirm_timeout", Value::Int(2))]));

    let sender = sender(&connection, Some(Arc::clone(&serializer)));
    let receiver = receiver(&connection, Some(serializer));

    sender.send(message("First")).unwrap();

    let mut envelopes = keyed(&[("a", "Second"), ("b", "Delayed"), ("c", "Third")]);
    envelopes[1].1 = envelopes[1].1.clone().with([stamp(DelayStamp::new(1000))]);

    let sent = sender
        .as_batch_sender()
        .unwrap()
        .send_batch(envelopes)
        .unwrap();
    assert_eq!(["a", "b", "c"].map(Key::from).to_vec(), keys(&sent));

    for expected in ["First", "Second", "Third", "Delayed"] {
        let envelope = receive_one(&receiver, 5);
        assert_object_equals(&dummy(expected), envelope.get_message());
        receiver.ack(&envelope).unwrap();
    }
}

#[test]
fn testItTellsWhichMessagesOfABatchTheBrokerRejected() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let serializer = create_serializer();

    let connection = connection(
        &dsn,
        &map(vec![
            ("confirm_timeout", Value::Int(2)),
            (
                "exchange",
                map_value(vec![("name", Value::from("messages_batch"))]),
            ),
            (
                "queues",
                map_value(vec![(
                    "messages_batch",
                    map_value(vec![(
                        "arguments",
                        map_value(vec![
                            ("x-max-length", Value::Int(3)),
                            ("x-overflow", Value::from("reject-publish")),
                        ]),
                    )]),
                )]),
            ),
        ]),
    );

    let sender = sender(&connection, Some(Arc::clone(&serializer)));
    let receiver = receiver(&connection, Some(serializer));

    sender.send(message("First")).unwrap();

    let envelopes = keyed(&[
        ("a", "Second"),
        ("b", "Third"),
        ("c", "Fourth"),
        ("d", "Fifth"),
    ]);
    let Err(e) = sender.as_batch_sender().unwrap().send_batch(envelopes) else {
        panic!("An exception should have been thrown.");
    };
    let e = downcast::<BatchSendFailedException>(&e).expect("a BatchSendFailedException");
    assert_eq!(["a", "b"].map(Key::from).to_vec(), keys(e.get_envelopes()));
    assert_eq!(["c", "d"].map(Key::from).to_vec(), keys(e.get_exceptions()));
    assert!(
        e.get_exceptions()[0]
            .1
            .is_a("Symfony\\Component\\Messenger\\Exception\\TransportException")
    );

    for expected in ["First", "Second", "Third"] {
        let envelopes = receiver.get(None).unwrap();
        assert_eq!(1, envelopes.len());
        assert_object_equals(&dummy(expected), envelopes[0].get_message());
        receiver.ack(&envelopes[0]).unwrap();
    }

    assert!(receiver.get(None).unwrap().is_empty());
}

#[test]
fn testItSendsAndReceivesMessagesThroughDefaultExchange() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let serializer = create_serializer();

    let connection = connection(
        &dsn,
        &map(vec![(
            "exchange",
            map_value(vec![("name", Value::from(""))]),
        )]),
    );

    let sender = sender(&connection, Some(Arc::clone(&serializer)));
    let receiver = receiver(&connection, Some(serializer));

    let first = Envelope::new(dummy("First"), vec![routing_key("messages")]);
    let second = Envelope::new(dummy("Second"), vec![routing_key("messages")]);
    sender.send(first.clone()).unwrap();
    sender.send(second.clone()).unwrap();

    let envelopes = receiver.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    let envelope = &envelopes[0];
    assert_object_equals(first.get_message(), envelope.get_message());
    assert!(envelope.last(AmqpReceivedStamp::CLASS).is_some());

    let envelopes = receiver.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    assert_object_equals(second.get_message(), envelopes[0].get_message());

    assert!(receiver.get(None).unwrap().is_empty());
}

/// `assertApproximateDuration($startTime, $expectedDuration)`.
fn assert_approximate_duration(start_time: f64, expected_duration: i64) {
    let actual_duration = microtime() - start_time;

    #[expect(clippy::cast_precision_loss, reason = "a few seconds")]
    let expected = expected_duration as f64;
    assert!(
        (expected - actual_duration).abs() <= 0.5,
        "Duration was not within expected range: {actual_duration}"
    );
}

/// `receiveEnvelopes($receiver, $timeout)`.
fn receive_envelopes(receiver: &dyn ReceiverInterface, timeout: u64) -> Vec<Envelope> {
    let start = Instant::now();
    let mut envelopes = Vec::new();
    while envelopes.is_empty() && start.elapsed() < Duration::from_secs(timeout) {
        envelopes = receiver.get(None).unwrap();
    }

    envelopes
}

#[test]
fn testRetryAndDelay() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(&dsn, &PhpArray::new());

    let sender = sender(&connection, None);
    let receiver = receiver(&connection, None);

    // send a first message
    sender.send(message("First")).unwrap();

    // receive it immediately and imitate a redeliver with 2 second delay
    let envelopes = receiver.get(None).unwrap();
    let envelope = envelopes[0].clone();
    let new_envelope = envelope.with(retry(2000));
    sender.send(new_envelope).unwrap();
    receiver.ack(&envelope).unwrap();

    // send a 2nd message with a shorter delay and custom routing key
    let custom_routing_key_message = dummy("custom routing key");
    let envelope_custom_routing_key = Envelope::new(
        Arc::clone(&custom_routing_key_message),
        vec![
            stamp(DelayStamp::new(1000)),
            routing_key("my_custom_routing_key"),
        ],
    );
    sender.send(envelope_custom_routing_key).unwrap();

    // wait for next message (but max at 3 seconds)
    let start_time = microtime();
    let envelopes = receive_envelopes(&receiver, 3);

    // duration should be about 1 second
    assert_approximate_duration(start_time, 1);

    // this should be the custom routing key message first
    assert_eq!(1, envelopes.len());
    receiver.ack(&envelopes[0]).unwrap();
    assert_object_equals(&custom_routing_key_message, envelopes[0].get_message());

    // wait for final message (but max at 3 seconds)
    let envelopes = receive_envelopes(&receiver, 3);
    // duration should be about 2 seconds
    assert_approximate_duration(start_time, 2);

    // verify the stamp still exists from the last send
    assert_eq!(1, envelopes.len());
    let retry_stamp = envelopes[0]
        .last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS)
        .expect("a RedeliveryStamp");
    assert_eq!(1, retry_stamp.get_retry_count());

    receiver.ack(&envelope).unwrap();
}

#[test]
fn testAnExpirationShorterThanTheDelayDoesNotReleaseTheMessageEarly() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(&dsn, &PhpArray::new());

    let sender = sender(&connection, None);
    let receiver = receiver(&connection, None);

    sender
        .send(Envelope::new(dummy("Retried"), vec![expiration("1000")]))
        .unwrap();
    let envelopes = receiver.get(None).unwrap();
    receiver.ack(&envelopes[0]).unwrap();

    let start_time = microtime();
    sender.send(envelopes[0].with(retry(2000))).unwrap();
    sender
        .send(Envelope::new(
            dummy("Delayed"),
            vec![stamp(DelayStamp::new(2000)), expiration("100")],
        ))
        .unwrap();

    let envelopes = receive_envelopes(&receiver, 3);
    assert_approximate_duration(start_time, 2);
    assert_eq!(1, envelopes.len());
    receiver.ack(&envelopes[0]).unwrap();

    let envelopes = receive_envelopes(&receiver, 3);
    assert_approximate_duration(start_time, 2);
    assert_eq!(1, envelopes.len());
    receiver.ack(&envelopes[0]).unwrap();
}

/// `receiveWithQueueName($receiver)`.
fn receive_with_queue_name(receiver: &AmqpReceiver) -> HashMap<String, Envelope> {
    // let RabbitMQ receive messages
    std::thread::sleep(Duration::from_millis(100));

    let mut received_envelopes = HashMap::new();
    for envelope in receiver.get(Some(2)).unwrap() {
        let queue_name = envelope
            .last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
            .unwrap()
            .get_queue_name()
            .to_owned();
        receiver.ack(&envelope).unwrap();
        received_envelopes.insert(queue_name, envelope);
    }

    received_envelopes
}

fn queues(queues: Vec<(&str, Vec<&str>)>) -> Value {
    map_value(
        queues
            .into_iter()
            .map(|(name, keys)| {
                let options = if keys.is_empty() {
                    PhpArray::new()
                } else {
                    map(vec![(
                        "binding_keys",
                        list_of(keys.into_iter().map(Value::from).collect()),
                    )])
                };
                (name, Value::Array(options))
            })
            .collect(),
    )
}

fn exchange(pairs: Vec<(&str, &str)>) -> Value {
    map_value(
        pairs
            .into_iter()
            .map(|(k, v)| (k, Value::from(v)))
            .collect(),
    )
}

#[test]
fn testRetryAffectsOnlyOriginalQueue() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(
        &dsn,
        &map(vec![
            (
                "exchange",
                exchange(vec![
                    ("name", "messages_topic"),
                    ("type", "topic"),
                    ("default_publish_routing_key", "topic_routing_key"),
                ]),
            ),
            (
                "queues",
                queues(vec![
                    ("A", vec!["topic_routing_key"]),
                    ("B", vec!["topic_routing_key"]),
                ]),
            ),
        ]),
    );

    let sender = sender(&connection, None);
    let receiver = receiver(&connection, None);

    // initial delivery: should receive in both queues
    sender.send(message("Payload")).unwrap();

    let received_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(2, received_envelopes.len());
    assert!(received_envelopes.contains_key("A"));
    assert!(received_envelopes.contains_key("B"));

    // retry: should receive in only "A" queue
    let retry_envelope = received_envelopes["A"].with(retry(10));
    sender.send(retry_envelope).unwrap();

    let retried_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(1, retried_envelopes.len());
    assert!(retried_envelopes.contains_key("A"));
}

#[test]
fn testRetryWithoutDelayAffectsOnlyOriginalQueue() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(
        &dsn,
        &map(vec![
            (
                "exchange",
                exchange(vec![("name", "messages_fanout"), ("type", "fanout")]),
            ),
            (
                "queues",
                queues(vec![("fanout_A", vec![]), ("fanout_B", vec![])]),
            ),
        ]),
    );

    let sender = sender(&connection, None);
    let receiver = receiver(&connection, None);

    sender.send(message("Payload")).unwrap();

    let received_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(2, received_envelopes.len());

    let retry_envelope = received_envelopes["fanout_A"].with(retry(0));
    sender.send(retry_envelope).unwrap();

    let retried_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(1, retried_envelopes.len());
    assert!(retried_envelopes.contains_key("fanout_A"));
}

#[test]
fn testRetryWithoutDelayReachesOriginalQueueOfDirectExchange() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(
        &dsn,
        &map(vec![
            (
                "exchange",
                exchange(vec![
                    ("name", "messages_direct"),
                    ("type", "direct"),
                    ("default_publish_routing_key", "direct_routing_key"),
                ]),
            ),
            (
                "queues",
                queues(vec![("direct_queue", vec!["direct_routing_key"])]),
            ),
        ]),
    );

    let sender = sender(&connection, None);
    let receiver = receiver(&connection, None);

    sender.send(message("Payload")).unwrap();

    let received_envelopes = receive_with_queue_name(&receiver);
    assert!(received_envelopes.contains_key("direct_queue"));

    let retry_envelope = received_envelopes["direct_queue"].with(retry(0));
    sender.send(retry_envelope).unwrap();

    let retried_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(1, retried_envelopes.len());
    assert!(retried_envelopes.contains_key("direct_queue"));
}

#[test]
fn testRetryWithoutDelayDoesNotReachTheQueuesOfTheCcHeader() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(
        &dsn,
        &map(vec![
            (
                "exchange",
                exchange(vec![
                    ("name", "messages_cc"),
                    ("type", "direct"),
                    ("default_publish_routing_key", "cc_main"),
                ]),
            ),
            (
                "queues",
                queues(vec![
                    ("cc_main", vec!["cc_main"]),
                    ("cc_other", vec!["cc_other"]),
                ]),
            ),
        ]),
    );

    let sender = sender(&connection, None);
    let receiver = receiver(&connection, None);

    let cc = stamp(AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![(
            "headers",
            map_value(vec![("CC", list_of(vec![Value::from("cc_other")]))]),
        )]),
    ));
    sender
        .send(Envelope::new(dummy("Payload"), vec![cc]))
        .unwrap();

    let received_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(2, received_envelopes.len());

    let retry_envelope = received_envelopes["cc_main"].with(retry(0));
    sender.send(retry_envelope).unwrap();

    let retried_envelopes = receive_with_queue_name(&receiver);
    assert_eq!(1, retried_envelopes.len());
    assert!(retried_envelopes.contains_key("cc_main"));
}

#[test]
fn testItCountsMessagesInQueue() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let serializer = create_serializer();

    let connection = connection(&dsn, &PhpArray::new());

    let sender = sender(&connection, Some(serializer));

    sender.send(message("First")).unwrap();
    sender.send(message("Second")).unwrap();
    sender.send(message("Third")).unwrap();

    std::thread::sleep(Duration::from_secs(1)); // give amqp a moment to have the messages ready
    assert_eq!(3, connection.count_messages_in_queues().unwrap());
}

/// `createTransport($options)`.
/// Whether the transport's next message is `expected`.
fn assert_next(transport: &AmqpTransport, expected: &str) {
    let envelopes = transport.get(None).unwrap();
    assert_eq!(1, envelopes.len());
    assert_object_equals(&dummy(expected), envelopes[0].get_message());
}

fn transport(connection: &Arc<Connection>) -> AmqpTransport {
    AmqpTransport::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        Some(create_serializer()),
    )
}

#[test]
fn testTheTransportConnectsAgainAfterBeingClosed() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(&dsn, &PhpArray::new());
    let transport = transport(&connection);
    transport.send(message("First")).unwrap();
    let amqp_connection = Arc::downgrade(&connection.channel().unwrap().get_connection());

    transport.as_closeable().unwrap().close().unwrap();
    assert!(amqp_connection.upgrade().is_none());

    transport.send(message("Second")).unwrap();
    assert_next(&transport, "First");
    assert_next(&transport, "Second");
}

fn prefetch(count: i64) -> (&'static str, Value) {
    ("prefetch_count", Value::Int(count))
}

fn persistent() -> (&'static str, Value) {
    ("persistent", Value::from("true"))
}

#[rstest]
#[case(vec![prefetch(3)])]
#[case(vec![prefetch(3), persistent()])]
#[case(vec![])]
#[case(vec![persistent()])]
fn testClosingTheTransportReleasesTheMessagesItDidNotHandle(
    #[case] options: Vec<(&'static str, Value)>,
) {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let consuming = connection(&dsn, &map(options));
    let transport = transport(&consuming);
    let close = || transport.as_closeable().unwrap().close().unwrap();
    for text in ["First", "Second", "Third"] {
        transport.send(message(text)).unwrap();
    }

    transport.ack(&transport.get(None).unwrap()[0]).unwrap();
    close();

    let count = transport
        .as_message_count_aware()
        .unwrap()
        .get_message_count()
        .unwrap();
    assert_eq!(2, count);

    transport.send(message("Fourth")).unwrap();
    let plain = Arc::new(Connection::from_dsn(&dsn, &PhpArray::new(), None).unwrap());
    let envelopes = receiver(&plain, Some(create_serializer()))
        .get(Some(10))
        .unwrap();
    assert_eq!(3, envelopes.len());
    for (expected, envelope) in ["Second", "Third", "Fourth"].iter().zip(&envelopes) {
        assert_object_equals(&dummy(expected), envelope.get_message());
    }

    transport.send(message("Fifth")).unwrap();
    let envelopes = transport.get(None).unwrap();
    assert_object_equals(&dummy("Fifth"), envelopes[0].get_message());
    transport.ack(&envelopes[0]).unwrap();
    close();
}

#[rstest]
#[case(vec![prefetch(3)])]
#[case(vec![prefetch(3), persistent()])]
fn testClosingATransportWhoseConnectionWasDroppedByTheBroker(
    #[case] options: Vec<(&'static str, Value)>,
) {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let connection = connection(&dsn, &map(options));
    let transport = transport(&connection);
    transport.send(message("First")).unwrap();
    transport.send(message("Second")).unwrap();
    transport.get(None).unwrap();

    // RabbitMQ does not implement the "immediate" flag: it closes the connection when this asynchronous publish arrives
    connection
        .exchange()
        .unwrap()
        .publish(&PhpString::from(""), None, AMQP_IMMEDIATE, &PhpArray::new())
        .unwrap();

    let observer = Connection::from_dsn(&dsn, &PhpArray::new(), None).unwrap();
    for _ in 0..100 {
        if observer.count_messages_in_queues().unwrap() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(2, observer.count_messages_in_queues().unwrap());

    transport.as_closeable().unwrap().close().unwrap();

    let count = transport
        .as_message_count_aware()
        .unwrap()
        .get_message_count()
        .unwrap();
    assert_eq!(2, count);
}

fn create_transport(dsn: &str, options: &PhpArray) -> Arc<AmqpTransport> {
    let connection = Connection::from_dsn(dsn, options, None).unwrap();
    // '' === ($options['exchange']['name'] ?? null)
    let default_exchange = match options.get(&"exchange".into()) {
        Some(Value::Array(exchange)) => {
            matches!(exchange.get(&"name".into()), Some(Value::String(name)) if name.is_empty())
        }
        _ => false,
    };
    if default_exchange {
        for queue_name in connection.get_queue_names() {
            connection
                .queue(&queue_name)
                .unwrap()
                .declare_queue()
                .unwrap();
        }
    } else {
        connection.setup().unwrap();
    }
    connection.purge_queues().unwrap();

    Arc::new(AmqpTransport::new(
        Arc::new(connection),
        Some(Arc::new(PhpSerializer::new())),
    ))
}

/// A container with the one service `main`.
fn locator<T: ?Sized>(service: Arc<T>) -> Arc<ServiceMap<T>> {
    let mut map = ServiceMap::default();
    map.set("main", service);
    Arc::new(map)
}

fn subscribe(dispatcher: &EventDispatcher, subscriber: impl EventSubscriber + 'static) {
    dispatcher
        .add_subscriber(Arc::new(subscriber) as Arc<dyn EventSubscriber>)
        .unwrap();
}

/// `assertFailedMessageReachesTheFailureTransport($main, $failure, $maxRetries, $stamps)`.
fn assert_failed_message_reaches_the_failure_transport(
    main: &Arc<AmqpTransport>,
    failure: &Arc<AmqpTransport>,
    max_retries: i64,
    stamps: Vec<Stamp>,
) -> Envelope {
    main.send(Envelope::new(dummy("Failing"), stamps)).unwrap();

    let bus = Arc::new(MessageBus::new(vec![Arc::new(
        HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                DUMMY_MESSAGE.to_owned(),
                vec![HandlerDescriptor::new(
                    "Closure",
                    Arc::new(|_: &[Value]| {
                        Err(Arc::new(Thrown::new("RuntimeException", "Boom.", 0)) as _)
                    }),
                    PhpArray::new(),
                )],
            )])),
            false,
            None,
        ),
    )]));
    let dispatcher = Arc::new(EventDispatcher::new());
    subscribe(
        &dispatcher,
        StopWorkerOnMessageLimitListener::new(1 + max_retries, None).unwrap(),
    );
    subscribe(
        &dispatcher,
        SendFailedMessageForRetryListener::new(
            locator(Arc::clone(main) as Arc<dyn SenderInterface>),
            locator(
                Arc::new(MultiplierRetryStrategy::new(max_retries, 100, 2.0, 0, 0.1).unwrap())
                    as Arc<dyn RetryStrategyInterface>,
            ),
        ),
    );
    subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(
            locator(Arc::clone(failure) as Arc<dyn SenderInterface>),
            None,
            Vec::new(),
        ),
    );

    let worker = Worker::new(
        vec![("main".to_owned(), Arc::clone(main) as Receiver)],
        bus,
        WorkerOptions {
            event_dispatcher: Some(dispatcher as Arc<dyn EventDispatcherInterface>),
            ..WorkerOptions::default()
        },
    );
    worker
        .run(&RunOptions {
            sleep: 10000,
            time_limit: Some(10.0),
            ..RunOptions::default()
        })
        .unwrap();

    let failed = failure.get(None).unwrap();

    assert_eq!(
        1,
        failed.len(),
        "The failed message did not reach the failure transport."
    );
    assert_object_equals(&dummy("Failing"), failed[0].get_message());
    failure.ack(&failed[0]).unwrap();
    assert!(
        main.get(None).unwrap().is_empty(),
        "The failed message went back to its original queue."
    );

    failed[0].clone()
}

fn failure_exchange(with_routing_key: bool) -> PhpArray {
    let mut exchange_options = vec![("name", "messages_failed"), ("type", "direct")];
    if with_routing_key {
        exchange_options.push(("default_publish_routing_key", "failed"));
    }
    let binding_keys = if with_routing_key {
        vec!["failed"]
    } else {
        vec![]
    };
    map(vec![
        ("exchange", exchange(exchange_options)),
        ("queues", queues(vec![("messages_failed", binding_keys)])),
    ])
}

#[test]
fn testAFailedMessageReachesAFailureTransportOnTheDefaultExchange() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let options = |queue: &str| {
        map(vec![
            ("auto_setup", Value::Bool(false)),
            (
                "exchange",
                exchange(vec![("name", ""), ("default_publish_routing_key", queue)]),
            ),
            ("queues", queues(vec![(queue, vec![])])),
        ])
    };
    let main = create_transport(&dsn, &options("messages_main"));
    let failure = create_transport(&dsn, &options("messages_failed"));

    assert_failed_message_reaches_the_failure_transport(&main, &failure, 0, vec![]);
}

#[test]
fn testAFailedMessageReachesAFailureTransportOnADirectExchange() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let main = create_transport(&dsn, &PhpArray::new());
    let failure = create_transport(&dsn, &failure_exchange(true));

    assert_failed_message_reaches_the_failure_transport(&main, &failure, 0, vec![]);
}

#[test]
fn testAFailedMessageReachesAFailureTransportOnADirectExchangeAfterItsRetries() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let main = create_transport(&dsn, &PhpArray::new());
    let failure = create_transport(&dsn, &failure_exchange(true));

    assert_failed_message_reaches_the_failure_transport(&main, &failure, 2, vec![]);
}

#[test]
fn testAFailedMessageReachesAFailureTransportWithoutADefaultRoutingKeyAfterItsRetries() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let main = create_transport(&dsn, &PhpArray::new());
    let failure = create_transport(&dsn, &failure_exchange(false));

    assert_failed_message_reaches_the_failure_transport(&main, &failure, 2, vec![]);
}

#[test]
fn testAFailedMessageDoesNotInheritTheExpirationOfTheOriginalMessage() {
    let Some((dsn, _serial)) = set_up() else {
        return;
    };
    let main = create_transport(&dsn, &PhpArray::new());
    let failure = create_transport(&dsn, &failure_exchange(true));

    let failed = assert_failed_message_reaches_the_failure_transport(
        &main,
        &failure,
        0,
        vec![expiration("600000")],
    );

    let expiration = failed
        .last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
        .unwrap()
        .get_amqp_envelope()
        .get_expiration()
        .map(str::to_owned);
    assert!(matches!(expiration.as_deref(), None | Some("")));
}
