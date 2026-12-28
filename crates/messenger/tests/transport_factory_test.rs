//! Upstream: symfony/messenger Tests/Transport/TransportFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::Result;
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface;
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use php2rs_rustfony_messenger::transport::serialization::SerializerInterface;
use php2rs_rustfony_messenger::transport::{
    Transport, TransportFactory, TransportFactoryInterface, TransportInterface,
};

use crate::support::StubSerializer;

const INVALID_ARGUMENT: &str = "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

/// `createStub(TransportInterface::class)`.
struct StubTransport;

impl ReceiverInterface for StubTransport {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }
}

impl SenderInterface for StubTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        Ok(envelope)
    }

    fn class(&self) -> String {
        "MockObject_TransportInterface".to_owned()
    }
}

impl TransportInterface for StubTransport {}

/// `createStub(TransportFactoryInterface::class)` with `supports`
/// answering `supported`.
struct StubFactory {
    supported: bool,
}

impl TransportFactoryInterface for StubFactory {
    fn create_transport(
        &self,
        _dsn: &str,
        _options: &PhpArray,
        _serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        Ok(Arc::new(StubTransport))
    }

    fn supports(&self, _dsn: &str, _options: &PhpArray) -> bool {
        self.supported
    }
}

type Case = (&'static str, Vec<bool>, &'static str, Option<&'static str>);

fn provide_throws_exception_on_unsupported_transport() -> Vec<Case> {
    const AMP_SQL: &str = "No transport supports the given Messenger DSN. Run \"composer require symfony/amp-sql-messenger\" to install AMPHP SQL transport.";
    const AMQP: &str = "No transport supports the given Messenger DSN. Run \"composer require symfony/amqp-messenger\" to install AMQP transport.";
    const NONE: &str = "No transport supports the given Messenger DSN.";
    vec![
        (
            "transport supports dsn",
            vec![true],
            "foobar://barfoo",
            None,
        ),
        (
            "no transport supports dsn",
            vec![false],
            "foobar://barfoo",
            Some(NONE),
        ),
        ("empty dsn", vec![false], "", Some(NONE)),
        ("dsn with no scheme", vec![false], "barfoo@bar", Some(NONE)),
        (
            "dsn with empty scheme ",
            vec![false],
            "://barfoo@bar",
            Some(NONE),
        ),
        (
            "https dsn",
            vec![false],
            "https://sqs.foobar.amazonaws.com",
            Some(NONE),
        ),
        (
            "with package suggestion amqp://",
            vec![false],
            "amqp://foo:barfoo@bar",
            Some(AMQP),
        ),
        (
            "password",
            vec![false],
            "amqp://myuser:mypassword@broker:5672/vhost",
            Some(AMQP),
        ),
        (
            "username only",
            vec![false],
            "amqp://myuser@broker:5672/vhost",
            Some(AMQP),
        ),
        (
            "empty password",
            vec![false],
            "amqp://myuser:@broker:5672/vhost",
            Some(AMQP),
        ),
        (
            "password with a slash",
            vec![false],
            "amqp://myuser:12/34@broker:5672/vhost",
            Some(AMQP),
        ),
        (
            "with package suggestion amp-sqlite:///var/messenger.db",
            vec![false],
            "amp-sqlite:///var/messenger.db",
            Some(AMP_SQL),
        ),
        (
            "with package suggestion amp-mysql://localhost/app",
            vec![false],
            "amp-mysql://localhost/app",
            Some(AMP_SQL),
        ),
        (
            "with package suggestion amp-postgres://localhost/app",
            vec![false],
            "amp-postgres://localhost/app",
            Some(AMP_SQL),
        ),
    ]
}

#[test]
fn testThrowsExceptionOnUnsupportedTransport() {
    for (name, transport_support, dsn, expected_message) in
        provide_throws_exception_on_unsupported_transport()
    {
        let serializer = StubSerializer::unused();
        let factories = transport_support
            .into_iter()
            .map(|supported| {
                Arc::new(StubFactory { supported }) as Arc<dyn TransportFactoryInterface>
            })
            .collect();

        let factory = TransportFactory::new(factories);
        let transport = factory.create_transport(dsn, &PhpArray::new(), serializer);

        match (expected_message, transport) {
            (Some(expected), Err(error)) => {
                assert!(error.is_a(INVALID_ARGUMENT), "{name}");
                assert!(error.message().to_string().contains(expected), "{name}");
            }
            (None, Ok(_)) => {}
            (expected, Err(error)) => panic!("{name}: {expected:?}, got {}", error.message()),
            (expected, Ok(_)) => panic!("{name}: expected {expected:?}"),
        }
    }
}
