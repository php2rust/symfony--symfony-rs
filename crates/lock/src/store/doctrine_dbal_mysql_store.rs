//! `DoctrineDbalMysqlStore`: locks as MySQL advisory locks of a Doctrine
//! DBAL connection (feature `doctrine-dbal`).
//!
//! As `MysqlStore`, on the Doctrine DBAL port's connection, given or made
//! from a URL (`mysql+advisory://...`).
//!
//! Upstream: symfony/lock Store/DoctrineDbalMysqlStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key as ArrayKey, PhpArray, Value};
use php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory;
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{
    Configuration, Connection, DriverManager, ParameterType, ParameterTypes, WrapperParameterType,
};

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::persisting_store_interface::{BlockingStoreInterface, PersistingStoreInterface};
use crate::store::connection_registry::{ConnectionRegistry, finish, mysql_lock_result};
use crate::store::doctrine_dbal_store::{
    DbalConnOrUrl, Platform, dbal_exception, ensure_connected_to_primary, run,
};
use crate::store::in_memory_store::InMemoryStore;

/// `DoctrineDbalMysqlStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\DoctrineDbalMysqlStore";

/// `getInternalStore()`'s registry.
static REGISTRY: ConnectionRegistry<Connection> = ConnectionRegistry::new();

/// `DoctrineDbalMysqlStore`.
#[derive(Debug)]
pub struct DoctrineDbalMysqlStore {
    conn: Arc<Connection>,
    /// Whether the store made the connection, from a URL.
    owns_connection: bool,
}

/// `['key' => $this->getHashedKey($key)]`.
fn key_params(key: &Key) -> PhpArray {
    let mut params = PhpArray::new();
    params.insert(
        "key",
        Value::from(crate::php::sha256_hex(key.to_string().as_bytes())),
    );
    params
}

/// `filterDsn($dsn)`: checks the driver and removes the scheme's
/// extension (`mysql+advisory://server/` to `mysql://server/`).
fn filter_dsn(dsn: &str) -> Result<String> {
    if !dsn.contains("://") {
        return Err(Exception::invalid_argument(
            "DSN is invalid for Doctrine DBAL.",
        ));
    }

    let (scheme, rest) = dsn.split_once(':').unwrap_or((dsn, ""));
    let driver = match scheme.find('+') {
        Some(position) if position > 0 => &scheme[..position],
        _ => scheme,
    };
    if !["mysql", "mysql2"].contains(&driver) {
        return Err(Exception::invalid_argument(format!(
            "The adapter \"{CLASS}\" does not support the \"{driver}\" driver."
        )));
    }

    Ok(format!("{driver}:{rest}"))
}

impl DoctrineDbalMysqlStore {
    /// `new DoctrineDbalMysqlStore($connOrUrl)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a connection whose platform is not
    /// MySQL or MariaDB or a URL of another driver, and DBAL's exceptions.
    pub fn new(conn_or_url: DbalConnOrUrl) -> Result<Self> {
        let owns_connection = matches!(conn_or_url, DbalConnOrUrl::Url(_));
        let conn = match conn_or_url {
            DbalConnOrUrl::Connection(conn) => {
                let platform = run(conn.get_database_platform())?;
                if Platform::of(platform) != Platform::MySql {
                    return Err(Exception::invalid_argument(format!(
                        "The adapter \"{CLASS}\" does not support the \"{}\" platform.",
                        platform.class()
                    )));
                }
                conn
            }
            DbalConnOrUrl::Url(url) => {
                let params = DsnParser::new([
                    ("db2", "ibm_db2"),
                    ("mssql", "pdo_sqlsrv"),
                    ("mysql", "pdo_mysql"),
                    ("mysql2", "pdo_mysql"),
                    ("postgres", "pdo_pgsql"),
                    ("postgresql", "pdo_pgsql"),
                    ("pgsql", "pdo_pgsql"),
                    ("sqlite", "pdo_sqlite"),
                    ("sqlite3", "pdo_sqlite"),
                ])
                .parse(filter_dsn(&url)?.as_bytes())
                .map_err(|e| dbal_exception(&e))?;

                let mut config = Configuration::new();
                config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));

                Arc::new(
                    DriverManager::get_connection(params, Some(config))
                        .map_err(|e| dbal_exception(&e))?,
                )
            }
        };
        Ok(Self {
            conn,
            owns_connection,
        })
    }

    /// The connection.
    pub fn connection(&self) -> &Arc<Connection> {
        &self.conn
    }

    /// `getInternalStore()`: the store of the locks of the connection,
    /// shared by the stores of the same connection and freed with it.
    pub fn internal_store(&self) -> Arc<InMemoryStore> {
        REGISTRY.get(&self.conn)
    }

    /// `close()`: closes the connection created from a URL, unless a lock
    /// is acquired on it.
    pub fn close(&self) {
        if self.owns_connection && self.internal_store().is_empty() {
            self.conn.close();
        }
    }

    /// `executeQuery($sql, $params, $types)->fetchOne()`; `None` for PHP's
    /// `false`.
    fn fetch_one(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Option<Value>> {
        ensure_connected_to_primary(&self.conn)?;
        let mut result = run(self.conn.execute_query(sql, params, types))?;
        result.fetch_one().map_err(|e| dbal_exception(&e))
    }

    /// `saveWithTimeout($key, $timeout)`: 0 does not wait.
    fn save_with_timeout(&self, key: &Key, timeout: i64) -> Result<()> {
        // prevent concurrency within the same connection
        let store = self.internal_store();
        store.save(key)?;

        let attempt = || -> Result<bool> {
            let sql =
                "SELECT IF(IS_USED_LOCK(:key) = CONNECTION_ID(), -1, GET_LOCK(:key, :timeout))";
            let mut params = key_params(key);
            params.insert("timeout", Value::Int(timeout));
            let types = std::iter::once((
                ArrayKey::from("timeout"),
                WrapperParameterType::Parameter(ParameterType::Integer),
            ))
            .collect();
            let result = self.fetch_one(sql, &params, &types)?;
            mysql_lock_result(&result.unwrap_or(Value::Bool(false)))?;
            key.mark_unserializable();
            Ok(true)
        };
        finish(attempt(), || store.delete(key)).map(|_| ())
    }
}

impl Drop for DoctrineDbalMysqlStore {
    fn drop(&mut self) {
        REGISTRY.release(&self.conn);
    }
}

impl crate::CloseableStore for DoctrineDbalMysqlStore {
    fn close(&self) -> Result<()> {
        Self::close(self);
        Ok(())
    }
}

impl PersistingStoreInterface for DoctrineDbalMysqlStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        self.save_with_timeout(key, 0)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        // prevent deleting locks owned by another key in the same connection
        if self.exists(key)? {
            ensure_connected_to_primary(&self.conn)?;
            run(self.conn.execute_query(
                "DO RELEASE_LOCK(:key)",
                &key_params(key),
                &ParameterTypes::new(),
            ))?;
        }

        // the internal store is cleared even when the server already dropped the lock,
        // otherwise the resource would stay taken for the rest of the process
        self.internal_store().delete(key)
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        let sql = "SELECT IS_USED_LOCK(:key) = CONNECTION_ID()";
        let result = self.fetch_one(sql, &key_params(key), &ParameterTypes::new())?;
        if result.is_some_and(|result| php2rs_compatibility_tools::value::ops::to_int(&result) == 1)
        {
            return self.internal_store().exists(key);
        }

        Ok(false)
    }

    fn put_off_expiration(&self, key: &Key, _ttl: f64) -> Result<()> {
        // mysql locks forever.
        // check if lock still exists
        if !self.exists(key)? {
            return Err(Exception::conflicted());
        }
        Ok(())
    }

    fn as_blocking(&self) -> Option<&dyn BlockingStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl BlockingStoreInterface for DoctrineDbalMysqlStore {
    fn wait_and_save(&self, key: &Key) -> Result<()> {
        // MySQL turns a negative timeout into this one, MariaDB returns NULL instead of waiting
        self.save_with_timeout(key, 0x7fff_ffff)
    }
}
