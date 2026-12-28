//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Tests\Transport\BeanstalkdReceiverTest.php.
//!
//! Upstream: symfony/beanstalkd-messenger Tests/Transport/BeanstalkdReceiverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_beanstalkd_messenger::transport::{
    BeanstalkdEnvelope, BeanstalkdPriorityStamp, BeanstalkdReceivedStamp, BeanstalkdReceiver,
};
use rstest::rstest;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException};
use symfony_messenger::stamp::{SentForRetryStamp, Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{KeepaliveReceiverInterface, ReceiverInterface};

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockSerializer, assert_object_equals, create_serializer,
    dummy, map,
};

const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// `createBeanstalkdEnvelope()`.
fn create_beanstalkd_envelope() -> BeanstalkdEnvelope {
    BeanstalkdEnvelope {
        id: "1".to_owned(),
        body: Some(PhpString::from("{\"message\": \"Hi\"}")),
        headers: Some(map(vec![("type", Value::from(DUMMY_MESSAGE))])),
    }
}

#[test]
fn testItReturnsTheDecodedMessageToTheHandler() {
    let serializer = create_serializer();

    let tube = "foo bar";

    let connection = MockConnection::new()
        .with_envelope(create_beanstalkd_envelope())
        .on("get", Expect::once())
        .on("getTube", Expect::once().returns(tube));

    let receiver = BeanstalkdReceiver::new(connection.connection(), Some(serializer));
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());
    let actual_envelope = &actual_envelopes[0];
    assert_object_equals(&dummy("Hi"), actual_envelope.get_message());

    let received_stamp = actual_envelope
        .last_of::<BeanstalkdReceivedStamp>(BeanstalkdReceivedStamp::CLASS)
        .expect("a BeanstalkdReceivedStamp");

    assert_eq!("1", received_stamp.get_id());
    assert_eq!(tube, received_stamp.get_tube());

    let transport_message_id_stamp = actual_envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .expect("a TransportMessageIdStamp");
    assert_eq!(&Value::from("1"), transport_message_id_stamp.get_id());
}

#[test]
fn testItReturnsEmptyArrayIfThereAreNoMessages() {
    let serializer = create_serializer();

    let connection = MockConnection::new().on("get", Expect::once());

    let receiver = BeanstalkdReceiver::new(connection.connection(), Some(serializer));
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(0, actual_envelopes.len());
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
    serializer.mock.on("decode", Expect::once());

    let beanstalkd_envelope = create_beanstalkd_envelope();
    let connection = MockConnection::new()
        .with_envelope(beanstalkd_envelope.clone())
        .on("get", Expect::once())
        .on(
            "getMessagePriority",
            Expect::once()
                .with(vec![Value::from(beanstalkd_envelope.id.as_str())])
                .returns(2),
        )
        .on("getTube", Expect::once().returns("tube"));

    let receiver = BeanstalkdReceiver::new(connection.connection(), Some(Arc::new(serializer)));
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert!(envelopes[0].get_message().instance_of(DECODING_FAILED));
}

#[rstest]
#[case::no_stamp(vec![], None, false)]
#[case::with_sent_for_retry_true(vec![stamp(SentForRetryStamp::new(true))], None, true)]
#[case::with_sent_for_retry_true_and_priority(
    vec![stamp(BeanstalkdPriorityStamp::new(2)), stamp(SentForRetryStamp::new(true))],
    Some(2),
    true
)]
#[case::with_sent_for_retry_false(vec![stamp(SentForRetryStamp::new(false))], None, false)]
fn testReject(
    #[case] stamps: Vec<Stamp>,
    #[case] priority: Option<i64>,
    #[case] force_delete: bool,
) {
    let serializer = create_serializer();

    let id = "some id";

    let connection = MockConnection::new().on(
        "reject",
        Expect::once().with(vec![
            Value::from(id),
            priority.map_or(Value::Null, Value::Int),
            Value::Bool(force_delete),
        ]),
    );

    let mut envelope = Envelope::new(dummy("Oy"), Vec::new())
        .with(vec![stamp(BeanstalkdReceivedStamp::new(id, "foo bar"))]);
    for stamp in stamps {
        envelope = envelope.with(vec![stamp]);
    }

    let receiver = BeanstalkdReceiver::new(connection.connection(), Some(serializer));
    receiver.reject(&envelope).unwrap();
}

#[test]
fn testKeepalive() {
    let serializer = create_serializer();

    let connection =
        MockConnection::new().on("keepalive", Expect::once().with(vec![Value::Int(1)]));

    let receiver = BeanstalkdReceiver::new(connection.connection(), Some(serializer));
    receiver
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(BeanstalkdReceivedStamp::new("1", "bar"))],
            ),
            None,
        )
        .unwrap();
}
