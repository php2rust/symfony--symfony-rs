//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\DoctrineTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/DoctrineTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_messenger::exception::Result;
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_messenger::transport::{TransportFactoryInterface, TransportInterface};

use super::connection::{Connection, ConnectionInterface, get, string_of, transport};
use super::dbal::{DbalConnection, PlatformKind};
use super::doctrine_transport::DoctrineTransport;
use super::postgre_sql_connection::PostgreSqlConnection;
use crate::event_listener::PostgreSqlNotifyOnIdleListener;

/// `Doctrine\Persistence\ConnectionRegistry::getConnection($name)`.
pub trait ConnectionRegistry: Send + Sync {
    /// `getConnection($name)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when there is no such connection.
    fn get_connection(&self, name: &str) -> Result<Arc<dyn DbalConnection>>;
}

/// The notify-on-idle listener, as the factory calls it (upstream's tests
/// mock it).
pub trait NotifyOnIdleListener: Send + Sync {
    /// `addConnection($transportName, $connection)`.
    fn add_connection(&self, transport_name: &str, connection: Arc<PostgreSqlConnection>);
}

impl NotifyOnIdleListener for PostgreSqlNotifyOnIdleListener {
    fn add_connection(&self, transport_name: &str, connection: Arc<PostgreSqlConnection>) {
        Self::add_connection(self, transport_name, connection);
    }
}

/// Creates the Doctrine transports of `doctrine://` DSNs.
pub struct DoctrineTransportFactory {
    registry: Arc<dyn ConnectionRegistry>,
    notify_on_idle_listener: Option<Arc<dyn NotifyOnIdleListener>>,
}

impl DoctrineTransportFactory {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\DoctrineTransportFactory";

    /// `new DoctrineTransportFactory($registry, $notifyOnIdleListener)`.
    pub fn new(
        registry: Arc<dyn ConnectionRegistry>,
        notify_on_idle_listener: Option<Arc<dyn NotifyOnIdleListener>>,
    ) -> Self {
        Self {
            registry,
            notify_on_idle_listener,
        }
    }

    /// `createTransport($dsn, $options, $serializer)` as the
    /// `DoctrineTransport` it is. Set `use_notify` to false to not use
    /// LISTEN/NOTIFY with PostgreSQL.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the registry has no such connection;
    /// an `InvalidArgumentException` for an invalid DSN or option.
    pub fn create_doctrine_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<DoctrineTransport> {
        let mut options = options.clone();
        let use_notify = options
            .get(&Key::from("use_notify"))
            .filter(|v| !matches!(v, Value::Null))
            .is_none_or(Value::is_truthy);
        let transport_name = options
            .get(&Key::from("transport_name"))
            .filter(|v| !matches!(v, Value::Null))
            .map(string_of);
        options.remove(&Key::from("transport_name"));
        options.remove(&Key::from("use_notify"));
        // Always allow PostgreSQL-specific keys, to be able to transparently fallback to the native driver when LISTEN/NOTIFY isn't available
        let configuration = PostgreSqlConnection::build_configuration(dsn, &options)?;

        let name = get(&configuration, "connection").map_or_else(String::new, string_of);
        let driver_connection = self.registry.get_connection(&name).map_err(|e| {
            if e.is_a("InvalidArgumentException") {
                transport(
                    "Could not find Doctrine connection from Messenger DSN.",
                    Some(e),
                )
            } else {
                e
            }
        })?;

        // The DBAL port's PostgreSQL driver has no notifications: it gets the
        // plain connection, as a driver without LISTEN/NOTIFY would.
        let postgre_sql = use_notify
            && PlatformKind::of(driver_connection.get_database_platform()?.as_ref())
                == PlatformKind::PostgreSql;
        let connection: Arc<dyn ConnectionInterface> = if postgre_sql
            && driver_connection.supports_notify()
        {
            let connection = Arc::new(PostgreSqlConnection::new(configuration, driver_connection));

            if let (Some(transport_name), Some(listener)) =
                (transport_name, &self.notify_on_idle_listener)
            {
                listener.add_connection(&transport_name, Arc::clone(&connection));
            }
            connection
        } else {
            Arc::new(Connection::new(configuration, driver_connection))
        };

        Ok(DoctrineTransport::new(connection, serializer))
    }
}

impl TransportFactoryInterface for DoctrineTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Arc<dyn TransportInterface>> {
        Ok(Arc::new(
            self.create_doctrine_transport(dsn, options, serializer)?,
        ))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("doctrine://")
    }
}
