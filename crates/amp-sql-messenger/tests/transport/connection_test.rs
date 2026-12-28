//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Tests\Transport\ConnectionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Transport/ConnectionTest.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_amp_sql_messenger::sql::{
    SqlConnection, SqlConnectionPool, SqlError, SqlErrorClass, SqlExecutor, SqlResult,
    SqlTransaction, SqliteConfig, rows_of,
};
use php2rs_rustfony_amp_sql_messenger::transport::Connection;
use php2rs_rustfony_amp_sql_messenger::transport::backend::{
    BackendInterface, MysqlBackend, PostgresBackend, SqliteBackend, StoredMessage,
};
use php2rs_rustfony_amp_sql_messenger::transport::connection::{
    Configuration, Message, ReadMessage,
};
use rstest::rstest;
use symfony_messenger::exception::{Result, Throwable, downcast};

use crate::support::delay;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn row<const N: usize>(columns: [(&str, Value); N]) -> PhpArray {
    columns.into_iter().collect()
}

/// A stub whose `fetchRow()` always gives the same row.
struct SameRow(PhpArray);

impl SqlResult for SameRow {
    fn fetch_row(&mut self) -> Result<Option<PhpArray>> {
        Ok(Some(self.0.clone()))
    }
}

/// The rows of a result.
struct Rows(VecDeque<PhpArray>);

impl SqlResult for Rows {
    fn fetch_row(&mut self) -> Result<Option<PhpArray>> {
        Ok(self.0.pop_front())
    }
}

fn no_rows() -> Box<dyn SqlResult> {
    Box::new(Rows(VecDeque::new()))
}

type Execute = Box<dyn Fn(&str, &[Value]) -> Result<Box<dyn SqlResult>> + Send + Sync>;
type Statements = Arc<Mutex<Vec<(String, Vec<Value>)>>>;

/// An `execute()` without rows that records its statements.
fn recording(statements: &Statements) -> Execute {
    let statements = Arc::clone(statements);
    Box::new(move |sql, params| {
        lock(&statements).push((sql.to_owned(), params.to_vec()));
        Ok(no_rows())
    })
}

/// A double of `SqlTransaction`.
struct MockTransaction {
    execute: Execute,
    calls: Arc<TransactionCalls>,
}

#[derive(Default)]
struct TransactionCalls {
    commit: AtomicUsize,
    rollback: AtomicUsize,
}

impl TransactionCalls {
    fn assert(&self, commit: usize, rollback: usize) {
        assert_eq!(commit, self.commit.load(Ordering::SeqCst));
        assert_eq!(rollback, self.rollback.load(Ordering::SeqCst));
    }
}

impl SqlExecutor for MockTransaction {
    fn query(&self, sql: &str) -> Result<Box<dyn SqlResult>> {
        (self.execute)(sql, &[])
    }

    fn execute(&self, sql: &str, params: &[Value]) -> Result<Box<dyn SqlResult>> {
        (self.execute)(sql, params)
    }
}

impl SqlTransaction for MockTransaction {
    fn commit(&self) -> Result<()> {
        self.calls.commit.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn rollback(&self) -> Result<()> {
        self.calls.rollback.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn is_active(&self) -> bool {
        true
    }
}

type OnClose = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// A double of `SqlConnection`.
struct MockSql {
    query: Execute,
    execute: Execute,
    /// The `execute()` of the transactions.
    transaction: Arc<Mutex<Option<Execute>>>,
    transaction_calls: Arc<TransactionCalls>,
    on_close: OnClose,
    closed: Arc<AtomicUsize>,
}

impl MockSql {
    fn new() -> Self {
        Self {
            query: Box::new(|_, _| Ok(no_rows())),
            execute: Box::new(|_, _| Ok(no_rows())),
            transaction: Arc::new(Mutex::new(Some(Box::new(|_, _| Ok(no_rows()))))),
            transaction_calls: Arc::default(),
            on_close: Arc::default(),
            closed: Arc::default(),
        }
    }

    /// A server that answers with its version.
    fn version(version: Value) -> Self {
        Self::same_row(row([("version", version)]))
    }

    fn same_row(row: PhpArray) -> Self {
        Self {
            query: Box::new(move |_, _| Ok(Box::new(SameRow(row.clone())))),
            ..Self::new()
        }
    }
}

impl SqlExecutor for MockSql {
    fn query(&self, sql: &str) -> Result<Box<dyn SqlResult>> {
        (self.query)(sql, &[])
    }

    fn execute(&self, sql: &str, params: &[Value]) -> Result<Box<dyn SqlResult>> {
        (self.execute)(sql, params)
    }
}

impl SqlConnection for MockSql {
    fn begin_transaction(&self) -> Result<Box<dyn SqlTransaction>> {
        Ok(Box::new(MockTransaction {
            execute: lock(&self.transaction)
                .take()
                .expect("beginTransaction() is called once"),
            calls: Arc::clone(&self.transaction_calls),
        }))
    }

    fn on_close(&self, on_close: Box<dyn FnOnce() + Send>) {
        lock(&self.on_close).push(on_close);
    }

    fn close(&self) {
        self.closed.fetch_add(1, Ordering::SeqCst);
    }
}

type InsertBatch = Box<dyn Fn(&str, &[StoredMessage], &str) -> Result<Vec<Value>> + Send + Sync>;

/// A double of `BackendInterface`.
struct MockBackend(InsertBatch);

impl BackendInterface for MockBackend {
    fn get_now_expression(&self) -> &'static str {
        ""
    }

    fn get_claim_lock_sql(&self) -> &'static str {
        ""
    }

    fn get_never_delivered_order_by(&self) -> &'static str {
        ""
    }

    fn validate_version(&self, _connection: &dyn SqlConnection) -> Result<()> {
        Ok(())
    }

    fn setup(&self, _connection: &dyn SqlConnection, _table: &str) -> Result<()> {
        Ok(())
    }

    fn insert(
        &self,
        _transaction: &dyn SqlTransaction,
        _table: &str,
        _message: &StoredMessage,
        _queue_name: &PhpString,
    ) -> Result<Value> {
        Ok(Value::Int(0))
    }

    fn insert_batch(
        &self,
        _transaction: &dyn SqlTransaction,
        table: &str,
        messages: &[StoredMessage],
        queue_name: &PhpString,
    ) -> Result<Vec<Value>> {
        (self.0)(table, messages, &queue_name.to_string_lossy())
    }
}

fn connection(
    sql: MockSql,
    backend: impl BackendInterface + 'static,
    configuration: Configuration,
) -> Connection {
    let sql: Arc<dyn SqlConnection> = Arc::new(sql);
    Connection::new(
        Box::new(move || Ok(Arc::clone(&sql))),
        Box::new(backend),
        configuration,
    )
}

fn no_auto_setup() -> Configuration {
    Configuration {
        auto_setup: false,
        ..Configuration::default()
    }
}

/// The table `messages`, the queue `queue` and a timeout of a minute.
fn messages_table() -> Configuration {
    Configuration {
        auto_setup: false,
        table_name: "messages".to_owned(),
        queue_name: PhpString::from("queue"),
        redeliver_timeout: 60,
    }
}

fn assert_transport_exception(message: &str, e: &Throwable) {
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(message, e.message().to_string_lossy());
}

fn message(body: &str, headers: PhpArray, delay: i64) -> Message {
    (PhpString::from(body), headers, delay)
}

#[test]
fn testUnsupportedServerVersionKeepsActionableError() {
    let e = connection(
        MockSql::version(Value::from("3.40.0")),
        SqliteBackend,
        Configuration::default(),
    )
    .setup()
    .unwrap_err();

    assert_transport_exception("AMPHP SQL requires SQLite 3.42 or newer.", &e);
}

#[rstest]
#[case::sqlite(&SqliteBackend, "Could not determine the SQLite version.")]
#[case::mysql(&MysqlBackend, "Could not determine the MySQL server version.")]
#[case::postgre_sql(&PostgresBackend, "Could not determine the PostgreSQL server version.")]
fn testInvalidServerVersionHasAccurateError(
    #[case] backend: &dyn BackendInterface,
    #[case] message: &str,
) {
    let e = backend
        .validate_version(&MockSql::version(Value::Null))
        .unwrap_err();

    assert_transport_exception(message, &e);
}

#[test]
fn testServerVersionQueryErrorIsWrapped() {
    let sql = MockSql {
        query: Box::new(|_, _| {
            Err(SqlError::new(SqlErrorClass::Connection, "Connection failed.", 0).into_throwable())
        }),
        ..MockSql::new()
    };

    let e = connection(sql, SqliteBackend, no_auto_setup())
        .get_message_count()
        .unwrap_err();

    assert!(e.is_a(TRANSPORT_EXCEPTION));
    let previous = e.previous().unwrap();
    assert!(previous.is_a("Amp\\Sql\\SqlConnectionException"));
    assert_eq!("Connection failed.", previous.message().to_string_lossy());
}

#[test]
fn testUnsupportedMariaDbVersionIsRejected() {
    let e = MysqlBackend
        .validate_version(&MockSql::version(Value::from("5.5.5-10.5.29-MariaDB")))
        .unwrap_err();

    assert_transport_exception("AMPHP SQL requires MariaDB 10.6 or newer.", &e);
}

#[test]
fn testMariaDbVersionIsAccepted() {
    MysqlBackend
        .validate_version(&MockSql::version(Value::from("5.5.5-10.11.6-MariaDB")))
        .unwrap();
}

/// The statements of `MysqlBackend::setup()`.
fn mysql_setup() -> Vec<String> {
    let statements = Statements::default();
    let sql = MockSql {
        query: recording(&statements),
        ..MockSql::new()
    };
    MysqlBackend.setup(&sql, "messages").unwrap();
    let statements = lock(&statements);
    statements.iter().map(|(sql, _)| sql.clone()).collect()
}

#[test]
fn testMysqlSetupUsesInnoDb() {
    let statements = mysql_setup();

    assert_eq!(1, statements.len());
    assert!(statements[0].contains("ENGINE=InnoDB"));
}

#[test]
fn testMysqlSetupUsesCaseSensitiveQueueNames() {
    let statements = mysql_setup();

    assert_eq!(1, statements.len());
    assert!(statements[0].contains("queue_name VARBINARY(190)"));
}

#[rstest]
#[case::mysql(
    &MysqlBackend,
    "CAST(ROUND(UNIX_TIMESTAMP(CURRENT_TIMESTAMP(3)) * 1000) AS SIGNED)"
)]
#[case::postgre_sql(
    &PostgresBackend,
    "CAST(EXTRACT(EPOCH FROM statement_timestamp()) * 1000 AS BIGINT)"
)]
#[case::sqlite(&SqliteBackend, "CAST(unixepoch('subsec') * 1000 AS INTEGER)")]
fn testNowIsTheTimeAtWhichTheStatementStarted(
    #[case] backend: &dyn BackendInterface,
    #[case] now: &str,
) {
    assert_eq!(now, backend.get_now_expression());
}

#[test]
fn testSendBatchInsertsTheMessagesInOneTransaction() {
    let sql = MockSql::new();
    let calls = Arc::clone(&sql.transaction_calls);
    let inserts = Arc::new(AtomicUsize::new(0));
    let backend = MockBackend(Box::new({
        let inserts = Arc::clone(&inserts);
        move |table, messages, queue_name| {
            inserts.fetch_add(1, Ordering::SeqCst);
            assert_eq!("messages", table);
            assert_eq!(
                [
                    ("Ym9keSBh".to_owned(), "{\"type\":\"A\"}".to_owned(), 0),
                    ("Ym9keSBi".to_owned(), "[]".to_owned(), 500)
                ],
                messages
            );
            assert_eq!("queue", queue_name);
            Ok(vec![Value::Int(15), Value::from("16")])
        }
    }));

    let ids = connection(sql, backend, messages_table())
        .send_batch(&[
            (
                Key::from("a"),
                message("body a", row([("type", Value::from("A"))]), 0),
            ),
            (Key::from("b"), message("body b", PhpArray::new(), 500)),
        ])
        .unwrap();

    assert_eq!(
        vec![
            (Key::from("a"), Value::Int(15)),
            (Key::from("b"), Value::from("16"))
        ],
        ids
    );
    assert_eq!(1, inserts.load(Ordering::SeqCst));
    calls.assert(1, 0);
}

#[test]
fn testSendBatchSplitsLargeBatches() {
    let sql = MockSql::new();
    let calls = Arc::clone(&sql.transaction_calls);
    let rows = Arc::new(Mutex::new(Vec::new()));
    let backend = MockBackend(Box::new({
        let rows = Arc::clone(&rows);
        move |_, messages, _| {
            lock(&rows).push(messages.len());
            Ok(vec![])
        }
    }));

    let mut messages = vec![message("body", PhpArray::new(), 0); 250];
    messages.push(message(&"a".repeat(600_000), PhpArray::new(), 0));
    messages.push(message(&"b".repeat(600_000), PhpArray::new(), 0));
    let messages: Vec<_> = (0..).map(Key::Int).zip(messages).collect();

    let ids = connection(sql, backend, no_auto_setup())
        .send_batch(&messages)
        .unwrap();
    assert_eq!(Vec::<(Key, Value)>::new(), ids);
    assert_eq!(vec![100, 100, 51, 1], *lock(&rows));
    calls.assert(1, 0);
}

#[test]
fn testSendBatchRollsBackWhenAStatementFails() {
    let sql = MockSql::new();
    let calls = Arc::clone(&sql.transaction_calls);
    let inserts = AtomicUsize::new(0);
    let backend = MockBackend(Box::new(move |_, _, _| {
        if inserts.fetch_add(1, Ordering::SeqCst) == 1 {
            return Err(
                SqlError::query_error("Deadlock found.", "INSERT INTO messages").into_throwable(),
            );
        }
        Ok(vec![])
    }));
    let messages: Vec<_> = (0..150)
        .map(|key| (Key::Int(key), message("body", PhpArray::new(), 0)))
        .collect();

    let e = connection(sql, backend, no_auto_setup())
        .send_batch(&messages)
        .unwrap_err();

    assert_transport_exception("Could not send the messages to AMPHP SQL.", &e);
    let previous = e.previous().unwrap();
    let previous = downcast::<SqlError>(&previous).unwrap();
    assert_eq!(
        &SqlError::query_error("Deadlock found.", "INSERT INTO messages"),
        previous
    );
    calls.assert(0, 1);
}

/// The statements of `get(10)`.
fn get_claim_statements(
    backend: impl BackendInterface + 'static,
    version: &str,
) -> Vec<(String, Vec<Value>)> {
    let statements = Statements::default();
    let sql = MockSql {
        transaction: Arc::new(Mutex::new(Some(recording(&statements)))),
        ..MockSql::version(Value::from(version))
    };
    connection(sql, backend, messages_table()).get(10).unwrap();
    let statements = lock(&statements);
    statements.clone()
}

fn queue_params(limit: i64) -> Vec<Value> {
    vec![Value::from("queue"), Value::Int(60000), Value::Int(limit)]
}

#[rstest]
#[case::mysql(MysqlBackend, "8.4.0", " FOR UPDATE SKIP LOCKED")]
#[case::postgre_sql(PostgresBackend, "160000", " FOR UPDATE SKIP LOCKED")]
#[case::sqlite(SqliteBackend, "3.45.1", "")]
fn testGetClaimsTheMessagesInTheOrderOfTheIndex(
    #[case] backend: impl BackendInterface + 'static,
    #[case] version: &str,
    #[case] lock: &str,
) {
    let now = backend.get_now_expression();

    assert_eq!(
        vec![(
            format!(
                "SELECT id, body, headers FROM messages WHERE queue_name = ? AND available_at <= {now} AND (delivered_at IS NULL OR delivered_at < {now} - ?) ORDER BY available_at ASC, delivered_at ASC, id ASC LIMIT ?{lock}"
            ),
            queue_params(10)
        )],
        get_claim_statements(backend, version)
    );
}

#[rstest]
#[case::mysql(MysqlBackend, "8.4.0")]
#[case::postgre_sql(PostgresBackend, "160000")]
#[case::sqlite(SqliteBackend, "3.45.1")]
fn testFindAllReadsTheMessagesInTheOrderOfTheIndex(
    #[case] backend: impl BackendInterface + 'static,
    #[case] version: &str,
) {
    let now = backend.get_now_expression();
    let statements = Statements::default();
    let sql = MockSql {
        execute: recording(&statements),
        ..MockSql::version(Value::from(version))
    };

    connection(sql, backend, messages_table())
        .find_all(Some(50))
        .unwrap();

    assert_eq!(
        vec![(
            format!(
                "SELECT id, body, headers FROM messages WHERE queue_name = ? AND available_at <= {now} AND (delivered_at IS NULL OR delivered_at < {now} - ?) ORDER BY available_at ASC, delivered_at ASC, id ASC LIMIT ?"
            ),
            queue_params(50)
        )],
        *lock(&statements)
    );
}

#[test]
fn testSqliteClaimsTheMessagesWithoutSortingThem() {
    let statements = get_claim_statements(SqliteBackend, "3.45.1");
    let (sql, params) = &statements[0];
    let connection = SqlConnectionPool::sqlite_connection(&SqliteConfig::new(":memory:").unwrap());

    SqliteBackend.setup(&connection, "messages").unwrap();
    let plan = rows_of(
        connection
            .execute(&format!("EXPLAIN QUERY PLAN {sql}"), params)
            .unwrap(),
    )
    .unwrap();

    assert_eq!(
        vec![Some(&Value::from(
            "SEARCH messages USING INDEX messages_available_idx (queue_name=? AND available_at<?)"
        ))],
        plan.iter()
            .map(|row| row.get(&Key::from("detail")))
            .collect::<Vec<_>>()
    );
    connection.close();
}

fn stored_rows(ids: std::ops::RangeInclusive<i64>, delivered_at: &Value) -> VecDeque<PhpArray> {
    ids.map(|id| {
        row([
            ("id", Value::Int(id)),
            (
                "body",
                Value::from(
                    php2rs_compatibility_tools::value::base64::encode(
                        format!("body {id}").as_bytes(),
                    )
                    .as_str(),
                ),
            ),
            ("headers", Value::from("[]")),
            ("available_at", Value::Int(1000)),
            ("delivered_at", delivered_at.clone()),
        ])
    })
    .collect()
}

#[rstest]
#[case::mysql(MysqlBackend, "8.4.0", "available_at ASC, id ASC", "id ASC")]
#[case::postgre_sql(
    PostgresBackend,
    "160000",
    "available_at ASC, delivered_at ASC, id ASC",
    "delivered_at ASC, id ASC"
)]
#[case::sqlite(
    SqliteBackend,
    "3.45.0",
    "available_at ASC, delivered_at ASC, id ASC",
    "delivered_at ASC, id ASC"
)]
fn testFindAllInBatchesFollowsTheOrderOfTheIndex(
    #[case] backend: impl BackendInterface + 'static,
    #[case] server_version: &str,
    #[case] never_delivered_order_by: &str,
    #[case] same_available_at_order_by: &str,
) {
    const SELECT: &str = "SELECT id, body, headers, available_at, delivered_at FROM messages WHERE queue_name = ? AND available_at <= ? AND id <= ?";
    let now = backend.get_now_expression();
    let results = Mutex::new(VecDeque::from([
        VecDeque::from([row([
            ("now", Value::Int(100_000)),
            ("max_id", Value::Int(500)),
        ])]),
        stored_rows(1..=100, &Value::Null),
        VecDeque::new(),
        VecDeque::new(),
        stored_rows(101..=200, &Value::Int(2000)),
        VecDeque::new(),
        VecDeque::new(),
        VecDeque::new(),
    ]));
    let statements = Statements::default();
    let sql = MockSql {
        execute: Box::new({
            let statements = Arc::clone(&statements);
            move |sql, params| {
                lock(&statements).push((sql.to_owned(), params.to_vec()));
                Ok(Box::new(Rows(lock(&results).pop_front().unwrap())))
            }
        }),
        ..MockSql::version(Value::from(server_version))
    };

    let messages: Vec<ReadMessage> = connection(sql, backend, messages_table())
        .find_all_in_batches()
        .collect::<Result<_>>()
        .unwrap();

    assert_eq!(200, messages.len());
    let expected = |sql: String, params: &[i64]| {
        let params = std::iter::once(Value::from("queue"))
            .chain([100_000, 500].into_iter().map(Value::Int))
            .chain(params.iter().copied().map(Value::Int))
            .collect::<Vec<_>>();
        (format!("{SELECT}{sql}"), params)
    };
    assert_eq!(
        vec![
            (format!("SELECT {now} AS now, (SELECT MAX(id) FROM messages) AS max_id"), vec![]),
            expected(format!(" AND NOT (delivered_at IS NOT NULL) ORDER BY {never_delivered_order_by} LIMIT ?"), &[100]),
            expected(format!(" AND delivered_at IS NULL AND available_at = ? AND id > ? ORDER BY {same_available_at_order_by} LIMIT ?"), &[1000, 100, 100]),
            expected(format!(" AND available_at > ? AND NOT (delivered_at IS NOT NULL) ORDER BY {never_delivered_order_by} LIMIT ?"), &[1000, 100]),
            expected(" AND delivered_at < ? ORDER BY available_at ASC, delivered_at ASC, id ASC LIMIT ?".to_owned(), &[40000, 100]),
            expected(" AND delivered_at < ? AND available_at = ? AND delivered_at = ? AND id > ? ORDER BY id ASC LIMIT ?".to_owned(), &[40000, 1000, 2000, 200, 100]),
            expected(" AND delivered_at < ? AND available_at = ? AND delivered_at > ? ORDER BY delivered_at ASC, id ASC LIMIT ?".to_owned(), &[40000, 1000, 2000, 100]),
            expected(" AND delivered_at < ? AND available_at > ? ORDER BY available_at ASC, delivered_at ASC, id ASC LIMIT ?".to_owned(), &[40000, 1000, 100]),
        ],
        *lock(&statements)
    );
}

#[test]
fn testMysqlInsertBatchUsesOneStatementWithoutIds() {
    let backend = MysqlBackend;
    let now = backend.get_now_expression();
    let statements = Statements::default();
    let transaction = MockTransaction {
        execute: recording(&statements),
        calls: Arc::default(),
    };

    let ids = backend
        .insert_batch(
            &transaction,
            "messages",
            &[
                ("body a".to_owned(), "{\"type\":\"A\"}".to_owned(), 0),
                ("body b".to_owned(), "[]".to_owned(), 500),
            ],
            &PhpString::from("queue"),
        )
        .unwrap();

    assert_eq!(Vec::<Value>::new(), ids);
    assert_eq!(
        vec![(
            format!(
                "INSERT INTO messages (body, headers, queue_name, created_at, available_at) VALUES (?, ?, ?, {now}, {now} + ?), (?, ?, ?, {now}, {now} + ?)"
            ),
            vec![
                Value::from("body a"),
                Value::from("{\"type\":\"A\"}"),
                Value::from("queue"),
                Value::Int(0),
                Value::from("body b"),
                Value::from("[]"),
                Value::from("queue"),
                Value::Int(500),
            ]
        )],
        *lock(&statements)
    );
}

#[test]
fn testReconnectingWaitsUntilTheClosedConnectionIsClosed() {
    let result = || {
        row([
            ("version", Value::from("3.45.1")),
            ("message_count", Value::Int(1)),
        ])
    };
    let sql = || MockSql {
        execute: Box::new(move |_, _| Ok(Box::new(SameRow(result())))),
        ..MockSql::same_row(result())
    };
    let first = sql();
    let on_close = Arc::clone(&first.on_close);
    let closed = Arc::clone(&first.closed);
    let connections = Mutex::new(VecDeque::from([first, sql()]));
    let events = Arc::new(Mutex::new(Vec::new()));
    let connection = Connection::new(
        Box::new({
            let events = Arc::clone(&events);
            move || {
                lock(&events).push("connect");
                Ok(Arc::new(lock(&connections).pop_front().unwrap()))
            }
        }),
        Box::new(SqliteBackend),
        no_auto_setup(),
    );

    connection.get_message_count().unwrap();
    // like a pool that closes its connections in the background, the first connection is closed later
    connection.close();
    std::thread::scope(|scope| {
        let count = scope.spawn(|| connection.get_message_count().unwrap());
        delay(0.05);

        assert_eq!(vec!["connect"], *lock(&events));

        lock(&events).push("closed");
        for callback in lock(&on_close).drain(..) {
            callback();
        }

        assert_eq!(1, count.join().unwrap());
    });
    assert_eq!(vec!["connect", "closed", "connect"], *lock(&events));
    assert_eq!(1, closed.load(Ordering::SeqCst));
}
