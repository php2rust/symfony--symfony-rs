//! Port of Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amqp-messenger Transport/AmqpTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_messenger::exception::Result;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::amqp_transport::AmqpTransport;
use super::connection::Connection;

/// Makes the AMQP transport for `amqp://` and `amqps://` DSNs.
#[derive(Debug, Default, Clone, Copy)]
pub struct AmqpTransportFactory;

impl AmqpTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransportFactory";

    /// `new AmqpTransportFactory()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl TransportFactoryInterface for AmqpTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        let mut options = options.clone();
        options.remove(&Key::from("transport_name"));

        Ok(Arc::new(AmqpTransport::new(
            Arc::new(Connection::from_dsn(dsn, &options, None)?),
            Some(serializer),
        )))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("amqp://") || dsn.starts_with("amqps://")
    }
}
