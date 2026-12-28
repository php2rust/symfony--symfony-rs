//! Port of Symfony\Component\Messenger\Bridge\Redis\Transport\RedisTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redis-messenger Transport/RedisTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_messenger::exception::Result;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{Transport, TransportFactoryInterface};

use super::connection::Connection;
use super::redis_transport::RedisTransport;

/// Creates the Redis transport of `redis:`, `rediss:`, `valkey:` and
/// `valkeys:` DSNs.
#[derive(Debug, Default)]
pub struct RedisTransportFactory;

impl RedisTransportFactory {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisTransportFactory";

    /// `new RedisTransportFactory()`.
    pub const fn new() -> Self {
        Self
    }
}

impl TransportFactoryInterface for RedisTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        let mut options = options.clone();
        options.remove(&Key::from("transport_name"));

        Ok(Arc::new(RedisTransport::new(
            Arc::new(Connection::from_dsn(dsn, &options, None)?),
            Some(serializer),
        )))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("redis:")
            || dsn.starts_with("rediss:")
            || dsn.starts_with("valkey:")
            || dsn.starts_with("valkeys:")
    }
}
