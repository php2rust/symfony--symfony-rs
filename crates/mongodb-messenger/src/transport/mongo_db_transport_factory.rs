//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Transport\MongoDbTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Transport/MongoDbTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_clock::PsrClockInterface;
use symfony_messenger::exception::Result;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::connection::Connection;
use super::mongo_db_transport::MongoDbTransport;

/// Creates the transports of `mongodb://` and `mongodb+srv://` DSNs.
#[derive(Debug, Clone, Default)]
pub struct MongoDbTransportFactory {
    clock: Option<Arc<dyn PsrClockInterface>>,
}

impl MongoDbTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\MongoDbTransportFactory";

    /// `new MongoDbTransportFactory($clock)`.
    #[must_use]
    pub const fn new(clock: Option<Arc<dyn PsrClockInterface>>) -> Self {
        Self { clock }
    }

    /// The connection of the transport of a DSN.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN or an option that is not
    /// valid.
    pub fn create_connection(&self, dsn: &str, options: &PhpArray) -> Result<Connection> {
        let mut options = options.clone();
        options.remove(&Key::from("transport_name"));

        Connection::from_dsn(dsn, &options, None, self.clock.clone())
    }
}

impl TransportFactoryInterface for MongoDbTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        Ok(Arc::new(MongoDbTransport::new(
            Arc::new(self.create_connection(dsn, options)?),
            serializer,
        )))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("mongodb://") || dsn.starts_with("mongodb+srv://")
    }
}
