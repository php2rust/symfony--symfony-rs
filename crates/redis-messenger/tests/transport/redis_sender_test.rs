//! Port of Symfony\Component\Messenger\Bridge\Redis\Tests\Transport\RedisSenderTest.php.
//!
//! Upstream: symfony/redis-messenger Tests/Transport/RedisSenderTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::stamp::TransportMessageIdStamp;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_redis_messenger::transport::{ConnectionInterface, RedisSender};

use crate::support::{Expect, MockConnection, MockSerializer, dummy, dummy_headers};

#[test]
fn testSend() {
    let envelope = Envelope::new(dummy("Oy"), Vec::new());
    let mut encoded = PhpArray::new();
    encoded.insert("body", Value::from("..."));
    encoded.insert("headers", dummy_headers());

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "add",
        Expect::once()
            .with(vec![Value::from("..."), dummy_headers()])
            .returns("THE_MESSAGE_ID"),
    );

    let expected = envelope.clone();
    let serializer = Arc::new(MockSerializer {
        decode: Box::new(|_| unreachable!("decode is not called")),
        encode: Box::new(move |e| {
            assert!(Arc::ptr_eq(expected.get_message(), e.get_message()));
            Ok(encoded.clone())
        }),
    });

    let sender = RedisSender::new(
        Arc::clone(&connection) as Arc<dyn ConnectionInterface>,
        serializer,
    );

    let stamp = sender
        .send(envelope)
        .unwrap()
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS);

    let stamp = stamp.unwrap_or_else(|| {
        panic!(
            "A \"{}\" stamp should be added",
            TransportMessageIdStamp::CLASS
        )
    });
    assert_eq!(&Value::from("THE_MESSAGE_ID"), stamp.get_id());
}
