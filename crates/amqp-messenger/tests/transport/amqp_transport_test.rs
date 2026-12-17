//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpTransportTest.php.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpTransportTest.php

use std::sync::Arc;

use php_value::{PhpString, Value};
use symfony_amqp_messenger::ext_amqp::AmqpEnvelope;
use symfony_amqp_messenger::transport::AmqpTransport;
use symfony_messenger::Envelope;
use symfony_messenger::transport::TransportInterface;
use symfony_messenger::transport::receiver::ReceiverInterface;

use crate::support::{Expect, MockSerializer, MockTransportConnection, dummy, map, map_value};

fn get_transport(
    serializer: Option<Arc<MockSerializer>>,
    connection: Option<Arc<MockTransportConnection>>,
) -> AmqpTransport {
    let serializer = serializer.unwrap_or_else(|| Arc::new(MockSerializer::new()));
    let connection = connection.unwrap_or_else(MockTransportConnection::new);
    AmqpTransport::new(connection.connection(), Some(serializer))
}

fn is_transport(_: &dyn TransportInterface) -> bool {
    true
}

#[test]
fn testItIsATransport() {
    let transport = get_transport(None, None);

    assert!(is_transport(&transport));
}

#[test]
fn testReceivesMessages() {
    let decoded_message = dummy("Decoded.");
    let message = Arc::clone(&decoded_message);
    let mut serializer = MockSerializer::new();
    serializer.decode = Box::new(move |_| Ok(Envelope::new(Arc::clone(&message), Vec::new())));
    serializer.mock.on(
        "decode",
        Expect::once().with(vec![map_value(vec![
            ("body", Value::from("body")),
            ("headers", map_value(vec![("my", Value::from("header"))])),
        ])]),
    );

    let amqp_envelope = AmqpEnvelope {
        body: PhpString::from("body"),
        headers: map(vec![("my", Value::from("header"))]),
        ..AmqpEnvelope::default()
    };

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(amqp_envelope))])
        .on("get", Expect::once().with(vec![Value::from("queueName")]));

    let transport = get_transport(Some(Arc::new(serializer)), Some(connection));

    let envelopes = transport.get(None).unwrap();
    assert!(Arc::ptr_eq(&decoded_message, envelopes[0].get_message()));
}
