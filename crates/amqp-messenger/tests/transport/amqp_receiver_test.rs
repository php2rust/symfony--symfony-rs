//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpReceiverTest.php.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpReceiverTest.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value};
use symfony_amqp_messenger::ext_amqp::{AMQP_NOPARAM, AmqpEnvelope, AmqpExceptionClass};
use symfony_amqp_messenger::transport::{AmqpReceivedStamp, AmqpReceiver};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{QueueReceiverInterface, ReceiverInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockSerializer, MockTransportConnection, amqp_exception,
    assert_object_equals, create_serializer, dummy, map,
};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// `createAMQPEnvelope($messageId, $body)`.
fn create_amqp_envelope(message_id: Option<&str>) -> AmqpEnvelope {
    AmqpEnvelope {
        body: PhpString::from("{\"message\": \"Hi\"}"),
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
