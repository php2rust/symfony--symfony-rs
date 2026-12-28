//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Tests\Transport\BeanstalkdTransportTest.php.
//!
//! Upstream: symfony/beanstalkd-messenger Tests/Transport/BeanstalkdTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_beanstalkd_messenger::transport::{
    BeanstalkdEnvelope, BeanstalkdReceivedStamp, BeanstalkdTransport,
};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::stamp;
use symfony_messenger::transport::TransportInterface;
use symfony_messenger::transport::receiver::{KeepaliveReceiverInterface, ReceiverInterface};

use crate::support::{Expect, MockConnection, MockSerializer, dummy, map, map_value};

fn get_transport(
    serializer: Option<Arc<MockSerializer>>,
    connection: Option<Arc<MockConnection>>,
) -> BeanstalkdTransport {
    let serializer = serializer.unwrap_or_else(|| Arc::new(MockSerializer::new()));
    let connection = connection.unwrap_or_else(MockConnection::new);
    BeanstalkdTransport::new(connection.connection(), Some(serializer))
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

    let connection = MockConnection::new().with_envelope(BeanstalkdEnvelope {
        id: "5".to_owned(),
        body: Some(PhpString::from("body")),
        headers: Some(map(vec![("my", Value::from("header"))])),
    });

    let transport = get_transport(Some(Arc::new(serializer)), Some(connection));

    let envelopes = transport.get(None).unwrap();
    assert!(Arc::ptr_eq(&decoded_message, envelopes[0].get_message()));
}

#[test]
fn testKeepalive() {
    let connection =
        MockConnection::new().on("keepalive", Expect::once().with(vec![Value::Int(1)]));
    let transport = get_transport(None, Some(connection));

    transport
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(BeanstalkdReceivedStamp::new("1", "bar"))],
            ),
            None,
        )
        .unwrap();
}

#[test]
fn testClose() {
    let connection = MockConnection::new().on("close", Expect::once());
    let transport = get_transport(None, Some(connection));

    transport
        .as_closeable()
        .expect("a CloseableTransportInterface")
        .close()
        .unwrap();
}
