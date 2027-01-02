//! `MysqlStore`: locks as MySQL advisory locks of a PDO connection
//! (feature `pdo`).
//!
//! It requires MySQL 5.7.5 or MariaDB 10.0.2, the versions that let a
//! session hold several named locks at once. There are no shared locks:
//! `Lock::acquire_read()` gives an exclusive lock. An advisory lock belongs
//! to the database session, so the connection should be only for locks: a
//! reconnection releases every lock. A store that made its connection from
//! a DSN checks it at most once per second, and the call that finds it lost
//! gives the `\PDOException`.
//!
//! Upstream: symfony/lock Store/MysqlStore.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::pdo::{ERRMODE_EXCEPTION, Pdo, PdoInterface};
use crate::persisting_store_interface::{BlockingStoreInterface, PersistingStoreInterface};
use crate::store::connection_registry::{ConnectionRegistry, finish, mysql_lock_result, probe};
use crate::store::in_memory_store::InMemoryStore;
use crate::store::pdo_store::pdo_exception;

/// `MysqlStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\MysqlStore";

/// `$connOrDsn`: a `\PDO` or a DSN to connect to on first use.
#[derive(Debug, Clone)]
pub enum MysqlConnOrDsn {
    /// A `\PDO`.
    Pdo(Arc<dyn PdoInterface>),
    /// A PDO DSN (`mysql:host=...`).
    Dsn(String),
}

/// The options of `new MysqlStore()`.
#[derive(Debug, Clone, Default)]
pub struct MysqlStoreOptions {
    /// `db_username`, for a DSN.
    pub username: Option<String>,
    /// `db_password`, for a DSN.
    pub password: Option<String>,
}

/// `getInternalStore()`'s registry.
static REGISTRY: ConnectionRegistry<dyn PdoInterface> = ConnectionRegistry::new();

/// `MysqlStore`.
#[derive(Debug)]
pub struct MysqlStore {
    dsn: Option<String>,
    conn: Mutex<Option<Arc<dyn PdoInterface>>>,
    /// `$connCheckedAt`.
    conn_checked_at: AtomicI64,
    username: Option<String>,
    password: Option<String>,
}

impl MysqlStore {
    /// `new MysqlStore($connOrDsn, $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a `\PDO` whose driver is not `mysql`
    /// or whose error mode is not `ERRMODE_EXCEPTION`.
    pub fn new(conn_or_dsn: MysqlConnOrDsn, options: MysqlStoreOptions) -> Result<Self> {
        let (dsn, conn) = match conn_or_dsn {
            MysqlConnOrDsn::Pdo(pdo) => {
                assert_mysql_driver(pdo.as_ref())?;
                if pdo.err_mode() != ERRMODE_EXCEPTION {
                    return Err(Exception::invalid_argument(format!(
                        "\"{CLASS}::__construct\" requires PDO error mode attribute be set to throw Exceptions (i.e. $pdo->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION))."
                    )));
                }
                (None, Some(pdo))
            }
            MysqlConnOrDsn::Dsn(dsn) => (Some(dsn), None),
        };
        Ok(Self {
            dsn,
            conn: Mutex::new(conn),
            conn_checked_at: AtomicI64::new(0),
            username: options.username,
            password: options.password,
        })
    }

    /// `new MysqlStore($dsn, ['db_username' => ..., 'db_password' =>
    /// ...])`.
    ///
    /// # Errors
    ///
    /// None for a DSN: the connection is made on first use.
    pub fn with_dsn(dsn: &str, username: Option<&str>, password: Option<&str>) -> Result<Self> {
        Self::new(
            MysqlConnOrDsn::Dsn(dsn.to_owned()),
            MysqlStoreOptions {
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
        // The server can end the connection of a long-running process, so check the one that was opened here at most once per second
        if self.dsn.is_some()
            && let Some(conn) = slot.as_ref()
        {
            let now = crate::php::time();
            if self.conn_checked_at.load(Ordering::Relaxed) < now {
                self.conn_checked_at.store(now, Ordering::Relaxed);
                if let Err(e) = probe(conn.as_ref(), "SELECT 1") {
                    if let Some(conn) = slot.take() {
                        REGISTRY.release(&conn);
                    }

                    // The locks held by this process are lost too, so the caller has to know
                    return Err(pdo_exception(&e));
                }
            }
        }

        if let Some(conn) = slot.as_ref() {
            return Ok(Arc::clone(conn));
        }
        let dsn = self.dsn.as_deref().unwrap_or_default();
        let pdo: Arc<dyn PdoInterface> = Arc::new(
            Pdo::new(dsn, self.username.as_deref(), self.password.as_deref())
                .map_err(|e| pdo_exception(&e))?,
        );
        *slot = Some(Arc::clone(&pdo));
        self.conn_checked_at
            .store(crate::php::time(), Ordering::Relaxed);
        drop(slot);
        assert_mysql_driver(pdo.as_ref())?;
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
            && let mut slot = self.conn_slot()
            && slot
                .as_ref()
                .is_some_and(|conn| REGISTRY.get(conn).is_empty())
            && let Some(conn) = slot.take()
        {
            REGISTRY.release(&conn);
        }
        Ok(())
    }

    /// Whether the store has its connection yet.
    pub fn is_connected(&self) -> bool {
        self.conn_slot().is_some()
    }

    /// Prepares `$sql`, binds `values` and gives `fetchColumn()` when
    /// `fetch` is set.
    fn query(&self, sql: &str, values: &[(&str, Value)], fetch: bool) -> Result<Value> {
        let conn = self.connection()?;
        let mut stmt = conn.prepare(sql).map_err(|e| pdo_exception(&e))?;
        for (name, value) in values {
            stmt.bind_value(name, value.clone())
                .map_err(|e| pdo_exception(&e))?;
        }
        stmt.execute().map_err(|e| pdo_exception(&e))?;
        if !fetch {
            return Ok(Value::Null);
        }
        stmt.fetch_column().map_err(|e| pdo_exception(&e))
    }

    /// `saveWithTimeout($key, $timeout)`: 0 does not wait.
    fn save_with_timeout(&self, key: &Key, timeout: i64) -> Result<()> {
        let store = self.internal_store()?;
        store.save(key)?;

        let attempt = || -> Result<bool> {
            // the lock name is bound twice because native prepared statements reject a repeated placeholder
            let sql =
                "SELECT IF(IS_USED_LOCK(:name1) = CONNECTION_ID(), -1, GET_LOCK(:name2, :timeout))";
            let name = Value::from(hashed_key(key));
            let result = self.query(
                sql,
                &[
                    (":name1", name.clone()),
                    (":name2", name),
                    (":timeout", Value::Int(timeout)),
                ],
                true,
            )?;
            mysql_lock_result(&result)?;
            key.mark_unserializable();
            Ok(true)
        };
        finish(attempt(), || store.delete(key)).map(|_| ())
    }
}

/// `getHashedKey($key)`: MySQL limits a lock name to 64 characters, and
/// MariaDB compares the names without their case.
fn hashed_key(key: &Key) -> String {
    crate::php::sha256_hex(key.to_string().as_bytes())
}

/// `assertMysqlDriver()`.
fn assert_mysql_driver(conn: &dyn PdoInterface) -> Result<()> {
    let driver = conn.driver_name();
    if driver != "mysql" {
        return Err(Exception::invalid_argument(format!(
            "The adapter \"{CLASS}\" does not support the \"{driver}\" driver."
        )));
    }
    Ok(())
}

impl Drop for MysqlStore {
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

impl crate::CloseableStore for MysqlStore {
    fn close(&self) -> Result<()> {
        Self::close(self)
    }
}

impl PersistingStoreInterface for MysqlStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        self.save_with_timeout(key, 0)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        // prevent deleting locks owned by another key in the same connection
        if self.exists(key)? {
            self.query(
                "DO RELEASE_LOCK(:name)",
                &[(":name", Value::from(hashed_key(key)))],
                false,
            )?;
        }

        // the internal store is cleared even when the server already dropped the lock,
        // otherwise the resource would stay taken for the rest of the process
        self.internal_store()?.delete(key)
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        let result = self.query(
            "SELECT IS_USED_LOCK(:name) = CONNECTION_ID()",
            &[(":name", Value::from(hashed_key(key)))],
            true,
        )?;
        if php2rs_compatibility_tools::value::ops::to_int(&result) == 1 {
            return self.internal_store()?.exists(key);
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

impl BlockingStoreInterface for MysqlStore {
    fn wait_and_save(&self, key: &Key) -> Result<()> {
        // MySQL turns a negative timeout into this one, MariaDB returns NULL instead of waiting
        self.save_with_timeout(key, 0x7fff_ffff)
    }
}
