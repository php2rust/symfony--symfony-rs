//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Tests\Transport\BeanstalkdTransportFactoryTest.php.
//!
//! `assertEquals()` of two transports compares their connections and
//! serializers: here the connections' debug output (configuration, tube,
//! options; Pheanstalk's client does not show its host) and the
//! serializer's identity.
//!
//! Upstream: symfony/beanstalkd-messenger Tests/Transport/BeanstalkdTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_beanstalkd_messenger::transport::{
    BeanstalkdTransport, BeanstalkdTransportFactory, Connection,
};
use symfony_messenger::transport::TransportFactoryInterface;
use symfony_messenger::transport::serialization::SerializerInterface;

use crate::support::MockSerializer;

#[test]
fn testSupports() {
    let factory = BeanstalkdTransportFactory::new();

    assert!(factory.supports("beanstalkd://127.0.0.1", &PhpArray::new()));
    assert!(!factory.supports("doctrine://127.0.0.1", &PhpArray::new()));
}

#[test]
fn testCreateTransport() {
    let factory = BeanstalkdTransportFactory::new();
    let serializer: Arc<dyn SerializerInterface> = Arc::new(MockSerializer::new());

    let expected = BeanstalkdTransport::new(
        Arc::new(Connection::from_dsn("beanstalkd://127.0.0.1", &PhpArray::new()).unwrap()),
        Some(Arc::clone(&serializer)),
    );
    let transport = factory
        .create_transport(
            "beanstalkd://127.0.0.1",
            &PhpArray::new(),
            Arc::clone(&serializer),
        )
        .unwrap();
    let transport = (transport.as_ref() as &dyn Any)
        .downcast_ref::<BeanstalkdTransport>()
        .expect("a BeanstalkdTransport");

    let connection = |transport: &BeanstalkdTransport| {
        format!(
            "{:?}",
            (transport.connection().as_ref() as &dyn Any)
                .downcast_ref::<Connection>()
                .expect("a Connection")
        )
    };
    assert_eq!(connection(&expected), connection(transport));
    assert!(Arc::ptr_eq(expected.serializer(), transport.serializer()));
}
