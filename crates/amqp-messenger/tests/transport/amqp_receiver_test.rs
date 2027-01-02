//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpReceiverTest.php.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpReceiverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::{AMQP_NOPARAM, AmqpEnvelope, AmqpExceptionClass};
use php2rs_rustfony_amqp_messenger::transport::{AmqpReceivedStamp, AmqpReceiver};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{QueueReceiverInterface, ReceiverInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockSerializer, MockTransportConnection, amqp_exception,
    assert_object_equals, create_serializer, dummy, list_of, lock, map, map_value,
};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// `createAMQPEnvelope($messageId, $body)`.
fn create_amqp_envelope(message_id: Option<&str>) -> AmqpEnvelope {
    AmqpEnvelope {
        body: PhpString::from("{\"message\": \"Hi\"}"),
        routing_key: "dummy_routing_key".to_owned(),
        headers: map(vec![("type", Value::from(DUMMY_MESSAGE))]),
        message_id: message_id.map(str::to_owned),
        ..AmqpEnvelope::default()
    }
}

fn receiver(
    connection: &Arc<MockTransportConnection>,
    serializer: Arc<dyn SerializerInterface>,
) -> AmqpReceiver {
    AmqpReceiver::new(connection.connection(), Some(serializer))
}

fn received_envelope(amqp_envelope: AmqpEnvelope) -> Envelope {
    let stamps: Vec<Stamp> = vec![stamp(AmqpReceivedStamp::new(amqp_envelope, "queueName"))];
    Envelope::new(crate::support::std_class(), stamps)
}

#[test]
fn testItReturnsTheDecodedMessageToTheHandler() {
    let serializer = create_serializer();

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(create_amqp_envelope(None)))])
        .on("get", Expect::once().with(vec![Value::from("queueName")]));

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());
    assert_object_equals(&dummy("Hi"), actual_envelopes[0].get_message());
}

/// The queue name of the message's `AmqpReceivedStamp`.
fn queue_name(envelope: &Envelope) -> String {
    envelope
        .last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
        .expect("an AmqpReceivedStamp")
        .get_queue_name()
        .to_owned()
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// Enough messages for each of the queues.
fn many() -> Vec<symfony_messenger::exception::Result<Option<AmqpEnvelope>>> {
    (0..4)
        .map(|_| Ok(Some(create_amqp_envelope(None))))
        .collect()
}

#[test]
fn testItConsumesWhenAPrefetchCountIsSet() {
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName", "otherQueueName"])
        .on("getPrefetchCount", Expect::any().returns(20))
        .on("get", Expect::never())
        .on(
            "consume",
            Expect::once().with(vec![
                list_of(vec![
                    Value::from("queueName"),
                    Value::from("otherQueueName"),
                ]),
                Value::Int(3),
            ]),
        );
    *lock(&connection.consumed) = vec![
        ("queueName".to_owned(), create_amqp_envelope(None)),
        ("otherQueueName".to_owned(), create_amqp_envelope(None)),
    ];

    let receiver = receiver(&connection, create_serializer());
    let envelopes = receiver.get(Some(3)).unwrap();

    assert_eq!(2, envelopes.len());
    assert_object_equals(&dummy("Hi"), envelopes[0].get_message());
    assert_eq!("queueName", queue_name(&envelopes[0]));
    assert_eq!("otherQueueName", queue_name(&envelopes[1]));
}

#[test]
fn testGetAcceptsFetchSize() {
    let serializer = create_serializer();

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes(
            "queueName",
            vec![Ok(Some(create_amqp_envelope(None))), Ok(None)],
        )
        .on(
            "get",
            Expect::exactly(2).with(vec![Value::from("queueName")]),
        );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(Some(7)).unwrap();

    assert_eq!(1, actual_envelopes.len());
}

#[test]
fn testGetFromQueuesAcceptsFetchSize() {
    let serializer = create_serializer();

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes(
            "queueName",
            vec![Ok(Some(create_amqp_envelope(None))), Ok(None)],
        )
        .on(
            "get",
            Expect::exactly(2).with(vec![Value::from("queueName")]),
        );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver
        .get_from_queues(&["queueName".to_owned()], Some(7))
        .unwrap();

    assert_eq!(1, actual_envelopes.len());
}

#[test]
fn testGetFromQueuesDoesNotFetchMoreThanFetchSizeFromMultipleQueues() {
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queue1", "queue2", "queue3"])
        .with_envelopes("queue1", many())
        .with_envelopes("queue2", many())
        .with_envelopes("queue3", many())
        .on("get", Expect::exactly(2));

    let receiver = receiver(&connection, create_serializer());

    assert_eq!(1, receiver.get(None).unwrap().len());
    assert_eq!(
        1,
        receiver
            .get_from_queues(&names(&["queue1", "queue2", "queue3"]), None)
            .unwrap()
            .len()
    );
}

#[test]
fn testGetVisitsQueuesInTurnAcrossCalls() {
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queue1", "queue2", "queue3"])
        .with_envelopes("queue1", many())
        .with_envelopes("queue3", many());

    let receiver = receiver(&connection, create_serializer());
    let queue_names: Vec<String> = (0..3)
        .flat_map(|_| receiver.get(None).unwrap())
        .map(|envelope| queue_name(&envelope))
        .collect();

    assert_eq!(vec!["queue1", "queue3", "queue1"], queue_names);
}

#[test]
fn testGetFromQueuesVisitsQueuesInTurnWithAFetchSizeSmallerThanTheNumberOfQueues() {
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queue1", "queue2", "queue3"])
        .with_envelopes("queue1", many())
        .with_envelopes("queue2", many())
        .with_envelopes("queue3", many());

    let receiver = receiver(&connection, create_serializer());
    let fetches: Vec<Vec<String>> = (0..3)
        .map(|_| {
            receiver
                .get_from_queues(&names(&["queue1", "queue2", "queue1", "queue3"]), Some(2))
                .unwrap()
                .iter()
                .map(queue_name)
                .collect()
        })
        .collect();

    assert_eq!(
        vec![
            names(&["queue1", "queue2"]),
            names(&["queue3", "queue1"]),
            names(&["queue2", "queue3"]),
        ],
        fetches
    );
}

#[test]
fn testCollectingMessagesKeepsEveryQueue() {
    let connection = MockTransportConnection::new()
        .with_queue_names(&["first", "second"])
        .with_envelopes("first", vec![Ok(Some(create_amqp_envelope(None)))])
        .with_envelopes("second", vec![Ok(Some(create_amqp_envelope(None)))]);

    let messages = receiver(&connection, create_serializer())
        .get(Some(2))
        .unwrap();

    let queues: Vec<String> = messages.iter().map(queue_name).collect();
    assert_eq!(names(&["first", "second"]), queues);
}

#[test]
fn testItOnlyGetsMessagesFromConfiguredQueues() {
    let serializer = create_serializer();

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queue1", "queue2"])
        .with_envelopes("queue1", vec![Ok(Some(create_amqp_envelope(None)))])
        .on("get", Expect::once().with(vec![Value::from("queue1")]));

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver
        .get_from_queues(&["queue1".to_owned(), "unknown_queue".to_owned()], None)
        .unwrap();

    assert_eq!(1, actual_envelopes.len());
    assert_eq!(
        "queue1",
        actual_envelopes[0]
            .last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
            .unwrap()
            .get_queue_name()
    );
}

#[test]
fn testItThrowsATransportExceptionIfItCannotAcknowledgeMessage() {
    let serializer = Arc::new(MockSerializer::new());
    let amqp_envelope = create_amqp_envelope(None);
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .on(
            "ack",
            Expect::once()
                .with(vec![Value::Null, Value::from("queueName")])
                .throws(amqp_exception(AmqpExceptionClass::Exception, "")),
        );

    let receiver = receiver(&connection, serializer);
    let e = receiver.ack(&received_envelope(amqp_envelope)).unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

#[test]
fn testItThrowsATransportExceptionIfItCannotRejectMessage() {
    let serializer = Arc::new(MockSerializer::new());
    let amqp_envelope = create_amqp_envelope(None);
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .on(
            "nack",
            Expect::once()
                .with(vec![
                    Value::Null,
                    Value::from("queueName"),
                    Value::Int(AMQP_NOPARAM),
                ])
                .throws(amqp_exception(AmqpExceptionClass::Exception, "")),
        );

    let receiver = receiver(&connection, serializer);
    let e = receiver
        .reject(&received_envelope(amqp_envelope))
        .unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

fn assert_received(actual_envelope: &Envelope, amqp_envelope: &AmqpEnvelope) {
    assert_object_equals(&dummy("Hi"), actual_envelope.get_message());

    let amqp_received_stamp = actual_envelope
        .last_of::<AmqpReceivedStamp>(AmqpReceivedStamp::CLASS)
        .expect("an AmqpReceivedStamp");
    let received = amqp_received_stamp.get_amqp_envelope();
    assert_eq!(amqp_envelope.get_body(), received.get_body());
    assert_eq!(amqp_envelope.get_headers(), received.get_headers());
    assert_eq!(amqp_envelope.get_message_id(), received.get_message_id());
}

#[test]
fn testTransportMessageIdStampIsCreatedWhenMessageIdIsSet() {
    let serializer = create_serializer();

    let id = "01946fcb-4bcb-7aa7-9727-dac1c0374443";
    let amqp_envelope = create_amqp_envelope(Some(id));

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(amqp_envelope.clone()))])
        .on("get", Expect::once().with(vec![Value::from("queueName")]));

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());

    let actual_envelope = &actual_envelopes[0];
    assert_received(actual_envelope, &amqp_envelope);

    let transport_message_id_stamp = actual_envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .expect("a TransportMessageIdStamp");
    assert_eq!(&Value::from(id), transport_message_id_stamp.get_id());
}

#[test]
fn testTransportMessageIdStampIsNotCreatedWhenMessageIdIsNotSet() {
    let serializer = create_serializer();

    let amqp_envelope = create_amqp_envelope(None);

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(amqp_envelope.clone()))])
        .on("get", Expect::once().with(vec![Value::from("queueName")]));

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());

    let actual_envelope = &actual_envelopes[0];
    assert_received(actual_envelope, &amqp_envelope);

    assert!(
        actual_envelope
            .last(TransportMessageIdStamp::CLASS)
            .is_none()
    );
}

#[test]
fn testItReturnsSerializedEnvelopeWhenDecodingFails() {
    let serializer = MockSerializer {
        decode: Box::new(|_| {
            Err(
                MessengerException::new(ExceptionClass::MessageDecodingFailed(PhpArray::new()), "")
                    .into_throwable(),
            )
        }),
        ..MockSerializer::new()
    };

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(create_amqp_envelope(None)))]);

    let receiver = receiver(&connection, Arc::new(serializer));
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert!(envelopes[0].get_message().instance_of(DECODING_FAILED));
}

#[test]
fn testItSupportsKeepalive() {
    let receiver = AmqpReceiver::new(MockTransportConnection::new().connection(), None);

    assert!(receiver.as_keepalive_receiver().is_some());
}

/// `keepalive()` on a received message.
fn keepalive(
    connection: &Arc<MockTransportConnection>,
) -> symfony_messenger::exception::Result<()> {
    receiver(connection, Arc::new(MockSerializer::new()))
        .as_keepalive_receiver()
        .expect("a KeepaliveReceiverInterface")
        .keepalive(&received_envelope(create_amqp_envelope(None)), None)
}

#[test]
fn testItKeepsReceivedMessageAlive() {
    let connection = MockTransportConnection::new().on("keepalive", Expect::once());

    keepalive(&connection).unwrap();
}

#[test]
fn testItThrowsATransportExceptionIfItCannotKeepMessageAlive() {
    let connection = MockTransportConnection::new().on(
        "keepalive",
        Expect::once().throws(amqp_exception(AmqpExceptionClass::Exception, "")),
    );

    let e = keepalive(&connection).unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

#[test]
fn testItPassesTheRoutingKeyToTheSerializer() {
    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(create_amqp_envelope(None)))]);

    let mut serializer = MockSerializer::new();
    serializer.decode = Box::new(|_| Ok(Envelope::new(dummy("Hi"), Vec::new())));
    serializer.mock.on(
        "decode",
        Expect::once().with(vec![map_value(vec![
            ("body", Value::from("{\"message\": \"Hi\"}")),
            (
                "headers",
                map_value(vec![("type", Value::from(DUMMY_MESSAGE))]),
            ),
            (
                "extra",
                map_value(vec![("routing_key", Value::from("dummy_routing_key"))]),
            ),
        ])]),
    );

    receiver(&connection, Arc::new(serializer))
        .get(None)
        .unwrap();
}
