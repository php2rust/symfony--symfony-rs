//! `PostgreSqlStore`: locks as PostgreSQL advisory locks of a PDO
//! connection (feature `pdo`).
//!
//! An advisory lock belongs to the database session, so the store keeps,
//! per connection, an `InMemoryStore` that stops two keys of the same
//! connection from both taking a lock. The `\PDO` is a [`PdoInterface`]:
//! the crate's [`Pdo`], made from the DSN on first use, or a connection
//! the caller gives.
//!
//! Upstream: symfony/lock Store/PostgreSqlStore.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::pdo::{ERRMODE_EXCEPTION, Pdo, PdoInterface};
use crate::persisting_store_interface::{
    BlockingSharedLockStoreInterface, BlockingStoreInterface, PersistingStoreInterface,
    SharedLockStoreInterface,
};
use crate::store::connection_registry::{
    ConnectionRegistry, finish, greater_than_zero, hashed_key,
};
use crate::store::in_memory_store::InMemoryStore;
use crate::store::pdo_store::pdo_exception;

/// `PostgreSqlStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\PostgreSqlStore";

/// `$connOrDsn`: a `\PDO` or a DSN to connect to on first use.
#[derive(Debug, Clone)]
pub enum PostgreSqlConnOrDsn {
    /// A `\PDO`.
    Pdo(Arc<dyn PdoInterface>),
    /// A PDO DSN (`pgsql:host=...`).
    Dsn(String),
}

/// The options of `new PostgreSqlStore()`.
#[derive(Debug, Clone, Default)]
pub struct PostgreSqlStoreOptions {
    /// `db_username`, for a DSN.
    pub username: Option<String>,
    /// `db_password`, for a DSN.
    pub password: Option<String>,
}

/// `getInternalStore()`'s registry.
static REGISTRY: ConnectionRegistry<dyn PdoInterface> = ConnectionRegistry::new();

/// `PostgreSqlStore`.
#[derive(Debug)]
pub struct PostgreSqlStore {
    dsn: Option<String>,
    conn: Mutex<Option<Arc<dyn PdoInterface>>>,
    username: Option<String>,
    password: Option<String>,
}

/// What the statement of a lock gives: its first column.
type Fetched = Result<Value>;

impl PostgreSqlStore {
    /// `new PostgreSqlStore($connOrDsn, $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a `\PDO` whose error mode is not
    /// `ERRMODE_EXCEPTION` or whose driver is not `pgsql`.
    pub fn new(conn_or_dsn: PostgreSqlConnOrDsn, options: PostgreSqlStoreOptions) -> Result<Self> {
        let (dsn, conn) = match conn_or_dsn {
            PostgreSqlConnOrDsn::Pdo(pdo) => {
                if pdo.err_mode() != ERRMODE_EXCEPTION {
                    return Err(Exception::invalid_argument(format!(
                        "\"{CLASS}::__construct\" requires PDO error mode attribute be set to throw Exceptions (i.e. $pdo->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION))."
                    )));
                }
                check_driver(pdo.as_ref())?;
                (None, Some(pdo))
            }
            PostgreSqlConnOrDsn::Dsn(dsn) => (Some(dsn), None),
        };
        Ok(Self {
            dsn,
            conn: Mutex::new(conn),
            username: options.username,
            password: options.password,
        })
    }

    /// `new PostgreSqlStore($dsn, ['db_username' => ..., 'db_password' =>
    /// ...])`.
    ///
    /// # Errors
    ///
    /// None for a DSN: the connection is made on first use.
    pub fn with_dsn(dsn: &str, username: Option<&str>, password: Option<&str>) -> Result<Self> {
        Self::new(
            PostgreSqlConnOrDsn::Dsn(dsn.to_owned()),
            PostgreSqlStoreOptions {
                username: username.map(str::to_owned),
                password: password.map(str::to_owned),
            },
        )
    }

    fn conn_slot(&self) -> MutexGuard<'_, Option<Arc<dyn PdoInterface>>> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getConnection()`: connects on first use, then checks the driver.
    fn connection(&self) -> Result<Arc<dyn PdoInterface>> {
        let mut slot = self.conn_slot();
        if let Some(conn) = slot.as_ref() {
            return Ok(Arc::clone(conn));
        }
        let dsn = self.dsn.as_deref().unwrap_or_default();
        let pdo: Arc<dyn PdoInterface> = Arc::new(
            Pdo::new(dsn, self.username.as_deref(), self.password.as_deref())
                .map_err(|e| pdo_exception(&e))?,
        );
        *slot = Some(Arc::clone(&pdo));
        drop(slot);
        check_driver(pdo.as_ref())?;
        Ok(pdo)
    }

    /// `getInternalStore()`: the store of the locks of the connection,
    /// shared by the stores of the same connection and freed with it.
    ///
    /// # Errors
    ///
    /// The errors of connecting.
    pub fn internal_store(&self) -> Result<Arc<InMemoryStore>> {
        Ok(REGISTRY.get(&self.connection()?))
    }

    /// `close()`: closes the connection created from a DSN, unless a lock
    /// is acquired on it.
    ///
    /// # Errors
    ///
    /// None in practice: the store is connected when its locks are read.
    pub fn close(&self) -> Result<()> {
        if self.dsn.is_some()
            && self.is_connected()
            && self.internal_store()?.is_empty()
            && let Some(conn) = self.conn_slot().take()
        {
            REGISTRY.release(&conn);
        }
        Ok(())
    }

    /// Whether the store has its connection yet.
    pub fn is_connected(&self) -> bool {
        self.conn_slot().is_some()
    }

    /// Runs `$sql` with `:key` bound to the key's hash and gives
    /// `fetchColumn()` (or `rowCount()` when `row_count` is set, as a
    /// `Value::Int`).
    fn query(&self, sql: &str, key: &Key, row_count: bool) -> Fetched {
        let conn = self.connection()?;
        let mut stmt = conn.prepare(sql).map_err(|e| pdo_exception(&e))?;
        stmt.bind_value(":key", Value::Int(hashed_key(key)))
            .map_err(|e| pdo_exception(&e))?;
        stmt.execute().map_err(|e| pdo_exception(&e))?;
        if row_count {
            return Ok(Value::Int(stmt.row_count()));
        }
        stmt.fetch_column().map_err(|e| pdo_exception(&e))
    }

    /// `unlock($key)`.
    fn unlock(&self, key: &Key) -> Result<()> {
        loop {
            let sql = "SELECT pg_advisory_unlock(objid::bigint) FROM pg_locks WHERE locktype='advisory' AND mode='ExclusiveLock' AND objid=:key AND pid=pg_backend_pid()";
            if self.query(sql, key, true)? == Value::Int(0) {
                return Ok(());
            }
        }
    }

    /// `unlockShared($key)`.
    fn unlock_shared(&self, key: &Key) -> Result<()> {
        loop {
            let sql = "SELECT pg_advisory_unlock_shared(objid::bigint) FROM pg_locks WHERE locktype='advisory' AND mode='ShareLock' AND objid=:key AND pid=pg_backend_pid()";
            if self.query(sql, key, true)? == Value::Int(0) {
                return Ok(());
            }
        }
    }
}

/// `checkDriver()`.
fn check_driver(conn: &dyn PdoInterface) -> Result<()> {
    let driver = conn.driver_name();
    if driver != "pgsql" {
        return Err(Exception::invalid_argument(format!(
            "The adapter \"{CLASS}\" does not support the \"{driver}\" driver."
        )));
    }
    Ok(())
}

impl Drop for PostgreSqlStore {
    fn drop(&mut self) {
        if let Some(conn) = self
            .conn
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            REGISTRY.release(conn);
        }
    }
}

impl crate::CloseableStore for PostgreSqlStore {
    fn close(&self) -> Result<()> {
        Self::close(self)
    }
}

impl PersistingStoreInterface for PostgreSqlStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        let store = self.internal_store()?;
        let is_promotion = store.exists(key)?;
        store.save(key)?;

        let attempt = || -> Result<bool> {
            let sql = "SELECT pg_try_advisory_lock(:key)";
            // Check if lock is acquired
            if self.query(sql, key, false)? == Value::Bool(true) {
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
        let store = self.internal_store()?;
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
        let sql = "SELECT count(*) FROM pg_locks WHERE locktype='advisory' AND objid=:key AND pid=pg_backend_pid()";
        if greater_than_zero(&self.query(sql, key, false)?) {
            // connection is locked, check for lock in internal store
            return self.internal_store()?.exists(key);
        }

        // forget a lock the session lost, for example after pg_advisory_unlock_all(), so that other keys can acquire it again
        self.internal_store()?.delete(key)?;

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

impl SharedLockStoreInterface for PostgreSqlStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        let store = self.internal_store()?;
        let is_demotion = store.exists(key)?;
        store.save_read(key)?;

        let attempt = || -> Result<bool> {
            let sql = "SELECT pg_try_advisory_lock_shared(:key)";
            // Check if lock is acquired
            if self.query(sql, key, false)? == Value::Bool(true) {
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

impl BlockingStoreInterface for PostgreSqlStore {
    fn wait_and_save(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        // Internal store does not allow blocking mode, because there is no way to acquire one in a single process
        let store = self.internal_store()?;
        let is_promotion = store.exists(key)?;
        store.save(key)?;

        let sql = "SELECT pg_advisory_lock(:key)";
        finish(self.query(sql, key, false).map(|_| true), || {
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

impl BlockingSharedLockStoreInterface for PostgreSqlStore {
    fn wait_and_save_read(&self, key: &Key) -> Result<()> {
        // prevent concurrency within the same connection
        // Internal store does not allow blocking mode, because there is no way to acquire one in a single process
        let store = self.internal_store()?;
        store.save_read(key)?;

        let sql = "SELECT pg_advisory_lock_shared(:key)";
        finish(self.query(sql, key, false).map(|_| true), || {
            store.delete(key)
        })?;

        // release lock in case of demotion
        self.unlock(key)
    }
}
