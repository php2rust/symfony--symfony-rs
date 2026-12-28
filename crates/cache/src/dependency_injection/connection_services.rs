//! The static methods of `AbstractAdapter` that a container calls as
//! factories: `createConnection()`, the factory of the connection services
//! that `CachePoolPass` defines for a DSN, and `createAdapter()`, the one of
//! a pool whose adapter is deduced from its DSN.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;

use super::system_cache::{argument, error, int_argument, string_argument, with_static_method};
use crate::adapter::AdapterObject;
use crate::connection::{self, Connection};
use crate::marshaller::{MarshallerInterface, MarshallerObject};

/// A connection of `AbstractAdapter::createConnection()` as a container
/// value (a Redis connection is a `RedisConnectionObject`, a DSN that
/// connects lazily is a string).
#[derive(Debug)]
pub struct ConnectionObject(pub Connection);

impl php2rs_compatibility_tools::value::PhpObject for ConnectionObject {
    fn class(&self) -> &str {
        match &self.0 {
            #[cfg(feature = "redis")]
            Connection::Redis(redis) => redis.class(),
            #[cfg(feature = "memcached")]
            Connection::Memcached(_) => "Memcached",
            #[cfg(feature = "couchbase")]
            Connection::Couchbase(_) => "Couchbase\\Collection",
            #[cfg(feature = "pdo")]
            Connection::Pdo(_) => "PDO",
            #[cfg(feature = "mongodb")]
            Connection::MongoDb(_) => "MongoDB\\Collection",
            Connection::Other(_) => "mixed",
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `?MarshallerInterface $marshaller = null`, the argument `$position`.
pub(super) fn marshaller(
    arguments: &PhpArray,
    position: i64,
) -> Option<Arc<dyn MarshallerInterface>> {
    argument(arguments, position, "marshaller").and_then(|value| {
        value
            .as_object()?
            .downcast_ref::<MarshallerObject>()
            .map(|m| Arc::clone(&m.0))
    })
}

/// `AbstractAdapter::createConnection(string $dsn, array $options = [])`.
fn create_connection(arguments: &PhpArray) -> Result<Value> {
    let dsn = string_argument(arguments, 0, "dsn", b"");
    let options = match argument(arguments, 1, "options") {
        Some(Value::Array(options)) => options,
        _ => PhpArray::new(),
    };
    let connection = connection::create_connection(&String::from_utf8_lossy(&dsn), &options)
        .map_err(|e| error(&e))?;
    Ok(match connection {
        #[cfg(feature = "redis")]
        Connection::Redis(redis) => {
            Value::new_object(super::redis_services::RedisConnectionObject(redis))
        }
        #[cfg(feature = "pdo")]
        Connection::Pdo(crate::pdo_adapter::ConnOrDsn::Dsn(dsn)) => Value::from(dsn),
        connection => Value::new_object(ConnectionObject(connection)),
    })
}

/// The connection a container value is.
fn connection_of(value: Value) -> Connection {
    if let Some(object) = value.as_object() {
        #[cfg(feature = "redis")]
        if let Some(redis) = object.downcast_ref::<super::redis_services::RedisConnectionObject>() {
            return Connection::Redis(redis.0.clone());
        }
        if let Some(connection) = object.downcast_ref::<ConnectionObject>() {
            return connection.0.clone();
        }
    }
    Connection::Other(value)
}

/// `AbstractAdapter::createAdapter(object|string $connection, string
/// $namespace = '', int $defaultLifetime = 0, ?MarshallerInterface
/// $marshaller = null)`.
fn create_adapter(arguments: &PhpArray) -> Result<Value> {
    let pool = connection::create_adapter(
        connection_of(argument(arguments, 0, "connection").unwrap_or_default()),
        &string_argument(arguments, 1, "namespace", b""),
        int_argument(arguments, 2, "defaultLifetime"),
        marshaller(arguments, 3),
    )
    .map_err(|e| error(&e))?;
    Ok(Value::new_object(AdapterObject::new(pool)))
}

/// Gives the static methods to the registry's `AbstractAdapter`, if it has
/// one.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    let Some(adapter) = registry
        .class(crate::abstract_adapter::CLASS)
        .map(|c| (*c).clone())
    else {
        return;
    };
    let adapter = with_static_method(adapter, "createConnection", "mixed", create_connection);
    registry.add_class(with_static_method(
        adapter,
        "createAdapter",
        "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
        create_adapter,
    ));
}
