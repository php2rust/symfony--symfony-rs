//! `createConnection()` and `createAdapter()` of
//! Symfony\Component\Cache\Adapter\AbstractAdapter.php: a connection from a
//! DSN, and the pool for a connection.
//!
//! The adapter of a connection is there when the crate has its feature
//! (`redis`, `memcached`, `couchbase`, `pdo`, `mongodb`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/AbstractAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::Throwable;

use crate::adapter::AdapterInterface;
use crate::exception::Exception;
use crate::marshaller::MarshallerInterface;

/// What [`create_connection`] gives and [`create_adapter`] takes.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Connection {
    /// `\Redis`, `\RedisArray`, `\RedisCluster` or `\Predis\Client`.
    #[cfg(feature = "redis")]
    Redis(crate::redis_trait::RedisConnection),
    /// `\Memcached`.
    #[cfg(feature = "memcached")]
    Memcached(Arc<crate::php_memcached::Memcached>),
    /// `\Couchbase\Collection`.
    #[cfg(feature = "couchbase")]
    Couchbase(crate::php_couchbase::Collection),
    /// `\PDO`, or the DSN itself when it connects lazily.
    #[cfg(feature = "pdo")]
    Pdo(crate::pdo_adapter::ConnOrDsn),
    /// `MongoDB\Collection`.
    #[cfg(feature = "mongodb")]
    MongoDb(Arc<dyn symfony_php_mongodb::CollectionInterface>),
    /// Another value, which no pool takes unless it is the DSN of a PDO
    /// driver.
    Other(Value),
}

/// `preg_match('/^(mysql|oci|pgsql|sqlsrv|sqlite):/', $dsn)`.
fn is_pdo_dsn(dsn: &str) -> bool {
    dsn.split_once(':').is_some_and(|(scheme, _)| {
        matches!(scheme, "mysql" | "oci" | "pgsql" | "sqlsrv" | "sqlite")
    })
}

/// The error for a DSN whose adapter is not in this build.
#[cfg_attr(
    all(
        feature = "redis",
        feature = "memcached",
        feature = "couchbase",
        feature = "pdo",
        feature = "mongodb"
    ),
    expect(dead_code, reason = "every adapter is in this build")
)]
fn not_built(feature: &str) -> Throwable {
    Exception::cache(format!(
        "This DSN needs the feature \"{feature}\" of the crate symfony-cache."
    ))
}

/// `AbstractAdapter::createConnection($dsn, $options)`.
///
/// # Errors
///
/// Upstream's `InvalidArgumentException` for a DSN with another scheme, and
/// what the adapter's `createConnection()` throws.
#[cfg_attr(
    not(any(
        feature = "redis",
        feature = "memcached",
        feature = "couchbase",
        feature = "pdo",
        feature = "mongodb"
    )),
    expect(unused_variables, reason = "no adapter is in this build")
)]
pub fn create_connection(dsn: &str, options: &PhpArray) -> Result<Connection, Throwable> {
    let scheme = dsn.split_once(':').map_or("", |(scheme, _)| scheme);
    match scheme {
        #[cfg(feature = "redis")]
        "redis" | "rediss" | "valkey" | "valkeys" => {
            crate::redis_trait::create_connection(dsn, options).map(Connection::Redis)
        }
        #[cfg(not(feature = "redis"))]
        "redis" | "rediss" | "valkey" | "valkeys" => Err(not_built("redis")),
        #[cfg(feature = "memcached")]
        "memcached" => crate::memcached_adapter::create_connection(&Value::from(dsn), options)
            .map(|client| Connection::Memcached(Arc::new(client))),
        #[cfg(not(feature = "memcached"))]
        "memcached" => Err(not_built("memcached")),
        #[cfg(feature = "couchbase")]
        "couchbase" => {
            crate::couchbase_collection_adapter::create_connection(&Value::from(dsn), options)
                .map(Connection::Couchbase)
        }
        #[cfg(not(feature = "couchbase"))]
        "couchbase" => Err(not_built("couchbase")),
        #[cfg(feature = "pdo")]
        _ if is_pdo_dsn(dsn) => {
            let lazy = options
                .get(&php2rs_compatibility_tools::value::Key::from("lazy"))
                .is_none_or(|lazy| lazy.is_null() || lazy.is_truthy());
            crate::pdo_adapter::create_connection(dsn, lazy).map(Connection::Pdo)
        }
        #[cfg(not(feature = "pdo"))]
        _ if is_pdo_dsn(dsn) => Err(not_built("pdo")),
        #[cfg(feature = "mongodb")]
        "mongodb" | "mongodb+srv" => {
            let option = |name: &str| {
                options
                    .get(&php2rs_compatibility_tools::value::Key::from(name))
                    .and_then(Value::to_php_string)
                    .map(|value| value.to_string_lossy().into_owned())
            };
            let options = crate::mongo_db_adapter::Options {
                database: option("database"),
                collection: option("collection"),
                namespace: option("namespace"),
                write_concern: None,
            };
            crate::mongo_db_adapter::create_connection(dsn, options)
                .map(|collection| Connection::MongoDb(Arc::new(collection)))
        }
        #[cfg(not(feature = "mongodb"))]
        "mongodb" | "mongodb+srv" => Err(not_built("mongodb")),
        _ => Err(Exception::invalid_argument(UNSUPPORTED_DSN)),
    }
}

/// The message for a DSN with another scheme.
pub(crate) const UNSUPPORTED_DSN: &str = "Unsupported DSN: it does not start with \"redis[s]:\", \"valkey[s]:\", \"memcached:\", \"couchbase:\", \"mysql:\", \"oci:\", \"pgsql:\", \"sqlsrv:\", \"sqlite:\" nor \"mongodb[+srv]:\".";

/// `AbstractAdapter::createAdapter($connection, $namespace,
/// $defaultLifetime, $marshaller)`: the pool for a connection.
///
/// # Errors
///
/// Upstream's `InvalidArgumentException` for a value that is not one of the
/// connections, and what the constructor of the pool throws.
#[cfg_attr(
    not(any(
        feature = "redis",
        feature = "memcached",
        feature = "couchbase",
        feature = "pdo",
        feature = "mongodb"
    )),
    expect(
        unused_variables,
        clippy::needless_pass_by_value,
        reason = "no adapter is in this build"
    )
)]
pub fn create_adapter(
    connection: Connection,
    namespace: &[u8],
    default_lifetime: i64,
    marshaller: Option<Arc<dyn MarshallerInterface>>,
) -> Result<Arc<dyn AdapterInterface>, Throwable> {
    let value = match connection {
        #[cfg(feature = "redis")]
        Connection::Redis(redis) => {
            return Ok(Arc::new(crate::redis_adapter::RedisAdapter::create(
                redis,
                namespace,
                default_lifetime,
                marshaller,
            )?));
        }
        #[cfg(feature = "memcached")]
        Connection::Memcached(client) => {
            return Ok(Arc::new(
                crate::memcached_adapter::MemcachedAdapter::create(
                    client,
                    namespace,
                    default_lifetime,
                    marshaller,
                )?,
            ));
        }
        #[cfg(feature = "couchbase")]
        Connection::Couchbase(collection) => {
            return Ok(Arc::new(
                crate::couchbase_collection_adapter::CouchbaseCollectionAdapter::create(
                    collection,
                    namespace,
                    default_lifetime,
                    marshaller,
                )?,
            ));
        }
        #[cfg(feature = "pdo")]
        Connection::Pdo(connection) => {
            return pdo_adapter(connection, namespace, default_lifetime, marshaller);
        }
        #[cfg(feature = "mongodb")]
        Connection::MongoDb(collection) => {
            return Ok(Arc::new(crate::mongo_db_adapter::MongoDbAdapter::create(
                crate::mongo_db_adapter::Mongo::Collection(collection),
                namespace,
                default_lifetime,
                crate::mongo_db_adapter::Options::default(),
                marshaller,
                None,
            )?));
        }
        Connection::Other(value) => value,
    };

    #[cfg(feature = "pdo")]
    if let Some(dsn) = value.as_string().map(|dsn| dsn.to_string_lossy())
        && is_pdo_dsn(&dsn)
    {
        let dsn = crate::pdo_adapter::ConnOrDsn::Dsn(dsn.into_owned());
        return pdo_adapter(dsn, namespace, default_lifetime, marshaller);
    }

    Err(Exception::invalid_argument(format!(
        "Unsupported connection: \"{}\".",
        value.debug_type()
    )))
}

/// `new PdoAdapter($connection, $namespace, $defaultLifetime, [],
/// $marshaller)`.
#[cfg(feature = "pdo")]
fn pdo_adapter(
    connection: crate::pdo_adapter::ConnOrDsn,
    namespace: &[u8],
    default_lifetime: i64,
    marshaller: Option<Arc<dyn MarshallerInterface>>,
) -> Result<Arc<dyn AdapterInterface>, Throwable> {
    Ok(Arc::new(crate::pdo_adapter::PdoAdapter::create(
        connection,
        namespace,
        default_lifetime,
        crate::pdo_adapter::Options::default(),
        marshaller,
    )?))
}
