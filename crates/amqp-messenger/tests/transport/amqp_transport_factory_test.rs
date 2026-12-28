//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpTransportFactoryTest.php.
//!
//! `assertEquals()` of two transports compares their connections (their
//! options). `testOptionsAreNotExposedInTrace` checks that the exception,
//! its message and its debug output do not hold the password: Rust
//! errors have no trace of call arguments.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_amqp_messenger::transport::{AmqpTransport, AmqpTransportFactory, Connection};
use symfony_messenger::transport::TransportFactoryInterface;

use crate::support::{MockSerializer, map};

#[test]
fn testSupportsOnlyAmqpTransports() {
    let factory = AmqpTransportFactory::new();

    assert!(factory.supports("amqp://localhost", &PhpArray::new()));
    assert!(!factory.supports("sqs://localhost", &PhpArray::new()));
    assert!(!factory.supports("invalid-dsn", &PhpArray::new()));
}

#[test]
fn testItCreatesTheTransport() {
    let factory = AmqpTransportFactory::new();
    let serializer = Arc::new(MockSerializer::new());
    let options = map(vec![("host", Value::from("localhost"))]);

    let expected = Connection::from_dsn("amqp://localhost", &options, None).unwrap();

    let transport = factory
        .create_transport("amqp://localhost", &options, serializer)
        .unwrap();
    let transport = (transport.as_ref() as &dyn Any)
        .downcast_ref::<AmqpTransport>()
        .expect("an AmqpTransport");
    let connection = (transport.connection().as_ref() as &dyn Any)
        .downcast_ref::<Connection>()
        .expect("a Connection");
    assert_eq!(&expected, connection);
}

#[test]
fn testOptionsAreNotExposedInTrace() {
    let factory = AmqpTransportFactory::new();

    let Err(e) = factory.create_transport(
        "amqp://localhost",
        &map(vec![
            ("password", Value::from("s3cr3t")),
            ("foo", Value::from("bar")),
        ]),
        Arc::new(MockSerializer::new()),
    ) else {
        panic!("An exception should have been thrown.");
    };
    assert!(e.is_a("LogicException"));
    assert!(!e.message().to_string_lossy().contains("s3cr3t"));
    assert!(!format!("{e:?}").contains("s3cr3t"));
}
