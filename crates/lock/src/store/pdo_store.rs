//! `PdoStore`: locks as rows of a table of a PDO database (feature
//! `pdo`).
//!
//! The `\PDO` is a [`PdoInterface`]: the Doctrine DBAL port's `pdo_sqlite`
//! and `pdo_pgsql` connections ([`Pdo`]), made from a DSN on first use, or
//! a connection the caller gives. The SQL is upstream's for every driver.
//!
//! Upstream: symfony/lock Store/PdoStore.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::pdo::{
    ERRMODE_EXCEPTION, Pdo, PdoException, PdoInterface, PdoResult, PdoStatementInterface,
};
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::store::connection_registry::probe;
use crate::store::database_table_trait::{DatabaseTable, TableOptions};
use crate::store::expiring_store_trait::check_not_expired;

/// `PdoStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\PdoStore";

/// `$connOrDsn`: a `\PDO` or a DSN to connect to on first use.
#[derive(Debug, Clone)]
pub enum PdoConnOrDsn {
    /// A `\PDO`.
    Pdo(Arc<dyn PdoInterface>),
    /// A PDO DSN (`sqlite:...`, `pgsql:host=...`).
    Dsn(String),
}

/// The options of `new PdoStore()`.
#[derive(Debug, Clone, Default)]
pub struct PdoStoreOptions {
    /// The table and its columns.
    pub table: TableOptions,
    /// `db_username`, for a DSN.
    pub username: Option<String>,
    /// `db_password`, for a DSN.
    pub password: Option<String>,
}

/// `PdoStore`.
#[derive(Debug)]
pub struct PdoStore {
    table: DatabaseTable,
    dsn: Option<String>,
    conn: Mutex<Option<Arc<dyn PdoInterface>>>,
    /// `$connCheckedAt`.
    conn_checked_at: AtomicI64,
    username: Option<String>,
    password: Option<String>,
}

/// A `PDOException` as it goes through the store.
pub(crate) fn pdo_exception(e: &PdoException) -> Exception {
    Exception::with(
        ExceptionClass::Other {
            class: "PDOException".into(),
            parents: vec![
                "RuntimeException".into(),
                "Exception".into(),
                "Throwable".into(),
            ],
        },
        e.message.clone(),
        0,
        None,
    )
}

/// What ends `updateExpiration()`: the `PDOException` of the database as it
/// is (for its SQLSTATE), or an exception of the store.
enum UpdateFailure {
    Pdo(PdoException),
    Store(Exception),
}

impl From<PdoException> for UpdateFailure {
    fn from(e: PdoException) -> Self {
        Self::Pdo(e)
    }
}

impl From<Exception> for UpdateFailure {
    fn from(e: Exception) -> Self {
        Self::Store(e)
    }
}

impl From<UpdateFailure> for Exception {
    fn from(failure: UpdateFailure) -> Self {
        match failure {
            UpdateFailure::Pdo(e) => pdo_exception(&e),
            UpdateFailure::Store(e) => e,
        }
    }
}

impl PdoStore {
    /// `new PdoStore($connOrDsn, $options, $gcProbability, $initialTtl)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a probability outside [0, 1] or a
    /// `\PDO` whose error mode is not `ERRMODE_EXCEPTION`,
    /// `InvalidTtlException` for a TTL under 1.
    pub fn new(
        conn_or_dsn: PdoConnOrDsn,
        options: PdoStoreOptions,
        gc_probability: f64,
        initial_ttl: i64,
    ) -> Result<Self> {
        let table = DatabaseTable::init(CLASS, options.table, gc_probability, initial_ttl)?;
        let (dsn, conn) = match conn_or_dsn {
            PdoConnOrDsn::Pdo(conn) => {
                if conn.err_mode() != ERRMODE_EXCEPTION {
                    return Err(Exception::invalid_argument(format!(
                        "\"{CLASS}::__construct\" requires PDO error mode attribute be set to throw Exceptions (i.e. $pdo->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION))."
                    )));
                }
                (None, Some(conn))
            }
            PdoConnOrDsn::Dsn(dsn) => (Some(dsn), None),
        };
        Ok(Self {
            table,
            dsn,
            conn: Mutex::new(conn),
            conn_checked_at: AtomicI64::new(0),
            username: options.username,
            password: options.password,
        })
    }

    /// `new PdoStore($dsn)`: the default table, `gcProbability` 0.01 and
    /// locks of 300 seconds.
    ///
    /// # Errors
    ///
    /// None in practice; the signature follows [`Self::new`].
    pub fn with_dsn(dsn: &str) -> Result<Self> {
        Self::new(
            PdoConnOrDsn::Dsn(dsn.to_owned()),
            PdoStoreOptions::default(),
            0.01,
            300,
        )
    }

    /// `getConnection()`: connects on first use.
    fn connection(&self) -> Result<Arc<dyn PdoInterface>> {
        let mut conn = self.lock_conn();
        // The server can end the connection of a long-running process, so check the one that was opened here at most once per second
        if self.dsn.is_some()
            && let Some(own) = conn.as_ref()
        {
            let now = crate::php::time();
            if self.conn_checked_at.load(Ordering::Relaxed) < now {
                self.conn_checked_at.store(now, Ordering::Relaxed);
                let sql = if own.driver_name() == "oci" {
                    "SELECT 1 FROM DUAL"
                } else {
                    "SELECT 1"
                };
                if probe(own.as_ref(), sql).is_err() {
                    *conn = None;
                }
            }
        }

        if let Some(conn) = conn.as_ref() {
            return Ok(Arc::clone(conn));
        }
        let new: Arc<dyn PdoInterface> = Arc::new(
            Pdo::new(
                self.dsn.as_deref().unwrap_or_default(),
                self.username.as_deref(),
                self.password.as_deref(),
            )
            .map_err(|e| pdo_exception(&e))?,
        );
        *conn = Some(Arc::clone(&new));
        self.conn_checked_at
            .store(crate::php::time(), Ordering::Relaxed);
        Ok(new)
    }

    fn lock_conn(&self) -> MutexGuard<'_, Option<Arc<dyn PdoInterface>>> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getDriver()`.
    fn driver(&self) -> Result<String> {
        Ok(self.connection()?.driver_name())
    }

    /// `getExpirationStatement($ttl)`: the SQL expression of the expiration
    /// time of a lock. The value is rounded up where the database stores it
    /// as an integer, so that the lock doesn't expire before its key.
    fn expiration_statement(&self, ttl: f64) -> Result<String> {
        let expiration = format!(
            "{} + {}",
            self.current_timestamp()?,
            crate::php::float_to_string(ttl)
        );
        Ok(match self.driver()?.as_str() {
            "mysql" | "pgsql" | "oci" => format!("CEIL({expiration})"),
            "sqlsrv" => format!("CEILING({expiration})"),
            _ => expiration,
        })
    }

    /// `getCurrentTimestampStatement()`.
    fn current_timestamp(&self) -> Result<String> {
        Ok(match self.driver()?.as_str() {
            // NOW() is in the session time zone, so UNIX_TIMESTAMP(NOW(6)) jumps by an hour when DST ends
            "mysql" => "UNIX_TIMESTAMP() + MICROSECOND(NOW(6)) / 1e6".to_owned(),
            "sqlite" => "(julianday('now') - 2440587.5) * 86400.0".to_owned(),
            // NOW() is the time the transaction started, not the time of the statement
            "pgsql" => "CAST(EXTRACT(epoch FROM statement_timestamp()) AS DOUBLE PRECISION)".to_owned(),
            "oci" => "(TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp)".to_owned(),
            "sqlsrv" => "CAST(DATEDIFF_BIG(ms, '1970-01-01', SYSUTCDATETIME()) AS FLOAT) / 1000.0".to_owned(),
            // (new \DateTimeImmutable())->format('U.u')
            _ => format!("{:.6}", crate::php::microtime()),
        })
    }

    /// `isTableMissing($exception)`.
    fn is_table_missing(&self, e: &PdoException) -> Result<bool> {
        Ok(match self.driver()?.as_str() {
            "pgsql" => e.sql_state.as_deref() == Some("42P01"),
            "sqlite" => e.message.contains("no such table:"),
            "oci" => e.code == 942,
            "sqlsrv" => e.code == 208,
            "mysql" => e.code == 1146,
            _ => false,
        })
    }

    /// Whether a missing table may be created now.
    fn may_create_table(&self, conn: &dyn PdoInterface) -> Result<bool> {
        Ok(!conn.in_transaction() || matches!(self.driver()?.as_str(), "sqlite" | "sqlsrv"))
    }

    /// `prepare()` and bind `:id` and `:token`.
    fn bind(&self, statement: &mut dyn PdoStatementInterface, key: &Key) -> Result<()> {
        statement
            .bind_value(":id", Value::from(DatabaseTable::key_name(key)))
            .map_err(|e| pdo_exception(&e))?;
        statement
            .bind_value(":token", Value::from(self.table.unique_token(key)))
            .map_err(|e| pdo_exception(&e))
    }

    /// `doSave($key)`.
    fn do_save(&self, key: &Key) -> Result<()> {
        let TableOptions {
            table,
            id_col,
            token_col,
            expiration_col,
        } = &self.table.options;
        let sql = format!(
            "INSERT INTO {table} ({id_col}, {token_col}, {expiration_col}) VALUES (:id, :token, {})",
            self.expiration_statement(self.initial_ttl_f64())?
        );
        let conn = self.connection()?;
        // Read first, since a deadlock can end the transaction
        let in_transaction = conn.in_transaction();

        let mut statement = match conn.prepare(&sql) {
            Ok(statement) => statement,
            Err(e) => {
                if self.is_table_missing(&e)? && self.may_create_table(&*conn)? {
                    self.create_missing_table()?;
                }
                conn.prepare(&sql).map_err(|e| pdo_exception(&e))?
            }
        };
        self.bind(&mut *statement, key)?;
        if let Err(e) = statement.execute() {
            if self.is_table_missing(&e)? && self.may_create_table(&*conn)? {
                self.create_missing_table()?;

                if statement.execute().is_err() {
                    self.save_existing(key, in_transaction)?;
                }
            } else {
                // the lock is already acquired. It could be us. Let's try to put off.
                self.save_existing(key, in_transaction)?;
            }
        }
        Ok(())
    }

    /// `saveExisting($key, $inTransaction)`: takes over the existing row
    /// after a failed INSERT.
    fn save_existing(&self, key: &Key, in_transaction: bool) -> Result<()> {
        match self.update_expiration(key, self.initial_ttl_f64(), true) {
            // The deadlock comes from other processes competing for the key. If it rolled back a transaction of the caller, the caller has to know.
            Err(UpdateFailure::Pdo(e))
                if !in_transaction && e.sql_state.as_deref() == Some("40001") =>
            {
                Err(Exception::with(
                    ExceptionClass::LockConflicted,
                    "",
                    0,
                    Some(pdo_exception(&e)),
                ))
            }
            other => other.map_err(Into::into),
        }
    }

    /// `doSavePostgres($key)`: `INSERT ... ON CONFLICT`, which never
    /// aborts a surrounding transaction.
    fn do_save_postgres(&self, key: &Key) -> Result<()> {
        let TableOptions {
            table,
            id_col,
            token_col,
            expiration_col,
        } = &self.table.options;
        let now = self.current_timestamp()?;
        let expiration = self.expiration_statement(self.initial_ttl_f64())?;
        let sql = format!(
            "INSERT INTO {table} ({id_col}, {token_col}, {expiration_col}) VALUES (:id, :token, {expiration}) ON CONFLICT ({id_col}) DO UPDATE SET {token_col} = EXCLUDED.{token_col}, {expiration_col} = EXCLUDED.{expiration_col} WHERE {table}.{token_col} = EXCLUDED.{token_col} OR {table}.{expiration_col} <= {now}"
        );
        let statement = match self.execute_in_savepoint(&sql, key)? {
            Ok(statement) => statement,
            Err(e) => {
                if !self.is_table_missing(&e)? {
                    return Err(pdo_exception(&e));
                }
                // PostgreSQL supports DDL inside a transaction, so we can always create the table.
                self.create_missing_table()?;
                self.execute_in_savepoint(&sql, key)?
                    .map_err(|e| pdo_exception(&e))?
            }
        };

        if statement.row_count() == 0 {
            return Err(Exception::conflicted());
        }
        Ok(())
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP passes the int TTL where a float is expected"
    )]
    fn initial_ttl_f64(&self) -> f64 {
        self.table.initial_ttl as f64
    }

    /// `putOffExpiration($key, $ttl)`.
    fn put_off(&self, key: &Key, ttl: f64) -> Result<()> {
        if ttl < 1.0 {
            return Err(Exception::new(
                ExceptionClass::InvalidTtl,
                format!(
                    "\"{CLASS}::putOffExpiration()\" expects a TTL greater or equals to 1 second. Got \"{}\".",
                    crate::php::float_to_string(ttl)
                ),
            ));
        }
        if !key.has_state(CLASS) {
            return Err(Exception::conflicted());
        }

        self.update_expiration(key, ttl, false).map_err(Into::into)
    }

    /// `updateExpiration($key, $ttl, $acquiring)`.
    fn update_expiration(
        &self,
        key: &Key,
        ttl: f64,
        acquiring: bool,
    ) -> std::result::Result<(), UpdateFailure> {
        key.reduce_lifetime(ttl);

        let TableOptions {
            table,
            id_col,
            token_col,
            expiration_col,
        } = &self.table.options;
        // Refreshing must not take over the expired row of another owner, only a new acquisition can
        let condition = if acquiring {
            format!(" OR {expiration_col} <= {}", self.current_timestamp()?)
        } else {
            String::new()
        };
        let expiration = self.expiration_statement(ttl)?;
        let sql = format!(
            "UPDATE {table} SET {expiration_col} = {expiration}, {token_col} = :token1 WHERE {id_col} = :id AND ({token_col} = :token2{condition})"
        );
        let conn = self.connection()?;
        let mut statement = conn.prepare(&sql)?;
        let token = Value::from(self.table.unique_token(key));
        statement.bind_value(":id", Value::from(DatabaseTable::key_name(key)))?;
        statement.bind_value(":token1", token.clone())?;
        statement.bind_value(":token2", token)?;
        statement.execute()?;

        // If this method is called twice in the same second, the row wouldn't be updated. We have to call exists to know if we are the owner
        if statement.row_count() == 0 && !self.exists(key)? {
            return Err(Exception::conflicted().into());
        }

        Ok(check_not_expired(self, key)?)
    }

    /// `executeInSavepoint($sql, $id, $token)`: runs the statement in a
    /// savepoint when a transaction is active, since a failed statement
    /// aborts the whole transaction on PostgreSQL. The inner result has the
    /// `PDOException` of the statement.
    fn execute_in_savepoint(
        &self,
        sql: &str,
        key: &Key,
    ) -> Result<PdoResult<Box<dyn PdoStatementInterface>>> {
        let conn = self.connection()?;
        let exec = |sql: &str| conn.exec(sql).map_err(|e| pdo_exception(&e));

        let savepoint = conn.in_transaction();
        if savepoint {
            exec("SAVEPOINT lock_save")?;
        }

        let execute = || {
            let mut statement = conn.prepare(sql)?;
            statement.bind_value(":id", Value::from(DatabaseTable::key_name(key)))?;
            statement.bind_value(":token", Value::from(self.table.unique_token(key)))?;
            statement.execute()?;
            Ok(statement)
        };
        let statement = execute();
        if savepoint {
            exec(if statement.is_ok() {
                "RELEASE SAVEPOINT lock_save"
            } else {
                "ROLLBACK TO SAVEPOINT lock_save"
            })?;
        }

        Ok(statement)
    }

    /// `createMissingTable()`: another process may create the table at the
    /// same time.
    fn create_missing_table(&self) -> Result<()> {
        let Err(e) = self.create_table() else {
            return Ok(());
        };
        let conn = self.connection()?;
        if !e.is_a("PDOException") || conn.in_transaction() {
            return Err(e);
        }

        let sql = format!("SELECT 1 FROM {} WHERE 1 = 0", self.table.options.table);
        probe(&*conn, &sql).map_err(|_| e)
    }

    /// `createTable()`: creates the table of the locks.
    ///
    /// # Errors
    ///
    /// The `PDOException` when the table exists, `DomainException` for a
    /// driver upstream has no SQL for.
    pub fn create_table(&self) -> Result<()> {
        let TableOptions {
            table,
            id_col,
            token_col,
            expiration_col,
        } = &self.table.options;
        let sql = match self.driver()?.as_str() {
            "mysql" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR(64) NOT NULL PRIMARY KEY, {token_col} VARCHAR(44) NOT NULL, {expiration_col} INTEGER UNSIGNED NOT NULL) ENGINE = InnoDB"
            ),
            "sqlite" => format!(
                "CREATE TABLE {table} ({id_col} TEXT NOT NULL PRIMARY KEY, {token_col} TEXT NOT NULL, {expiration_col} INTEGER)"
            ),
            "pgsql" | "sqlsrv" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR(64) NOT NULL PRIMARY KEY, {token_col} VARCHAR(64) NOT NULL, {expiration_col} INTEGER)"
            ),
            "oci" => format!(
                "CREATE TABLE {table} ({id_col} VARCHAR2(64) NOT NULL PRIMARY KEY, {token_col} VARCHAR2(64) NOT NULL, {expiration_col} INTEGER)"
            ),
            driver => {
                return Err(Exception::new(
                    ExceptionClass::Other {
                        class: "DomainException".into(),
                        parents: vec![
                            "LogicException".into(),
                            "Exception".into(),
                            "Throwable".into(),
                        ],
                    },
                    format!(
                        "Creating the lock table is currently not implemented for platform \"{driver}\"."
                    ),
                ));
            }
        };
        self.connection()?
            .exec(&sql)
            .map_err(|e| pdo_exception(&e))?;
        Ok(())
    }

    /// `prune()`: deletes the expired locks.
    fn prune(&self) -> Result<()> {
        let TableOptions {
            table,
            expiration_col,
            ..
        } = &self.table.options;
        let sql = format!(
            "DELETE FROM {table} WHERE {expiration_col} <= {}",
            self.current_timestamp()?
        );
        let conn = self.connection()?;
        // Read first, since a failed statement can end the transaction on SQLite
        let in_transaction = conn.in_transaction();

        match conn.exec(&sql) {
            // The key is already committed, unless a transaction is open
            Err(e) if in_transaction => Err(pdo_exception(&e)),
            _ => Ok(()),
        }
    }

    /// `close()`: closes the connection created from a DSN.
    pub fn close(&self) {
        if self.dsn.is_some() {
            *self.lock_conn() = None;
        }
    }

    /// Whether the store has its connection yet (tests).
    pub fn is_connected(&self) -> bool {
        self.lock_conn().is_some()
    }
}

impl crate::CloseableStore for PdoStore {
    fn close(&self) -> Result<()> {
        Self::close(self);
        Ok(())
    }
}

impl PersistingStoreInterface for PdoStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        key.reduce_lifetime(self.initial_ttl_f64());

        if self.driver()? == "pgsql" {
            self.do_save_postgres(key)?;
        } else {
            self.do_save(key)?;
        }

        if self.table.should_prune() {
            self.prune()?;
        }
        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !key.has_state(CLASS) {
            return Ok(());
        }

        let TableOptions {
            table,
            id_col,
            token_col,
            ..
        } = &self.table.options;
        let sql = format!("DELETE FROM {table} WHERE {id_col} = :id AND {token_col} = :token");
        let mut statement = self
            .connection()?
            .prepare(&sql)
            .map_err(|e| pdo_exception(&e))?;
        self.bind(&mut *statement, key)?;
        statement.execute().map_err(|e| pdo_exception(&e))
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let TableOptions {
            table,
            id_col,
            token_col,
            expiration_col,
        } = &self.table.options;
        let sql = format!(
            "SELECT 1 FROM {table} WHERE {id_col} = :id AND {token_col} = :token AND {expiration_col} > {}",
            self.current_timestamp()?
        );
        let mut statement = self
            .connection()?
            .prepare(&sql)
            .map_err(|e| pdo_exception(&e))?;
        self.bind(&mut *statement, key)?;
        statement.execute().map_err(|e| pdo_exception(&e))?;
        Ok(statement
            .fetch_column()
            .map_err(|e| pdo_exception(&e))?
            .is_truthy())
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        self.put_off(key, ttl)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
