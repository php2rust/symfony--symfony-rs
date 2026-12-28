//! `StoreFactory::createStore()`: a store for a `LockFactory`, a Redis
//! connection object or a Redis DSN.
//!
//! Upstream: symfony/semaphore Store/StoreFactory.php

use crate::exception::{Exception, Result};
use crate::persisting_store_interface::Store;

/// `StoreFactory`.
#[derive(Clone, Copy, Debug)]
pub struct StoreFactory;

/// What `createStore()` takes: a connection object or a DSN.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Connection<'a> {
    /// A symfony/lock `LockFactory` (feature `lock`).
    #[cfg(feature = "lock")]
    LockFactory(symfony_lock::LockFactory),
    /// `\Redis`, `\RedisArray`, `\RedisCluster` or a
    /// `\Predis\ClientInterface` (feature `redis`).
    #[cfg(feature = "redis")]
    Redis(symfony_cache::redis_trait::RedisConnection),
    /// A DSN.
    Dsn(&'a str),
}

impl StoreFactory {
    /// `StoreFactory::createStore($connection)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a DSN no store supports (it never
    /// names the DSN), or what symfony/cache's `createConnection()`
    /// throws for a Redis DSN.
    #[cfg_attr(
        not(any(feature = "lock", feature = "redis")),
        expect(
            clippy::needless_pass_by_value,
            reason = "the connection objects of the features are moved into their stores"
        )
    )]
    pub fn create_store(connection: Connection<'_>) -> Result<Store> {
        match connection {
            #[cfg(feature = "lock")]
            Connection::LockFactory(factory) => Ok(std::sync::Arc::new(
                crate::store::lock_store::LockStore::new(factory),
            )),
            #[cfg(feature = "redis")]
            Connection::Redis(redis) => Ok(std::sync::Arc::new(
                crate::store::redis_store::RedisStore::new(redis),
            )),
            Connection::Dsn(dsn) => Self::create_store_for_dsn(dsn),
        }
    }

    fn create_store_for_dsn(dsn: &str) -> Result<Store> {
        let redis = ["redis:", "rediss:", "valkey:", "valkeys:"]
            .iter()
            .any(|scheme| dsn.starts_with(scheme));
        if redis {
            #[cfg(feature = "redis")]
            {
                let mut options = php2rs_compatibility_tools::value::PhpArray::new();
                options.insert("lazy", php2rs_compatibility_tools::value::Value::Bool(true));
                let connection = symfony_cache::redis_trait::create_connection(dsn, &options)
                    .map_err(|e| {
                        let thrown = symfony_cache::marshaller::PhpException::of(&*e);
                        Exception::new(
                            crate::exception::ExceptionClass::Other {
                                class: thrown.map_or("Exception", |t| t.class).to_owned().into(),
                                parents: vec![
                                    "InvalidArgumentException".into(),
                                    "LogicException".into(),
                                    "Exception".into(),
                                    "Throwable".into(),
                                ],
                            },
                            thrown.map_or_else(|| e.to_string(), |t| t.message.clone()),
                        )
                    })?;
                return Ok(std::sync::Arc::new(
                    crate::store::redis_store::RedisStore::new(connection),
                ));
            }
            #[cfg(not(feature = "redis"))]
            return Err(Exception::invalid_argument(
                "Unsupported Redis DSN. Try running \"composer require symfony/cache\".",
            ));
        }
        Err(Exception::invalid_argument(
            "No semaphore store supports the given DSN.",
        ))
    }
}
