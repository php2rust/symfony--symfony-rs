//! `DoctrineDbalStore`: locks as rows of a table of a Doctrine DBAL
//! connection (feature `doctrine-dbal`).
//!
//! The connection is the Doctrine DBAL port's (`php2rust-doctrine-dbal`),
//! whose calls finish when they are first polled, so the store stays
//! synchronous. A DSN goes through DBAL's `DsnParser` and
//! `DriverManager`, as upstream's does. Errors of the database are DBAL's
//! exceptions, with their class and message.
//!
//! Upstream: symfony/lock Store/DoctrineDbalStore.php

use std::future::Future;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key as PhpKey, PhpArray, Value};
use php2rust_doctrine_dbal::connections::PrimaryReadReplicaConnection;
use php2rust_doctrine_dbal::driver::poll_now;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{
    Column, DefaultSchemaManagerFactory, PrimaryKeyConstraint, Schema, Table,
};
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{
    Configuration, Connection, DriverManager, ParameterType, ParameterTypes, WrapperParameterType,
};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::store::database_table_trait::{DatabaseTable, TableOptions};
use crate::store::expiring_store_trait::check_not_expired;

/// `DoctrineDbalStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\DoctrineDbalStore";

/// `TableNotFoundException::class`.
const TABLE_NOT_FOUND: &str = "Doctrine\\DBAL\\Exception\\TableNotFoundException";

/// `ConnectionLost::class`.
const CONNECTION_LOST: &str = "Doctrine\\DBAL\\Exception\\ConnectionLost";

/// `DeadlockException::class`.
const DEADLOCK: &str = "Doctrine\\DBAL\\Exception\\DeadlockException";

type DbalResult<T> = std::result::Result<T, php2rust_doctrine_dbal::Exception>;

/// Runs a call of the DBAL port, which finishes when it is first polled,
/// and gives its own exception.
fn now<T>(future: impl Future<Output = DbalResult<T>>) -> DbalResult<T> {
    poll_now(future).unwrap_or_else(|| {
        Err(php2rust_doctrine_dbal::Exception::new(
            DBAL_EXCEPTION,
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
        ))
    })
}

/// `Doctrine\DBAL\Exception`.
const DBAL_EXCEPTION: &str = "Doctrine\\DBAL\\Exception";

/// Runs a call of the DBAL port, which finishes when it is first polled.
pub(crate) fn poll<F: Future>(future: F) -> Result<F::Output> {
    match poll_now(future) {
        Some(output) => Ok(output),
        None => Err(dbal_exception(&php2rust_doctrine_dbal::Exception::new(
            "Doctrine\\DBAL\\Exception",
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
        ))),
    }
}

/// A DBAL exception as it goes through the store: its class and message.
pub(crate) fn dbal_exception(e: &php2rust_doctrine_dbal::Exception) -> Exception {
    let class = e.class();
    let mut parents: Vec<std::borrow::Cow<'static, str>> =
        php2rust_doctrine_dbal::exception::ancestors(class)
            .into_iter()
            .map(Into::into)
            .collect();
    parents.extend(["Exception".into(), "Throwable".into()]);
    Exception::new(
        ExceptionClass::Other {
            class: class.into(),
            parents,
        },
        e.message().to_string_lossy().into_owned(),
    )
}

/// `$conn->ensureConnectedToPrimary()` of a
/// `PrimaryReadReplicaConnection`: an advisory lock is only known to the
/// server that holds it; with replicas, each process could get the lock on
/// another one.
pub(crate) fn ensure_connected_to_primary(conn: &Connection) -> Result<()> {
    if conn.instance_of(PrimaryReadReplicaConnection::CLASS) {
        run(conn.ensure_connected_to_primary())?;
    }
    Ok(())
}

/// Runs a DBAL call and converts its exception.
pub(crate) fn run<T, F>(future: F) -> Result<T>
where
    F: Future<Output = std::result::Result<T, php2rust_doctrine_dbal::Exception>>,
{
    poll(future)?.map_err(|e| dbal_exception(&e))
}

/// The platforms whose SQL differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Platform {
    MySql,
    Sqlite,
    PostgreSql,
    Oracle,
    SqlServer,
    Other,
}

impl Platform {
    /// `$platform instanceof ...` for the platform's class.
    pub(crate) fn of(platform: &dyn AbstractPlatform) -> Self {
        let class = platform.class();
        let short = class.rsplit('\\').next().unwrap_or_default();
        if short.starts_with("MySQL")
            || short.starts_with("MariaDB")
            || short.starts_with("AbstractMySQL")
        {
            Self::MySql
        } else if short.starts_with("SQLite") {
            Self::Sqlite
        } else if short.starts_with("PostgreSQL") {
            Self::PostgreSql
        } else if short.starts_with("Oracle") {
            Self::Oracle
        } else if short.starts_with("SQLServer") {
            Self::SqlServer
        } else {
            Self::Other
        }
    }
}

/// `$connOrUrl`: a DBAL connection or a Doctrine URL.
#[derive(Debug, Clone)]
pub enum DbalConnOrUrl {
    /// A `Doctrine\DBAL\Connection`.
    Connection(Arc<Connection>),
    /// A Doctrine URL (`sqlite:///...`, `pgsql://...`).
    Url(String),
}

/// `DoctrineDbalStore`.
#[derive(Debug)]
pub struct DoctrineDbalStore {
    table: DatabaseTable,
    conn: Arc<Connection>,
    /// Whether the store made the connection, from a URL.
    owns_connection: bool,
}

fn types(types: &[ParameterType]) -> ParameterTypes {
    types
        .iter()
        .zip(0_i64..)
        .map(|(t, i)| (PhpKey::Int(i), WrapperParameterType::Parameter(*t)))
        .collect()
}

fn list(values: impl IntoIterator<Item = Value>) -> PhpArray {
    PhpArray::list(values.into_iter().collect::<Vec<Value>>())
}

impl DoctrineDbalStore {
    /// `new DoctrineDbalStore($connOrUrl, $options, $gcProbability,
    /// $initialTtl)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a probability outside [0, 1],
    /// `InvalidTtlException` for a TTL under 1, and DBAL's exception for a
    /// URL it cannot parse.
    pub fn new(
        conn_or_url: DbalConnOrUrl,
        options: TableOptions,
        gc_probability: f64,
        initial_ttl: i64,
    ) -> Result<Self> {
        let table = DatabaseTable::init(CLASS, options, gc_probability, initial_ttl)?;
        let owns_connection = matches!(conn_or_url, DbalConnOrUrl::Url(_));
        let conn = match conn_or_url {
            DbalConnOrUrl::Connection(conn) => conn,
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
                .parse(url.as_bytes())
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
            table,
            conn,
            owns_connection,
        })
    }

    /// `new DoctrineDbalStore($connOrUrl)`: the default table,
    /// `gcProbability` 0.01 and locks of 300 seconds.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_connection(conn_or_url: DbalConnOrUrl) -> Result<Self> {
        Self::new(conn_or_url, TableOptions::default(), 0.01, 300)
    }

    /// The connection.
    pub fn connection(&self) -> &Arc<Connection> {
        &self.conn
    }

    /// `close()`: closes the connection created from a URL.
    pub fn close(&self) {
        if self.owns_connection {
            self.conn.close();
        }
    }

    fn platform(&self) -> Result<Platform> {
        Ok(Platform::of(run(self.conn.get_database_platform())?))
    }

    /// `getCurrentTimestampStatement()`.
    fn current_timestamp(&self) -> Result<String> {
        Ok(match self.platform()? {
            // NOW() is in the session time zone, so UNIX_TIMESTAMP(NOW(6)) jumps by an hour when DST ends
            Platform::MySql => "UNIX_TIMESTAMP() + MICROSECOND(NOW(6)) / 1e6".to_owned(),
            Platform::Sqlite => "(julianday('now') - 2440587.5) * 86400.0".to_owned(),
            // NOW() is the time the transaction started, not the time of the statement
            Platform::PostgreSql => "CAST(EXTRACT(epoch FROM statement_timestamp()) AS DOUBLE PRECISION)".to_owned(),
            Platform::Oracle => "(TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp)".to_owned(),
            Platform::SqlServer => "CAST(DATEDIFF_BIG(ms, '1970-01-01', SYSUTCDATETIME()) AS FLOAT) / 1000.0".to_owned(),
            // (new \DateTimeImmutable())->format('U.u')
            Platform::Other => format!("{:.6}", crate::php::microtime()),
        })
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
        Ok(match self.platform()? {
            Platform::MySql | Platform::PostgreSql | Platform::Oracle => {
                format!("CEIL({expiration})")
            }
            Platform::SqlServer => format!("CEILING({expiration})"),
            Platform::Sqlite | Platform::Other => expiration,
        })
    }

    /// `platformSupportsTableCreationInTransaction()`.
    fn platform_supports_table_creation_in_transaction(&self) -> Result<bool> {
        Ok(matches!(
            self.platform()?,
            Platform::PostgreSql | Platform::Sqlite | Platform::SqlServer
        ))
    }

    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> DbalResult<i64> {
        now(self.conn.execute_statement(sql, params, types))
    }

    /// `retryOnLostConnection($statement)`: runs the statement again when
    /// the server ended the connection, e.g. while a worker was idle: DBAL
    /// closes it, so the second run opens a new one.
    fn retry_on_lost_connection<T>(&self, statement: impl Fn() -> DbalResult<T>) -> DbalResult<T> {
        let in_transaction = self.conn.is_transaction_active();

        match statement() {
            // The transaction of the caller is lost too, so the caller has to know
            Err(e) if e.is_instance_of(CONNECTION_LOST) && !in_transaction => {}
            result => return result,
        }

        // A new connection would read from a replica
        if self.conn.instance_of(PrimaryReadReplicaConnection::CLASS) {
            now(self.conn.ensure_connected_to_primary())?;
        }

        statement()
    }

    /// `executeInSavepoint($sql, $params, $types)`: runs the statement in a
    /// savepoint when a transaction is active, since a failed statement
    /// aborts the whole transaction on PostgreSQL.
    fn execute_in_savepoint(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> DbalResult<i64> {
        if !self.conn.is_transaction_active() {
            return self.execute_statement(sql, params, types);
        }

        now(self.conn.create_savepoint("lock_save"))?;

        let rows = match self.execute_statement(sql, params, types) {
            Ok(rows) => rows,
            Err(e) => {
                now(self.conn.rollback_savepoint("lock_save"))?;

                return Err(e);
            }
        };

        now(self.conn.release_savepoint("lock_save"))?;

        Ok(rows)
    }

    /// The parameters of the INSERT: the key name and token.
    fn insert_params(&self, key: &Key) -> (PhpArray, ParameterTypes) {
        (
            list([
                Value::from(DatabaseTable::key_name(key)),
                Value::from(self.table.unique_token(key)),
            ]),
            types(&[ParameterType::String, ParameterType::String]),
        )
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP passes the int TTL where a float is expected"
    )]
    fn initial_ttl_f64(&self) -> f64 {
        self.table.initial_ttl as f64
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
            "INSERT INTO {table} ({id_col}, {token_col}, {expiration_col}) VALUES (?, ?, {})",
            self.expiration_statement(self.initial_ttl_f64())?
        );
        // Read first, since a deadlock can end the transaction
        let in_transaction = self.conn.is_transaction_active();
        let (params, param_types) = self.insert_params(key);
        match self.retry_on_lost_connection(|| self.execute_statement(&sql, &params, &param_types))
        {
            Ok(_) => {}
            Err(e) if e.is_instance_of(CONNECTION_LOST) => return Err(dbal_exception(&e)),
            Err(e) if e.is_instance_of(TABLE_NOT_FOUND) => {
                if !self.conn.is_transaction_active()
                    || self.platform_supports_table_creation_in_transaction()?
                {
                    self.create_missing_table()?;
                }
                match self.execute_statement(&sql, &params, &param_types) {
                    Ok(_) => {}
                    Err(e) if e.is_instance_of(DBAL_EXCEPTION) => {
                        self.save_existing(key, in_transaction)?;
                    }
                    Err(e) => return Err(dbal_exception(&e)),
                }
            }
            Err(e) if e.is_instance_of(DBAL_EXCEPTION) => {
                // the lock is already acquired. It could be us. Let's try to put off.
                self.save_existing(key, in_transaction)?;
            }
            Err(e) => return Err(dbal_exception(&e)),
        }
        Ok(())
    }

    /// `saveExisting($key, $inTransaction)`: takes over the existing row
    /// after a failed INSERT.
    fn save_existing(&self, key: &Key, in_transaction: bool) -> Result<()> {
        self.update_expiration(key, self.initial_ttl_f64(), true)
            .map_err(|e| {
                // The deadlock comes from other processes competing for the key. If it rolled back a transaction of the caller, the caller has to know.
                if in_transaction || !e.is_a(DEADLOCK) {
                    e
                } else {
                    Exception::with(ExceptionClass::LockConflicted, "", 0, Some(e))
                }
            })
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
            "INSERT INTO {table} ({id_col}, {token_col}, {expiration_col}) VALUES (?, ?, {expiration}) ON CONFLICT ({id_col}) DO UPDATE SET {token_col} = EXCLUDED.{token_col}, {expiration_col} = EXCLUDED.{expiration_col} WHERE {table}.{token_col} = EXCLUDED.{token_col} OR {table}.{expiration_col} <= {now}"
        );
        let (params, param_types) = self.insert_params(key);
        let execute = || self.execute_in_savepoint(&sql, &params, &param_types);
        let rows = match self.retry_on_lost_connection(execute) {
            Ok(rows) => rows,
            Err(e) if e.is_instance_of(TABLE_NOT_FOUND) => {
                // PostgreSQL supports DDL inside a transaction, so we can always create the table.
                self.create_missing_table()?;
                execute().map_err(|e| dbal_exception(&e))?
            }
            Err(e) => return Err(dbal_exception(&e)),
        };
        if rows == 0 {
            return Err(Exception::conflicted());
        }
        Ok(())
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

        self.update_expiration(key, ttl, false)
    }

    /// `updateExpiration($key, $ttl, $acquiring)`.
    fn update_expiration(&self, key: &Key, ttl: f64, acquiring: bool) -> Result<()> {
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
            "UPDATE {table} SET {expiration_col} = {expiration}, {token_col} = ? WHERE {id_col} = ? AND ({token_col} = ?{condition})"
        );
        let token = Value::from(self.table.unique_token(key));
        let params = list([
            token.clone(),
            Value::from(DatabaseTable::key_name(key)),
            token,
        ]);
        let param_types = types(&[
            ParameterType::String,
            ParameterType::String,
            ParameterType::String,
        ]);
        let row_count = self
            .retry_on_lost_connection(|| {
                now(self.conn.execute_query(&sql, &params, &param_types))?.row_count()
            })
            .map_err(|e| dbal_exception(&e))?;

        // If this method is called twice in the same second, the row wouldn't be updated. We have to call exists to know if we are the owner
        if row_count == 0 && !self.exists(key)? {
            return Err(Exception::conflicted());
        }

        check_not_expired(self, key)
    }

    /// `createMissingTable()`: another process may create the table at the
    /// same time.
    fn create_missing_table(&self) -> Result<()> {
        let Err(e) = self.create_table() else {
            return Ok(());
        };
        if !e.is_a(DBAL_EXCEPTION) || self.conn.is_transaction_active() {
            return Err(e);
        }

        let sql = format!("SELECT 1 FROM {} WHERE 1 = 0", self.table.options.table);
        match now(self
            .conn
            .execute_query(&sql, &PhpArray::new(), &ParameterTypes::new()))
        {
            Ok(_) => Ok(()),
            Err(_) => Err(e),
        }
    }

    /// `createTable()`: creates the table of the locks.
    ///
    /// # Errors
    ///
    /// DBAL's exception when the table exists.
    pub fn create_table(&self) -> Result<()> {
        let schema = self.configure_schema(
            Schema::new(Vec::new(), Vec::new(), None, &[]).map_err(|e| dbal_exception(&e))?,
            |_| true,
        )?;
        let platform = run(self.conn.get_database_platform())?;
        for sql in schema.to_sql(platform).map_err(|e| dbal_exception(&e))? {
            self.execute_statement(&sql, &PhpArray::new(), &ParameterTypes::new())
                .map_err(|e| dbal_exception(&e))?;
        }
        Ok(())
    }

    /// `configureSchema($schema, $isSameDatabase)`: adds the table to the
    /// schema unless it has it or `is_same_database` (called with
    /// `$this->conn->executeStatement(...)`) says it is another database.
    ///
    /// # Errors
    ///
    /// DBAL's exception of building the table.
    pub fn configure_schema(
        &self,
        schema: Schema,
        is_same_database: impl FnOnce(&dyn Fn(&str) -> Result<i64>) -> bool,
    ) -> Result<Schema> {
        if schema.has_table(&self.table.options.table) {
            return Ok(schema);
        }
        let execute = |sql: &str| {
            self.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
                .map_err(|e| dbal_exception(&e))
        };
        if !is_same_database(&execute) {
            return Ok(schema);
        }
        schema
            .edit()
            .add_table(self.build_schema_table()?)
            .create()
            .map_err(|e| dbal_exception(&e))
    }

    /// `buildSchemaTable()`.
    fn build_schema_table(&self) -> Result<Table> {
        let TableOptions {
            table,
            id_col,
            token_col,
            expiration_col,
        } = &self.table.options;
        let build = || {
            Table::editor()
                .set_unquoted_name(table, None)
                .add_column(
                    Column::editor()
                        .set_unquoted_name(id_col)
                        .set_type_name("string")
                        .set_length(Some(64))
                        .create()?,
                )
                .add_column(
                    Column::editor()
                        .set_unquoted_name(token_col)
                        .set_type_name("string")
                        .set_length(Some(44))
                        .create()?,
                )
                .add_column(
                    Column::editor()
                        .set_unquoted_name(expiration_col)
                        .set_type_name("integer")
                        .set_unsigned(true)
                        .create()?,
                )
                .add_primary_key_constraint(PrimaryKeyConstraint::new(
                    None,
                    vec![UnqualifiedName::unquoted(id_col)?],
                    true,
                )?)
                .create()
        };
        build().map_err(|e| dbal_exception(&e))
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
        // Read first, since DBAL forgets the transaction when the connection is lost
        let in_transaction = self.conn.is_transaction_active();

        match self.execute_statement(&sql, &PhpArray::new(), &ParameterTypes::new()) {
            // The key is already committed, unless a transaction is open
            Err(e) if in_transaction || !e.is_instance_of(DBAL_EXCEPTION) => {
                Err(dbal_exception(&e))
            }
            _ => Ok(()),
        }
    }
}

impl crate::CloseableStore for DoctrineDbalStore {
    fn close(&self) -> Result<()> {
        Self::close(self);
        Ok(())
    }
}

impl PersistingStoreInterface for DoctrineDbalStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        key.reduce_lifetime(self.initial_ttl_f64());

        if self.platform()? == Platform::PostgreSql {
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
            id_col, token_col, ..
        } = &self.table.options;
        let mut criteria = PhpArray::new();
        criteria.insert(
            PhpKey::from(id_col.as_str()),
            Value::from(DatabaseTable::key_name(key)),
        );
        criteria.insert(
            PhpKey::from(token_col.as_str()),
            Value::from(self.table.unique_token(key)),
        );
        self.retry_on_lost_connection(|| {
            now(self
                .conn
                .delete(&self.table.options.table, &criteria, &ParameterTypes::new()))
        })
        .map_err(|e| dbal_exception(&e))?;
        Ok(())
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
            "SELECT 1 FROM {table} WHERE {id_col} = ? AND {token_col} = ? AND {expiration_col} > {}",
            self.current_timestamp()?
        );
        let (params, param_types) = self.insert_params(key);
        let result = self
            .retry_on_lost_connection(|| now(self.conn.fetch_one(&sql, &params, &param_types)))
            .map_err(|e| dbal_exception(&e))?;
        Ok(result.is_some_and(|v| v.is_truthy()))
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        self.put_off(key, ttl)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
