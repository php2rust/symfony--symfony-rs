//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\AmazonSqsReceiverTest.php.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/AmazonSqsReceiverTest.php

use std::sync::Arc;

use async_aws_core::exception::Error as AwsError;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_amazon_sqs_messenger::transport::{
    AmazonSqsReceivedStamp, AmazonSqsReceiver, SqsEnvelope,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException};
use symfony_messenger::stamp::{TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, assert_object_equals, aws_thrown,
    create_serializer, dummy, map, network_exception,
};

const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// `createSqsEnvelope()`.
fn create_sqs_envelope() -> SqsEnvelope {
    SqsEnvelope {
        id: "1".to_owned(),
        body: PhpString::from("{\"message\": \"Hi\"}"),
        headers: map(vec![("type", Value::from(DUMMY_MESSAGE))]),
        system_attributes: PhpArray::new(),
    }
}

#[test]
fn testItReturnsTheDecodedMessageToTheHandler() {
    let serializer = create_serializer();

    let connection = MockConnection::new().with_envelopes(vec![create_sqs_envelope()]);

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(serializer));
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());
    assert_object_equals(&dummy("Hi"), actual_envelopes[0].get_message());
}

#[test]
fn testGetUsesFetchSizeWhenProvided() {
    let serializer = create_serializer();

    let connection = MockConnection::new()
        .with_envelopes(vec![create_sqs_envelope()])
        .on("get", Expect::once().with(vec![Value::Int(7)]));

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(serializer));
    let actual_envelopes = receiver.get(Some(7)).unwrap();

    assert_eq!(1, actual_envelopes.len());
}

#[test]
fn testItReturnsMultipleDecodedMessagesWhenAvailable() {
    let serializer = create_serializer();

    let connection = MockConnection::new().with_envelopes(vec![
        create_sqs_envelope(),
        SqsEnvelope {
            id: "2".to_owned(),
            body: PhpString::from("{\"message\": \"Hello\"}"),
            headers: map(vec![("type", Value::from(DUMMY_MESSAGE))]),
            system_attributes: PhpArray::new(),
        },
    ]);

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(serializer));
    let actual_envelopes = receiver.get(Some(2)).unwrap();

    assert_eq!(2, actual_envelopes.len());
    assert_object_equals(&dummy("Hi"), actual_envelopes[0].get_message());
    assert_object_equals(&dummy("Hello"), actual_envelopes[1].get_message());
}

#[test]
fn testGetReplacesExistingTransportMessageIdStamps() {
    let serializer = Arc::new(PhpSerializer::new());
    let encoded_envelope = serializer
        .encode(&Envelope::new(
            dummy("Hi"),
            vec![
                stamp(TransportMessageIdStamp::new(Value::from("1"))),
                stamp(TransportMessageIdStamp::new(Value::from("2"))),
            ],
        ))
        .unwrap();
    let body = match encoded_envelope.get(&"body".into()) {
        Some(Value::String(body)) => body.clone(),
        other => panic!("no body: {other:?}"),
    };

    let connection = MockConnection::new().with_envelopes(vec![SqsEnvelope {
        id: "3".to_owned(),
        body,
        headers: map(vec![]),
        system_attributes: PhpArray::new(),
    }]);

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(serializer));
    let envelopes = receiver.get(None).unwrap();

    let ids: Vec<Value> = envelopes[0]
        .all_of(TransportMessageIdStamp::CLASS)
        .iter()
        .map(|stamp| {
            (&**stamp as &dyn PhpObject)
                .downcast_ref::<TransportMessageIdStamp>()
                .expect("a TransportMessageIdStamp")
                .get_id()
                .clone()
        })
        .collect();
    assert_eq!(vec![Value::from("3")], ids);
}

#[test]
fn testItReturnsSerializedEnvelopeWhenDecodingFails() {
    let mut serializer = MockSerializer::new();
    serializer.decode = Box::new(|encoded| {
        Err(
            MessengerException::new(ExceptionClass::MessageDecodingFailed(encoded.clone()), "")
                .into_throwable(),
        )
    });

    let connection = MockConnection::new().with_envelopes(vec![create_sqs_envelope()]);

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(Arc::new(serializer)));
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert!(envelopes[0].get_message().instance_of(DECODING_FAILED));
}

#[test]
fn testItPassesSystemAttributesToStamp() {
    let system_attributes = map(vec![
        ("ApproximateReceiveCount", Value::from("3")),
        ("SentTimestamp", Value::from("1638000000000")),
    ]);
    let connection = MockConnection::new().with_envelopes(vec![SqsEnvelope {
        system_attributes: system_attributes.clone(),
        ..create_sqs_envelope()
    }]);

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(create_serializer()));
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());

    let stamp = actual_envelopes[0]
        .last_of::<AmazonSqsReceivedStamp>(AmazonSqsReceivedStamp::CLASS)
        .unwrap();
    assert_eq!(&system_attributes, stamp.get_system_attributes());
}

#[test]
fn testKeepalive() {
    let serializer = create_serializer();

    let connection = MockConnection::new().on(
        "keepalive",
        Expect::once().with(vec![Value::from("123"), Value::Int(10)]),
    );

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(serializer));
    receiver
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(AmazonSqsReceivedStamp::new("123"))],
            ),
            Some(10),
        )
        .unwrap();
}

#[test]
fn testReject() {
    let serializer = create_serializer();

    let connection =
        MockConnection::new().on("reject", Expect::once().with(vec![Value::from("123")]));

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(serializer));
    receiver
        .reject(&Envelope::new(
            dummy("foo"),
            vec![stamp(AmazonSqsReceivedStamp::new("123"))],
        ))
        .unwrap();
}

/// `expectException(TransportException::class)` and its message.
fn assert_transport_exception(e: &symfony_messenger::exception::Throwable, message: &str) {
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
    assert_eq!(PhpString::from(message), e.message());
}

#[test]
fn testItConvertsNetworkExceptionDuringGetIntoTransportException() {
    let connection =
        MockConnection::new().on("get", Expect::any().throws(aws_thrown(network_exception())));

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(create_serializer()));

    let e = receiver.get(None).unwrap_err();
    assert_transport_exception(&e, "Could not contact remote server.");
}

#[test]
fn testItConvertsNetworkExceptionDuringAckIntoTransportException() {
    let connection = MockConnection::new().on(
        "delete",
        Expect::any().throws(aws_thrown(network_exception())),
    );

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(create_serializer()));

    let e = receiver
        .ack(&Envelope::new(
            dummy("Hi"),
            vec![stamp(AmazonSqsReceivedStamp::new("1"))],
        ))
        .unwrap_err();
    assert_transport_exception(&e, "Could not contact remote server.");
}

#[test]
fn testItConvertsNetworkExceptionDuringRejectIntoTransportException() {
    let connection = MockConnection::new().on(
        "reject",
        Expect::any().throws(aws_thrown(network_exception())),
    );

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(create_serializer()));

    let e = receiver
        .reject(&Envelope::new(
            dummy("Oops"),
            vec![stamp(AmazonSqsReceivedStamp::new("id"))],
        ))
        .unwrap_err();
    assert_transport_exception(&e, "Could not contact remote server.");
}

#[test]
fn testItConvertsNetworkExceptionDuringGetMessageCountIntoTransportException() {
    let connection = MockConnection::new().on(
        "getMessageCount",
        Expect::any().throws(aws_thrown(network_exception())),
    );

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(create_serializer()));

    let e = receiver.get_message_count().unwrap_err();
    assert_transport_exception(&e, "Could not contact remote server.");
}

#[test]
fn testItConvertsUnparsableResponseIntoTransportException() {
    let connection = MockConnection::new().on(
        "get",
        Expect::any().throws(aws_thrown(AwsError::unparsable_response(
            "Could not parse response as array.",
            None,
        ))),
    );

    let receiver = AmazonSqsReceiver::new(connection.connection(), Some(create_serializer()));

    let e = receiver.get(None).unwrap_err();
    assert_transport_exception(&e, "Could not parse response as array.");
}
