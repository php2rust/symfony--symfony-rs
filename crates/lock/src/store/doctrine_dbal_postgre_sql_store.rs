//! `DoctrineDbalPostgreSqlStore`: locks as PostgreSQL advisory locks of a
//! Doctrine DBAL connection (feature `doctrine-dbal`).
//!
//! As `PostgreSqlStore`, with an `InMemoryStore` per connection; the
//! connection is the Doctrine DBAL port's, given or made from a URL
//! (`pgsql+advisory://...`).
//!
//! Upstream: symfony/lock Store/DoctrineDbalPostgreSqlStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory;
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{Configuration, Connection, DriverManager, ParameterTypes};

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::persisting_store_interface::{
    BlockingSharedLockStoreInterface, BlockingStoreInterface, PersistingStoreInterface,
    SharedLockStoreInterface,
};
use crate::store::connection_registry::{
    ConnectionRegistry, finish, greater_than_zero, hashed_key,
};
use crate::store::doctrine_dbal_store::{
    DbalConnOrUrl, Platform, dbal_exception, ensure_connected_to_primary, run,
};
use crate::store::in_memory_store::InMemoryStore;

/// `DoctrineDbalPostgreSqlStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\DoctrineDbalPostgreSqlStore";

/// `getInternalStore()`'s registry.
static REGISTRY: ConnectionRegistry<Connection> = ConnectionRegistry::new();

/// `DoctrineDbalPostgreSqlStore`.
#[derive(Debug)]
pub struct DoctrineDbalPostgreSqlStore {
    conn: Arc<Connection>,
    /// Whether the store made the connection, from a URL.
    owns_connection: bool,
}

/// `['key' => $this->getHashedKey($key)]`.
fn key_params(key: &Key) -> PhpArray {
    let mut params = PhpArray::new();
    params.insert("key", Value::Int(hashed_key(key)));
    params
}

/// `filterDsn($dsn)`: checks the driver and removes the scheme's
/// extension (`pgsql+advisory://server/` to `pgsql://server/`).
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
    if !["pgsql", "postgres", "postgresql"].contains(&driver) {
        return Err(Exception::invalid_argument(format!(
            "The adapter \"{CLASS}\" does not support the \"{driver}\" driver."
        )));
    }

    Ok(format!("{driver}:{rest}"))
}

impl DoctrineDbalPostgreSqlStore {
    /// `new DoctrineDbalPostgreSqlStore($connOrUrl)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a connection whose platform is not
    /// PostgreSQL or a URL of another driver, and DBAL's exceptions.
    pub fn new(conn_or_url: DbalConnOrUrl) -> Result<Self> {
        let owns_connection = matches!(conn_or_url, DbalConnOrUrl::Url(_));
        let conn = match conn_or_url {
            DbalConnOrUrl::Connection(conn) => {
                let platform = run(conn.get_database_platform())?;
                if Platform::of(platform) != Platform::PostgreSql {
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

    /// `executeQuery($sql, ['key' => ...])->fetchOne()`; `None` for
    /// PHP's `false`.
    fn fetch_one(&self, sql: &str, key: &Key) -> Result<Option<Value>> {
        ensure_connected_to_primary(&self.conn)?;
        let mut result =
            run(self
                .conn
                .execute_query(sql, &key_params(key), &ParameterTypes::new()))?;
        result.fetch_one().map_err(|e| dbal_exception(&e))
    }

    /// `executeStatement($sql, ['key' => ...])`.
    fn execute_statement(&self, sql: &str, key: &Key) -> Result<()> {
        run(self
            .conn
            .execute_statement(sql, &key_params(key), &ParameterTypes::new()))?;
        Ok(())
    }

    /// `unlock($key)`.
    fn unlock(&self, key: &Key) -> Result<()> {
        loop {
            let sql = "SELECT pg_advisory_unlock(((classid::bigint << 32) | objid::bigint)) FROM pg_locks WHERE locktype='advisory' AND mode='ExclusiveLock' AND objsubid=1 AND ((classid::bigint << 32) | objid::bigint)=:key AND pid=pg_backend_pid()";
            if self.fetch_one(sql, key)? != Some(Value::Bool(true)) {
                return Ok(());
            }
        }
    }

    /// `unlockShared($key)`.
    fn unlock_shared(&self, key: &Key) -> Result<()> {
        loop {
            let sql = "SELECT pg_advisory_unlock_shared(((classid::bigint << 32) | objid::bigint)) FROM pg_locks WHERE locktype='advisory' AND mode='ShareLock' AND objsubid=1 AND ((classid::bigint << 32) | objid::bigint)=:key AND pid=pg_backend_pid()";
            if self.fetch_one(sql, key)? != Some(Value::Bool(true)) {
                return Ok(());
            }
        }
    }
}

impl Drop for DoctrineDbalPostgreSqlStore {
    fn drop(&mut self) {
        REGISTRY.release(&self.conn);
    }
}

impl crate::CloseableStore for DoctrineDbalPostgreSqlStore {
    fn close(&self) -> Result<()> {
        Self::close(self);
        Ok(())
    }
}

impl PersistingStoreInterface for DoctrineDbalPostgreSqlStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        let store = self.internal_store();
        let is_promotion = store.exists(key)?;
        store.save(key)?;

        let attempt = || -> Result<bool> {
            let sql = "SELECT pg_try_advisory_lock(:key)";
            // Check if lock is acquired
            if self.fetch_one(sql, key)? == Some(Value::Bool(true)) {
                key.mark_unserializable();
                // release sharedLock in case of promotion
                self.unlock_shared(key)?;
                return Ok(true);
            }
            Ok(false)
        };
        let acquired = finish(attempt(), || {
            if is_promotion {
                store.save_read(key)
            } else {
                store.delete(key)
            }
        })?;
        if acquired {
            return Ok(());
        }

        Err(Exception::conflicted())
    }

    fn delete(&self, key: &Key) -> Result<()> {
        // Prevent deleting locks own by an other key in the same connection
        if !self.exists(key)? {
            return Ok(());
        }

        self.unlock(key)?;

        // Prevent deleting Readlocks own by current key AND an other key in the same connection
        let store = self.internal_store();
        match store.save(key) {
            // If lock acquired = there is no other ReadLock
            Ok(()) => self.unlock_shared(key)?,
            // an other key exists in this ReadLock
            Err(e) if e.is_conflicted() => {}
            Err(e) => return Err(e),
        }

        store.delete(key)
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        let sql = "SELECT count(*) FROM pg_locks WHERE locktype='advisory' AND objsubid=1 AND ((classid::bigint << 32) | objid::bigint)=:key AND pid=pg_backend_pid()";
        if self
            .fetch_one(sql, key)?
            .is_some_and(|count| greater_than_zero(&count))
        {
            // connection is locked, check for lock in internal store
            return self.internal_store().exists(key);
        }

        // forget a lock the session lost, for example after a reconnection, so that other keys can acquire it again
        self.internal_store().delete(key)?;

        Ok(false)
    }

    fn put_off_expiration(&self, key: &Key, _ttl: f64) -> Result<()> {
        // postgresql locks forever.
        // check if lock still exists
        if !self.exists(key)? {
            return Err(Exception::conflicted());
        }
        Ok(())
    }

    fn as_blocking(&self) -> Option<&dyn BlockingStoreInterface> {
        Some(self)
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        Some(self)
    }

    fn as_blocking_shared(&self) -> Option<&dyn BlockingSharedLockStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl SharedLockStoreInterface for DoctrineDbalPostgreSqlStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        let store = self.internal_store();
        let is_demotion = store.exists(key)?;
        store.save_read(key)?;

        let attempt = || -> Result<bool> {
            let sql = "SELECT pg_try_advisory_lock_shared(:key)";
            // Check if lock is acquired
            if self.fetch_one(sql, key)? == Some(Value::Bool(true)) {
                key.mark_unserializable();
                // release lock in case of demotion
                self.unlock(key)?;
                return Ok(true);
            }
            Ok(false)
        };
        let acquired = finish(attempt(), || {
            if is_demotion {
                store.save(key)
            } else {
                store.delete(key)
            }
        })?;
        if acquired {
            return Ok(());
        }

        Err(Exception::conflicted())
    }
}

impl BlockingStoreInterface for DoctrineDbalPostgreSqlStore {
    fn wait_and_save(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        // Internal store does not allow blocking mode, because there is no way to acquire one in a single process
        let store = self.internal_store();
        let is_promotion = store.exists(key)?;
        store.save(key)?;

        let sql = "SELECT pg_advisory_lock(:key)";
        finish(self.execute_statement(sql, key).map(|()| true), || {
            if is_promotion {
                store.save_read(key)
            } else {
                store.delete(key)
            }
        })?;

        // release lock in case of promotion
        self.unlock_shared(key)
    }
}

impl BlockingSharedLockStoreInterface for DoctrineDbalPostgreSqlStore {
    fn wait_and_save_read(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        // Internal store does not allow blocking mode, because there is no way to acquire one in a single process
        let store = self.internal_store();
        store.save_read(key)?;

        let sql = "SELECT pg_advisory_lock_shared(:key)";
        finish(self.execute_statement(sql, key).map(|()| true), || {
            store.delete(key)
        })?;

        // release lock in case of demotion
        self.unlock(key)
    }
}
