//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_messenger::exception::Result;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::beanstalkd_transport::BeanstalkdTransport;
use super::connection::Connection;

/// Makes the Beanstalkd transport for `beanstalkd://` DSNs.
#[derive(Debug, Default, Clone, Copy)]
pub struct BeanstalkdTransportFactory;

impl BeanstalkdTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransportFactory";

    /// `new BeanstalkdTransportFactory()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl TransportFactoryInterface for BeanstalkdTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        let mut options = options.clone();
        options.remove(&Key::from("transport_name"));

        Ok(Arc::new(BeanstalkdTransport::new(
            Arc::new(Connection::from_dsn(dsn, &options)?),
            Some(serializer),
        )))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("beanstalkd://")
    }
}
