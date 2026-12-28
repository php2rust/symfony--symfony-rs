//! `StoreFactory::createStore()` for DSN strings.
//!
//! The stores of this port are made from their DSNs (`flock`,
//! `flock://<dir>`, `flock+remove`, `flock+remove://<dir>`, `semaphore`, `in-memory`, `null`; with the `redis`
//! feature `redis:`/`rediss:`/`valkey:`/`valkeys:`; with the `memcached`
//! feature `memcached:`; with the `pdo` feature
//! the PDO DSNs, `pgsql+advisory:` and `mysql+advisory:`; with the `doctrine-dbal` feature the
//! Doctrine URLs, `pgsql+advisory://` and `mysql+advisory://`; with the `zookeeper` feature `zookeeper://`; with the `mongodb` feature `mongodb` URIs), or from a connection object
//! ([`StoreFactory::create_store_for`]). The DSNs of the other stores
//! (`DynamoDB`, and of a feature that is
//! off) are recognised, but their stores are not here: they throw a
//! `LogicException` that names the store class, never the DSN.
//!
//! Upstream: symfony/lock Store/StoreFactory.php

use std::sync::Arc;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::lock::Store;
use crate::store::flock_store::FlockStore;
use crate::store::in_memory_store::InMemoryStore;
use crate::store::null_store::NullStore;
use crate::store::semaphore_store::SemaphoreStore;

/// `StoreFactory`.
#[derive(Clone, Copy, Debug)]
pub struct StoreFactory;

/// A connection object that `createStore()` takes.
#[cfg(any(
    feature = "redis",
    feature = "memcached",
    feature = "pdo",
    feature = "doctrine-dbal",
    feature = "mongodb",
    feature = "zookeeper"
))]
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Connection {
    /// `\Redis`, `\RedisArray`, `\RedisCluster` or a `\Predis\ClientInterface`.
    #[cfg(feature = "redis")]
    Redis(symfony_cache::redis_trait::RedisConnection),
    /// A `\Memcached`.
    #[cfg(feature = "memcached")]
    Memcached(Arc<dyn crate::store::memcached_store::MemcachedInterface>),
    /// A `\PDO`.
    #[cfg(feature = "pdo")]
    Pdo(Arc<dyn crate::pdo::PdoInterface>),
    /// A `Doctrine\DBAL\Connection`.
    #[cfg(feature = "doctrine-dbal")]
    Dbal(Arc<php2rust_doctrine_dbal::Connection>),
    /// A `MongoDB\Collection`.
    #[cfg(feature = "mongodb")]
    MongoDbCollection(Arc<dyn crate::store::mongo_db_store::CollectionInterface>),
    /// A `\Zookeeper`.
    #[cfg(feature = "zookeeper")]
    Zookeeper(Arc<crate::zookeeper::Zookeeper>),
}

const NAMESPACE: &str = "Symfony\\Component\\Lock\\Store\\";

impl StoreFactory {
    /// `StoreFactory::createStore($connection)` for a connection object.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of a `\PDO` whose error mode is not
    /// `ERRMODE_EXCEPTION`.
    #[cfg(any(
        feature = "redis",
        feature = "memcached",
        feature = "pdo",
        feature = "doctrine-dbal",
        feature = "mongodb",
        feature = "zookeeper"
    ))]
    #[cfg_attr(
        not(any(
            feature = "redis",
            feature = "memcached",
            feature = "pdo",
            feature = "doctrine-dbal",
            feature = "mongodb"
        )),
        expect(
            clippy::unnecessary_wraps,
            reason = "the stores of the other features can fail"
        )
    )]
    pub fn create_store_for(connection: Connection) -> Result<Store> {
        match connection {
            #[cfg(feature = "redis")]
            Connection::Redis(redis) => Ok(Arc::new(
                crate::store::redis_store::RedisStore::with_connection(redis)?,
            )),
            #[cfg(feature = "memcached")]
            Connection::Memcached(memcached) => Ok(Arc::new(
                crate::store::memcached_store::MemcachedStore::with_memcached(memcached)?,
            )),
            #[cfg(feature = "pdo")]
            Connection::Pdo(pdo) => Ok(Arc::new(crate::store::pdo_store::PdoStore::new(
                crate::store::pdo_store::PdoConnOrDsn::Pdo(pdo),
                crate::store::pdo_store::PdoStoreOptions::default(),
                0.01,
                300,
            )?)),
            #[cfg(feature = "doctrine-dbal")]
            Connection::Dbal(conn) => Ok(Arc::new(
                crate::store::doctrine_dbal_store::DoctrineDbalStore::with_connection(
                    crate::store::doctrine_dbal_store::DbalConnOrUrl::Connection(conn),
                )?,
            )),
            #[cfg(feature = "mongodb")]
            Connection::MongoDbCollection(collection) => {
                use crate::store::mongo_db_store::{Mongo, MongoDbStore, MongoDbStoreOptions};
                Ok(Arc::new(MongoDbStore::with_options(
                    Mongo::Collection(collection),
                    MongoDbStoreOptions::default(),
                )?))
            }
            #[cfg(feature = "zookeeper")]
            Connection::Zookeeper(zookeeper) => Ok(Arc::new(
                crate::store::zookeeper_store::ZookeeperStore::new(zookeeper),
            )),
        }
    }

    /// `StoreFactory::createStore($connection, true)`: advisory locks
    /// (PostgreSQL or MySQL) instead of the table of a `\PDO` or DBAL
    /// connection; the other connections as [`Self::create_store_for`].
    ///
    /// The database session holds advisory locks, not a table: a
    /// reconnection, a close or the server's idle timeout releases every
    /// lock, and nothing detects it. Prefer a connection only for locks.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a driver or platform without
    /// advisory locks, DBAL's exceptions, and those of
    /// [`Self::create_store_for`].
    #[cfg(any(
        feature = "redis",
        feature = "memcached",
        feature = "pdo",
        feature = "doctrine-dbal",
        feature = "mongodb",
        feature = "zookeeper"
    ))]
    pub fn create_advisory_store_for(connection: Connection) -> Result<Store> {
        match connection {
            #[cfg(feature = "pdo")]
            Connection::Pdo(pdo) => {
                use crate::store::mysql_store::{MysqlConnOrDsn, MysqlStore, MysqlStoreOptions};
                use crate::store::postgre_sql_store::{
                    PostgreSqlConnOrDsn, PostgreSqlStore, PostgreSqlStoreOptions,
                };
                match pdo.driver_name().as_str() {
                    "pgsql" => Ok(Arc::new(PostgreSqlStore::new(
                        PostgreSqlConnOrDsn::Pdo(pdo),
                        PostgreSqlStoreOptions::default(),
                    )?)),
                    "mysql" => Ok(Arc::new(MysqlStore::new(
                        MysqlConnOrDsn::Pdo(pdo),
                        MysqlStoreOptions::default(),
                    )?)),
                    driver => Err(Exception::invalid_argument(format!(
                        "The \"{driver}\" PDO driver does not support advisory locks."
                    ))),
                }
            }
            #[cfg(feature = "doctrine-dbal")]
            Connection::Dbal(conn) => {
                use crate::store::doctrine_dbal_mysql_store::DoctrineDbalMysqlStore;
                use crate::store::doctrine_dbal_postgre_sql_store::DoctrineDbalPostgreSqlStore;
                use crate::store::doctrine_dbal_store::{DbalConnOrUrl, Platform, run};
                let (platform, class) = {
                    let platform = run(conn.get_database_platform())?;
                    (Platform::of(platform), platform.class().to_owned())
                };
                match platform {
                    Platform::PostgreSql => Ok(Arc::new(DoctrineDbalPostgreSqlStore::new(
                        DbalConnOrUrl::Connection(conn),
                    )?)),
                    Platform::MySql => Ok(Arc::new(DoctrineDbalMysqlStore::new(
                        DbalConnOrUrl::Connection(conn),
                    )?)),
                    _ => Err(Exception::invalid_argument(format!(
                        "The \"{class}\" platform does not support advisory locks."
                    ))),
                }
            }
            #[cfg(any(
                feature = "redis",
                feature = "memcached",
                feature = "mongodb",
                feature = "zookeeper"
            ))]
            connection => Self::create_store_for(connection),
        }
    }

    /// `StoreFactory::createStore($connection)` for a DSN string.
    pub fn create_store(connection: &str) -> Result<Store> {
        let starts = |prefixes: &[&str]| prefixes.iter().any(|p| connection.starts_with(p));
        if connection == "flock" {
            return Ok(Arc::new(FlockStore::new(None)?));
        }
        if let Some(dir) = connection.strip_prefix("flock://") {
            return Ok(Arc::new(FlockStore::new(Some(dir))?));
        }
        if connection == "flock+remove" {
            return Ok(Arc::new(
                FlockStore::new(None)?.with_remove_on_release(true),
            ));
        }
        if let Some(dir) = connection.strip_prefix("flock+remove://") {
            return Ok(Arc::new(
                FlockStore::new(Some(dir))?.with_remove_on_release(true),
            ));
        }
        if connection == "semaphore" {
            return Err(semaphore(""));
        }
        if let Some(project_id) = connection.strip_prefix("semaphore://") {
            let project_id =
                php2rs_compatibility_tools::value::url::rawurldecode(project_id.as_bytes());
            return Err(semaphore(&String::from_utf8_lossy(&project_id)));
        }
        if starts(&["dynamodb://"]) {
            return Err(Exception::new(
                ExceptionClass::logic(),
                "Class \"Symfony\\Component\\Lock\\Bridge\\DynamoDb\\Store\\DynamoDbStore\" is missing. Try running \"composer require symfony/amazon-dynamo-db-lock\" to install the lock store package.",
            ));
        }
        if starts(&["redis:", "rediss:", "valkey:", "valkeys:"]) {
            redis_store(connection)
        } else if starts(&["memcached:"]) {
            memcached_store(connection)
        } else if starts(&["mongodb"]) {
            mongo_db_store(connection)
        } else if starts(&[
            "mssql://",
            "mysql://",
            "mysql2://",
            "oci8://",
            "pdo_oci://",
            "pgsql://",
            "postgres://",
            "postgresql://",
            "sqlite://",
            "sqlite3://",
        ]) {
            doctrine_dbal_store(connection)
        } else if starts(&["mysql:", "oci:", "pgsql:", "sqlsrv:", "sqlite:"]) {
            pdo_store(connection)
        } else if starts(&[
            "pgsql+advisory://",
            "postgres+advisory://",
            "postgresql+advisory://",
        ]) {
            doctrine_dbal_postgre_sql_store(connection)
        } else if starts(&["pgsql+advisory:"]) {
            postgre_sql_store(connection)
        } else if starts(&["mysql+advisory://", "mysql2+advisory://"]) {
            doctrine_dbal_mysql_store(connection)
        } else if starts(&["mysql+advisory:"]) {
            mysql_store(connection)
        } else if starts(&["zookeeper://"]) {
            zookeeper_store(connection)
        } else if connection == "in-memory" {
            Ok(Arc::new(InMemoryStore::new()))
        } else if connection == "null" {
            Ok(Arc::new(NullStore::new()))
        } else {
            Err(Exception::invalid_argument(
                "No lock store supports the given DSN.",
            ))
        }
    }
}

/// `new RedisStore(AbstractAdapter::createConnection($connection, ['lazy'
/// => true]))`.
#[cfg(not(feature = "redis"))]
fn redis_store(_dsn: &str) -> Result<Store> {
    Err(unported("RedisStore"))
}

/// `new RedisStore(AbstractAdapter::createConnection($connection, ['lazy'
/// => true]))`.
#[cfg(feature = "redis")]
fn redis_store(dsn: &str) -> Result<Store> {
    let mut options = php2rs_compatibility_tools::value::PhpArray::new();
    options.insert(
        php2rs_compatibility_tools::value::Key::from("lazy"),
        php2rs_compatibility_tools::value::Value::Bool(true),
    );
    let redis = symfony_cache::redis_trait::create_connection(dsn, &options)
        .map_err(|e| crate::store::redis_store::thrown(&e))?;
    StoreFactory::create_store_for(Connection::Redis(redis))
}

/// The `LogicException` of a store that is not here.
#[cfg(not(all(
    feature = "redis",
    feature = "memcached",
    feature = "pdo",
    feature = "doctrine-dbal",
    feature = "mongodb",
    feature = "zookeeper"
)))]
fn unported(store: &str) -> Exception {
    Exception::new(
        ExceptionClass::logic(),
        format!("The \"{NAMESPACE}{store}\" lock store is not ported."),
    )
}

/// `new MemcachedStore(AbstractAdapter::createConnection($connection,
/// ['lazy' => true]))`.
fn memcached_store(dsn: &str) -> Result<Store> {
    #[cfg(feature = "memcached")]
    {
        let mut options = php2rs_compatibility_tools::value::PhpArray::new();
        options.insert(
            php2rs_compatibility_tools::value::Key::from("lazy"),
            php2rs_compatibility_tools::value::Value::Bool(true),
        );
        let memcached = symfony_cache::memcached_adapter::create_connection(
            &php2rs_compatibility_tools::value::Value::from(dsn),
            &options,
        )
        .map_err(|e| {
            let (class, message) = match symfony_cache::marshaller::PhpException::of(&*e) {
                Some(php) => (php.class.to_owned(), php.message.clone()),
                None => ("Exception".to_owned(), e.to_string()),
            };
            Exception::new(
                ExceptionClass::Other {
                    class: class.into(),
                    parents: vec!["Exception".into(), "Throwable".into()],
                },
                message,
            )
        })?;
        Ok(Arc::new(
            crate::store::memcached_store::MemcachedStore::with_memcached(Arc::new(memcached))?,
        ))
    }
    #[cfg(not(feature = "memcached"))]
    {
        let _ = dsn;
        Err(unported("MemcachedStore"))
    }
}

/// `new MongoDbStore($connection)`.
fn mongo_db_store(uri: &str) -> Result<Store> {
    #[cfg(feature = "mongodb")]
    {
        use crate::store::mongo_db_store::{Mongo, MongoDbStore, MongoDbStoreOptions};
        Ok(Arc::new(MongoDbStore::with_options(
            Mongo::Uri(uri.to_owned()),
            MongoDbStoreOptions::default(),
        )?))
    }
    #[cfg(not(feature = "mongodb"))]
    {
        let _ = uri;
        Err(unported("MongoDbStore"))
    }
}

/// `new ZookeeperStore(ZookeeperStore::createConnection($connection))`.
fn zookeeper_store(dsn: &str) -> Result<Store> {
    #[cfg(feature = "zookeeper")]
    {
        use crate::store::zookeeper_store::ZookeeperStore;
        Ok(Arc::new(ZookeeperStore::new(Arc::new(
            ZookeeperStore::create_connection(dsn)?,
        ))))
    }
    #[cfg(not(feature = "zookeeper"))]
    {
        let _ = dsn;
        Err(unported("ZookeeperStore"))
    }
}

/// `new DoctrineDbalStore($connection)`.
fn doctrine_dbal_store(url: &str) -> Result<Store> {
    #[cfg(feature = "doctrine-dbal")]
    {
        use crate::store::doctrine_dbal_store::{DbalConnOrUrl, DoctrineDbalStore};
        Ok(Arc::new(DoctrineDbalStore::with_connection(
            DbalConnOrUrl::Url(url.to_owned()),
        )?))
    }
    #[cfg(not(feature = "doctrine-dbal"))]
    {
        let _ = url;
        Err(unported("DoctrineDbalStore"))
    }
}

/// `new PdoStore($connection)`.
fn pdo_store(dsn: &str) -> Result<Store> {
    #[cfg(feature = "pdo")]
    {
        Ok(Arc::new(crate::store::pdo_store::PdoStore::with_dsn(dsn)?))
    }
    #[cfg(not(feature = "pdo"))]
    {
        let _ = dsn;
        Err(unported("PdoStore"))
    }
}

/// `new DoctrineDbalPostgreSqlStore($connection)`.
fn doctrine_dbal_postgre_sql_store(url: &str) -> Result<Store> {
    #[cfg(feature = "doctrine-dbal")]
    {
        use crate::store::doctrine_dbal_postgre_sql_store::DoctrineDbalPostgreSqlStore;
        use crate::store::doctrine_dbal_store::DbalConnOrUrl;
        Ok(Arc::new(DoctrineDbalPostgreSqlStore::new(
            DbalConnOrUrl::Url(url.to_owned()),
        )?))
    }
    #[cfg(not(feature = "doctrine-dbal"))]
    {
        let _ = url;
        Err(unported("DoctrineDbalPostgreSqlStore"))
    }
}

/// `new PostgreSqlStore(preg_replace('/^([^:+]+)\+advisory/', '$1',
/// $connection))`.
fn postgre_sql_store(dsn: &str) -> Result<Store> {
    #[cfg(feature = "pdo")]
    {
        let dsn = format!(
            "pgsql{}",
            dsn.strip_prefix("pgsql+advisory").unwrap_or_default()
        );
        Ok(Arc::new(
            crate::store::postgre_sql_store::PostgreSqlStore::with_dsn(&dsn, None, None)?,
        ))
    }
    #[cfg(not(feature = "pdo"))]
    {
        let _ = dsn;
        Err(unported("PostgreSqlStore"))
    }
}

/// `new DoctrineDbalMysqlStore($connection)`.
fn doctrine_dbal_mysql_store(url: &str) -> Result<Store> {
    #[cfg(feature = "doctrine-dbal")]
    {
        use crate::store::doctrine_dbal_mysql_store::DoctrineDbalMysqlStore;
        use crate::store::doctrine_dbal_store::DbalConnOrUrl;
        Ok(Arc::new(DoctrineDbalMysqlStore::new(DbalConnOrUrl::Url(
            url.to_owned(),
        ))?))
    }
    #[cfg(not(feature = "doctrine-dbal"))]
    {
        let _ = url;
        Err(unported("DoctrineDbalMysqlStore"))
    }
}

/// `new MysqlStore(preg_replace('/^([^:+]+)\+advisory/', '$1',
/// $connection))`.
fn mysql_store(dsn: &str) -> Result<Store> {
    #[cfg(feature = "pdo")]
    {
        let dsn = format!(
            "mysql{}",
            dsn.strip_prefix("mysql+advisory").unwrap_or_default()
        );
        Ok(Arc::new(crate::store::mysql_store::MysqlStore::with_dsn(
            &dsn, None, None,
        )?))
    }
    #[cfg(not(feature = "pdo"))]
    {
        let _ = dsn;
        Err(unported("MysqlStore"))
    }
}

/// `new SemaphoreStore($projectId)`, which throws without ext-sysvsem.
fn semaphore(project_id: &str) -> Exception {
    match SemaphoreStore::new(project_id) {
        Err(e) => e,
        Ok(_) => Exception::new(
            ExceptionClass::logic(),
            format!("The \"{NAMESPACE}SemaphoreStore\" lock store is not ported."),
        ),
    }
}
