//! Transports: how messages are sent and received.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/TransportInterface.php Transport/TransportFactoryInterface.php Transport/TransportFactory.php Transport/SetupableTransportInterface.php Transport/CloseableTransportInterface.php

pub mod batch_collector;
pub mod in_memory;
pub mod outbox_sender;
pub mod receiver;
pub mod sender;
pub mod serialization;
pub mod sync;

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use receiver::ReceiverInterface;
use sender::SenderInterface;
use serialization::SerializerInterface;

use crate::exception::{ExceptionClass, MessengerException, Result};

/// `TransportInterface`: a receiver and a sender.
pub trait TransportInterface: ReceiverInterface + SenderInterface + Any {}

/// A shared transport.
pub type Transport = Arc<dyn TransportInterface>;

/// `$transport instanceof $class` for a concrete transport class.
pub fn transport_is<T: TransportInterface>(transport: &Transport) -> bool {
    (Arc::clone(transport) as Arc<dyn Any + Send + Sync>)
        .downcast::<T>()
        .is_ok()
}

/// `SetupableTransportInterface`.
pub trait SetupableTransportInterface: Send + Sync {
    /// `setup()`.
    ///
    /// # Errors
    ///
    /// What the transport throws.
    fn setup(&self) -> Result<()>;
}

/// `CloseableTransportInterface`.
pub trait CloseableTransportInterface: Send + Sync {
    /// `close()`.
    ///
    /// # Errors
    ///
    /// What the transport throws.
    fn close(&self) -> Result<()>;
}

/// `TransportFactoryInterface`.
pub trait TransportFactoryInterface: Send + Sync {
    /// `createTransport($dsn, $options, $serializer)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN the factory cannot use.
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport>;

    /// `supports($dsn, $options)`.
    fn supports(&self, dsn: &str, options: &PhpArray) -> bool;
}

/// `TransportFactory`: the first factory that supports the DSN.
pub struct TransportFactory {
    factories: Vec<Arc<dyn TransportFactoryInterface>>,
}

impl TransportFactory {
    /// `new TransportFactory($factories)`.
    pub const fn new(factories: Vec<Arc<dyn TransportFactoryInterface>>) -> Self {
        Self { factories }
    }
}

impl TransportFactoryInterface for TransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        if let Some(factory) = self.factories.iter().find(|f| f.supports(dsn, options)) {
            return factory.create_transport(dsn, options, serializer);
        }

        // Help the user to select Symfony packages based on protocol.
        let starts = |prefixes: &[&str]| prefixes.iter().any(|p| dsn.starts_with(p));
        let package_suggestion = if starts(&["amqp://", "amqps://"]) {
            " Run \"composer require symfony/amqp-messenger\" to install AMQP transport."
        } else if starts(&["amp-sqlite://", "amp-mysql://", "amp-postgres://"]) {
            " Run \"composer require symfony/amp-sql-messenger\" to install AMPHP SQL transport."
        } else if starts(&["doctrine://"]) {
            " Run \"composer require symfony/doctrine-messenger\" to install Doctrine transport."
        } else if starts(&["redis://", "rediss://"]) {
            " Run \"composer require symfony/redis-messenger\" to install Redis transport."
        } else if starts(&["valkey://", "valkeys://"]) {
            " Run \"composer require symfony/redis-messenger\" to install Valkey transport."
        } else if starts(&["sqs://"]) || is_sqs_url(dsn) {
            " Run \"composer require symfony/amazon-sqs-messenger\" to install Amazon SQS transport."
        } else if starts(&["beanstalkd://"]) {
            " Run \"composer require symfony/beanstalkd-messenger\" to install Beanstalkd transport."
        } else if starts(&["mongodb://", "mongodb+srv://"]) {
            " Run \"composer require symfony/mongodb-messenger\" to install MongoDB transport."
        } else {
            ""
        };

        Err(MessengerException::new(
            ExceptionClass::InvalidArgument,
            format!("No transport supports the given Messenger DSN.{package_suggestion}"),
        )
        .into())
    }

    fn supports(&self, dsn: &str, options: &PhpArray) -> bool {
        self.factories.iter().any(|f| f.supports(dsn, options))
    }
}

/// `preg_match('#^https://sqs\.[\w\-]+\.amazonaws\.com/.+#', $dsn)`.
fn is_sqs_url(dsn: &str) -> bool {
    let Some(rest) = dsn.strip_prefix("https://sqs.") else {
        return false;
    };
    let region = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
        .count();
    region > 0
        && rest[region..]
            .strip_prefix(".amazonaws.com/")
            .is_some_and(|tail| tail.bytes().next().is_some_and(|b| b != b'\n'))
}
