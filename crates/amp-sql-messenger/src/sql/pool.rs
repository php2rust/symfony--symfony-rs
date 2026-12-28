//! `Amp\Sql\Common\SqlCommonConnectionPool` with the connectors of the
//! three drivers: at most `$maxConnections` connections, each used by one
//! statement or one transaction at a time.
//!
//! An idle connection is closed `$idleTimeout` seconds after its last use,
//! which the pool checks when it is used (upstream has a timer).
//!
//! Upstream: none

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::driver::poll_now;
use php2rust_doctrine_dbal::{
    Connection as DbalConnection, DriverManager, Exception as DbalException, ParameterType,
    ParameterTypes,
};
use symfony_messenger::exception::{Result, Throwable};

use super::config::{MysqlConfig, PostgresConfig, SqliteConfig, SqliteTransactionMode};
use super::{SqlConnection, SqlError, SqlErrorClass, SqlExecutor, SqlResult, SqlTransaction};

/// Opens a connection.
type Connector = Box<dyn Fn() -> Result<DbalConnection> + Send + Sync>;

/// A pool of connections of one driver.
#[derive(Clone)]
pub struct SqlConnectionPool(Arc<Pool>);

struct Pool {
    connector: Connector,
    /// The statements that begin a transaction.
    begin: &'static [&'static str],
    max_connections: usize,
    idle_timeout: Option<Duration>,
    state: Mutex<State>,
    released: Condvar,
}

#[derive(Default)]
struct State {
    /// The connections that no one uses, and when each was used last.
    idle: Vec<(DbalConnection, Instant)>,
    /// How many connections are open.
    open: usize,
    closed: bool,
    on_close: Vec<Box<dyn FnOnce() + Send>>,
}

impl State {
    /// The callbacks to run once a closed pool has no connection left.
    fn callbacks(&mut self) -> Vec<Box<dyn FnOnce() + Send>> {
        if self.closed && self.open == 0 {
            std::mem::take(&mut self.on_close)
        } else {
            Vec::new()
        }
    }
}

/// The message of the driver, which names no parameter.
fn message_of(e: &DbalException) -> PhpString {
    e.previous().map_or_else(
        || e.message().clone(),
        |previous| previous.message().clone(),
    )
}

/// Runs a call of the DBAL port, which finishes when it is first polled.
fn run<T>(
    future: impl Future<Output = std::result::Result<T, DbalException>>,
) -> std::result::Result<T, DbalException> {
    poll_now(future).unwrap_or_else(|| {
        Err(DbalException::new(
            "Doctrine\\DBAL\\Exception",
            "a synchronous call cannot wait for the database",
        ))
    })
}

fn connection_error(e: &DbalException) -> Throwable {
    SqlError::new(SqlErrorClass::Connection, message_of(e), 0).into_throwable()
}

/// Whether the connection cannot be used any more.
fn is_lost(e: &DbalException) -> bool {
    e.is_instance_of("Doctrine\\DBAL\\Exception\\ConnectionException")
        || e.is_instance_of("Doctrine\\DBAL\\Exception\\ConnectionLost")
}

/// The rows of a statement, all read.
struct Rows {
    rows: std::vec::IntoIter<PhpArray>,
    last_insert_id: Option<Value>,
}

impl SqlResult for Rows {
    fn fetch_row(&mut self) -> Result<Option<PhpArray>> {
        Ok(self.rows.next())
    }

    fn get_last_insert_id(&self) -> Option<Value> {
        self.last_insert_id.clone()
    }
}

/// A connection taken from the pool, until it is dropped.
struct Lease {
    pool: Arc<Pool>,
    connection: Option<DbalConnection>,
    lost: bool,
}

impl Lease {
    fn execute(&mut self, sql: &str, params: &[Value]) -> Result<Rows> {
        let Some(connection) = &self.connection else {
            return Err(
                SqlError::new(SqlErrorClass::Connection, "The connection is closed", 0)
                    .into_throwable(),
            );
        };
        let types: ParameterTypes = (0_i64..)
            .zip(params)
            .map(|(position, value)| {
                let kind = match value {
                    Value::Null => ParameterType::Null,
                    Value::Int(_) => ParameterType::Integer,
                    _ => ParameterType::String,
                };
                (Key::from(position), kind.into())
            })
            .collect();
        let params = PhpArray::list(params.iter().cloned());

        let executed = run(async {
            let mut result = connection.execute_query(sql, &params, &types).await?;
            if result.column_count()? == 0 {
                return Ok((Vec::new(), true));
            }
            Ok((result.fetch_all_associative()?, false))
        });
        match executed {
            Ok((rows, is_command)) => {
                let last_insert_id = if is_command && self.pool.is_mysql() {
                    run(connection.last_insert_id()).ok()
                } else {
                    None
                };
                Ok(Rows {
                    rows: rows.into_iter(),
                    last_insert_id,
                })
            }
            Err(e) if is_lost(&e) => {
                self.lost = true;
                Err(connection_error(&e))
            }
            Err(e) => Err(SqlError::query_error(message_of(&e), sql).into_throwable()),
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        let mut state = self.pool.state();
        let callbacks = if self.lost || state.closed {
            connection.close();
            drop(connection);
            state.open -= 1;
            state.callbacks()
        } else {
            state.idle.push((connection, Instant::now()));
            Vec::new()
        };
        drop(state);
        self.pool.released.notify_one();
        for callback in callbacks {
            callback();
        }
    }
}

impl Pool {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_mysql(&self) -> bool {
        self.begin == MYSQL_BEGIN
    }

    /// `pop()`: an idle connection, a new one, or the first that is
    /// released.
    fn pop(self: &Arc<Self>) -> Result<Lease> {
        let mut state = self.state();
        loop {
            if state.closed {
                return Err(
                    SqlError::new(SqlErrorClass::Sql, "Connection pool closed", 0).into_throwable(),
                );
            }

            if let Some(idle_timeout) = self.idle_timeout {
                let open = state.idle.len();
                state
                    .idle
                    .retain(|(_, last_used)| last_used.elapsed() < idle_timeout);
                state.open -= open - state.idle.len();
            }

            if let Some((connection, _)) = state.idle.pop() {
                return Ok(self.lease(connection));
            }

            if state.open < self.max_connections {
                state.open += 1;
                drop(state);

                return match (self.connector)() {
                    Ok(connection) => Ok(self.lease(connection)),
                    Err(e) => {
                        self.state().open -= 1;
                        self.released.notify_one();
                        Err(e)
                    }
                };
            }

            state = self
                .released
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn lease(self: &Arc<Self>, connection: DbalConnection) -> Lease {
        Lease {
            pool: Arc::clone(self),
            connection: Some(connection),
            lost: false,
        }
    }
}

const MYSQL_BEGIN: &[&str] = &[
    "SET TRANSACTION ISOLATION LEVEL READ COMMITTED",
    "START TRANSACTION",
];
const POSTGRES_BEGIN: &[&str] = &["BEGIN ISOLATION LEVEL READ COMMITTED"];

/// Opens a connection of the DBAL port and runs `statements` on it.
fn connect(params: &PhpArray, statements: &[String]) -> Result<DbalConnection> {
    let connection = open(params)?;
    run_all(&connection, statements)?;
    Ok(connection)
}

/// Opens a connection to an `SQLite` file, enables the WAL journal mode
/// (`enableWal()` of `fabpot/amphp-sqlite3`) and runs `statements`.
fn connect_with_wal(
    params: &PhpArray,
    busy_timeout: i64,
    statements: &[String],
) -> Result<DbalConnection> {
    const LOCKED: &str = "Doctrine\\DBAL\\Exception\\LockWaitTimeoutException";

    let connection = open(params)?;
    let deadline = Instant::now() + Duration::from_millis(busy_timeout.unsigned_abs());

    // SQLite does not wait for the busy timeout when two connections change the journal mode
    while let Err(e) = execute(&connection, "PRAGMA journal_mode = WAL") {
        if deadline <= Instant::now() || !e.is_instance_of(LOCKED) {
            return Err(connection_error(&e));
        }
        std::thread::sleep(Duration::from_millis(1));
    }

    run_all(&connection, statements)?;
    Ok(connection)
}

fn open(params: &PhpArray) -> Result<DbalConnection> {
    let connection =
        DriverManager::get_connection(params.clone(), None).map_err(|e| connection_error(&e))?;
    run(connection.connect()).map_err(|e| connection_error(&e))?;
    Ok(connection)
}

fn execute(connection: &DbalConnection, sql: &str) -> std::result::Result<(), DbalException> {
    run(connection.execute_query(sql, &PhpArray::new(), &ParameterTypes::new())).map(drop)
}

fn run_all(connection: &DbalConnection, statements: &[String]) -> Result<()> {
    statements
        .iter()
        .try_for_each(|statement| execute(connection, statement))
        .map_err(|e| connection_error(&e))
}

fn server_params(driver: &str, server: &super::config::Server) -> PhpArray {
    let mut params = PhpArray::new();
    params.insert("driver", Value::from(driver));
    params.insert("host", Value::from(server.host.as_str()));
    params.insert("port", Value::Int(server.port));
    params.insert("dbname", Value::from(server.database.as_str()));
    if let Some(user) = &server.user {
        params.insert("user", Value::from(user.as_str()));
    }
    if let Some(password) = &server.password {
        params.insert("password", Value::from(password.as_str()));
    }
    params
}

impl SqlConnectionPool {
    /// The default `$idleTimeout`, in seconds.
    pub const DEFAULT_IDLE_TIMEOUT: u64 = 60;

    fn new(
        connector: Connector,
        begin: &'static [&'static str],
        max_connections: usize,
        idle_timeout: Option<u64>,
    ) -> Self {
        Self(Arc::new(Pool {
            connector,
            begin,
            max_connections: max_connections.max(1),
            idle_timeout: idle_timeout.map(Duration::from_secs),
            state: Mutex::default(),
            released: Condvar::new(),
        }))
    }

    /// `new SqliteConnectionPool($config, $maxConnections, $idleTimeout,
    /// transactionIsolation: $config->getTransactionMode())`.
    #[must_use]
    pub fn sqlite(config: &SqliteConfig, max_connections: usize, idle_timeout: u64) -> Self {
        Self::sqlite_connections(config, max_connections, Some(idle_timeout))
    }

    /// `(new SqliteConnector())->connect($config)`: one connection, which
    /// stays open.
    #[must_use]
    pub fn sqlite_connection(config: &SqliteConfig) -> Self {
        Self::sqlite_connections(config, 1, None)
    }

    fn sqlite_connections(
        config: &SqliteConfig,
        max_connections: usize,
        idle_timeout: Option<u64>,
    ) -> Self {
        let mut params = PhpArray::new();
        params.insert("driver", Value::from("pdo_sqlite"));
        let busy_timeout = config.busy_timeout;
        let mut statements = vec![format!("PRAGMA busy_timeout = {busy_timeout}")];
        let in_memory = config.path == b":memory:";
        if in_memory {
            params.insert("memory", Value::Bool(true));
        } else {
            params.insert("path", Value::String(PhpString::from(config.path.clone())));
            // `connect_with_wal()` enables the journal mode before
            statements.push("PRAGMA synchronous = NORMAL".to_owned());
        }
        statements.push("PRAGMA foreign_keys = ON".to_owned());

        Self::new(
            Box::new(move || {
                if in_memory {
                    connect(&params, &statements)
                } else {
                    connect_with_wal(&params, busy_timeout, &statements)
                }
            }),
            match config.transaction_mode {
                SqliteTransactionMode::Deferred => &["BEGIN DEFERRED"],
                SqliteTransactionMode::Immediate => &["BEGIN IMMEDIATE"],
                SqliteTransactionMode::Exclusive => &["BEGIN EXCLUSIVE"],
            },
            max_connections,
            idle_timeout,
        )
    }

    /// `new MysqlConnectionPool($config, $maxConnections, $idleTimeout,
    /// transactionIsolation: SqlTransactionIsolationLevel::Committed)`.
    #[must_use]
    pub fn mysql(config: &MysqlConfig, max_connections: usize, idle_timeout: u64) -> Self {
        /// `PDO::MYSQL_ATTR_SSL_KEY`, `PDO::MYSQL_ATTR_SSL_CERT` and
        /// `PDO::MYSQL_ATTR_SSL_CA`.
        const SSL_KEY: i64 = 1007;
        const SSL_CERT: i64 = 1008;
        const SSL_CA: i64 = 1009;

        // the driver sets TCP_NODELAY on each connection
        let mut params = server_params("pdo_mysql", &config.server);
        if let Some(tls) = config.context.get_tls_context() {
            let mut options = PhpArray::new();
            for (option, file) in [
                (SSL_KEY, &tls.key),
                (SSL_CERT, &tls.certificate),
                (SSL_CA, &tls.ca_file),
            ] {
                if let Some(file) = file {
                    options.insert(option, Value::from(file.as_str()));
                }
            }
            params.insert("driverOptions", Value::Array(options));
        }

        Self::new(
            Box::new(move || connect(&params, &[])),
            MYSQL_BEGIN,
            max_connections,
            Some(idle_timeout),
        )
    }

    /// `new PostgresConnectionPool($config, $maxConnections, $idleTimeout,
    /// transactionIsolation: SqlTransactionIsolationLevel::Committed)`.
    #[must_use]
    pub fn postgres(config: &PostgresConfig, max_connections: usize, idle_timeout: u64) -> Self {
        let mut params = server_params("pdo_pgsql", &config.server);
        if let Some(ssl_mode) = &config.ssl_mode {
            params.insert("sslmode", Value::from(ssl_mode.as_str()));
        }

        Self::new(
            Box::new(move || connect(&params, &[])),
            POSTGRES_BEGIN,
            max_connections,
            Some(idle_timeout),
        )
    }
}

impl SqlExecutor for SqlConnectionPool {
    fn query(&self, sql: &str) -> Result<Box<dyn SqlResult>> {
        self.execute(sql, &[])
    }

    fn execute(&self, sql: &str, params: &[Value]) -> Result<Box<dyn SqlResult>> {
        Ok(Box::new(self.0.pop()?.execute(sql, params)?))
    }
}

impl SqlConnection for SqlConnectionPool {
    fn begin_transaction(&self) -> Result<Box<dyn SqlTransaction>> {
        let mut lease = self.0.pop()?;
        for statement in self.0.begin {
            lease.execute(statement, &[])?;
        }
        Ok(Box::new(Transaction(Mutex::new(Some(lease)))))
    }

    fn on_close(&self, on_close: Box<dyn FnOnce() + Send>) {
        let mut state = self.0.state();
        state.on_close.push(on_close);
        let callbacks = state.callbacks();
        drop(state);
        for callback in callbacks {
            callback();
        }
    }

    fn close(&self) {
        let mut state = self.0.state();
        state.closed = true;
        let idle = std::mem::take(&mut state.idle);
        state.open -= idle.len();
        for (connection, _) in idle {
            connection.close();
        }
        let callbacks = state.callbacks();
        drop(state);
        self.0.released.notify_all();
        for callback in callbacks {
            callback();
        }
    }
}

/// A transaction, with its connection until it ends.
struct Transaction(Mutex<Option<Lease>>);

impl Transaction {
    fn lease(&self) -> MutexGuard<'_, Option<Lease>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end(&self, statement: &str) -> Result<()> {
        self.run(statement, &[])?;
        *self.lease() = None;
        Ok(())
    }

    fn run(&self, sql: &str, params: &[Value]) -> Result<Rows> {
        self.lease().as_mut().map_or_else(
            || {
                Err(SqlError::new(
                    SqlErrorClass::Transaction,
                    "The transaction has been committed or rolled back",
                    0,
                )
                .into_throwable())
            },
            |lease| lease.execute(sql, params),
        )
    }
}

impl SqlExecutor for Transaction {
    fn query(&self, sql: &str) -> Result<Box<dyn SqlResult>> {
        self.execute(sql, &[])
    }

    fn execute(&self, sql: &str, params: &[Value]) -> Result<Box<dyn SqlResult>> {
        Ok(Box::new(self.run(sql, params)?))
    }
}

impl SqlTransaction for Transaction {
    fn commit(&self) -> Result<()> {
        self.end("COMMIT")
    }

    fn rollback(&self) -> Result<()> {
        let result = self.end("ROLLBACK");
        if result.is_err()
            && let Some(mut lease) = self.lease().take()
        {
            // its state is not known: the pool opens another one
            lease.lost = true;
        }
        result
    }

    fn is_active(&self) -> bool {
        self.lease().is_some()
    }
}

impl Drop for Transaction {
    /// A transaction that did not end is rolled back.
    fn drop(&mut self) {
        if self.is_active() {
            let _ = self.rollback();
        }
    }
}
