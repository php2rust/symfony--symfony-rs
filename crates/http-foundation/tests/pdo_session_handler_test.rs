//! Session/Storage/Handler/PdoSessionHandlerTest.php at
//! symfony/http-foundation v8.2.3. Names and assertions are PHPUnit's;
//! each test runs on a thread of its own (PHPUnit: a process of its own).
//! The SQLite databases are `symfony_php_pdo::Pdo`s; the file ones get a
//! unique name in the system's temporary directory and are removed by the
//! test. `MockPdo` and the mocks of `\PDOStatement` are a [`PdoInterface`]
//! and [`PdoStatementInterface`]s that count their calls. Each data set
//! of `provideUrlDsnPairs()` is a case of `testUrlDsn`.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/PdoSessionHandlerTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::path::from_path;
use php2rs_compatibility_tools::value::{Key, PhpString, Value};
use php2rs_rustfony_http_foundation::php_session::ini_set;
use php2rs_rustfony_http_foundation::session::storage::handler::pdo_session_handler::{
    LOCK_NONE, LOCK_TRANSACTIONAL, Options, PdoOrDsn, PdoSessionHandler, Ttl,
};
use php2rs_rustfony_http_foundation::session::storage::handler::{
    ClearableSessionHandlerInterface, SessionHandlerInterface,
    SessionUpdateTimestampHandlerInterface,
};
use php2rust_doctrine_dbal::schema::{Schema, Table};
use rstest::rstest;
use symfony_php_pdo::{
    ERRMODE_EXCEPTION, ERRMODE_SILENT, PARAM_LOB, Pdo, PdoException, PdoInterface, PdoResult,
    PdoStatementInterface,
};

use crate::native_session::SavePath;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A file removed when dropped (`tearDown()`).
struct DbFile(PathBuf);

impl Drop for DbFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `getPersistentSqliteDsn()`.
fn persistent_sqlite_dsn() -> (DbFile, String) {
    let file = SavePath::unique("sf_sqlite_sessions");
    let dsn = format!("sqlite:{}", String::from_utf8_lossy(&from_path(&file)));
    (DbFile(file), dsn)
}

/// `getMemorySqlitePdo()`: an in-memory database with the table.
fn memory_sqlite_pdo() -> Result<Pdo, Box<dyn std::error::Error>> {
    let pdo = Pdo::new("sqlite::memory:", None, None)?;
    let storage = handler(pdo.clone(), Options::default())?;
    storage.create_table()?;
    Ok(pdo)
}

fn handler(pdo: Pdo, options: Options) -> Result<PdoSessionHandler, Box<dyn std::error::Error>> {
    Ok(PdoSessionHandler::new(
        PdoOrDsn::Pdo(Arc::new(pdo)),
        options,
    )?)
}

fn read(storage: &PdoSessionHandler, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    let data = SessionHandlerInterface::read(storage, id.as_bytes())?.unwrap_or_default();
    Ok(String::from_utf8(data.as_bytes().to_vec())?)
}

fn count(pdo: &Pdo) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(php2rs_compatibility_tools::value::numeric::int_cast(
        &pdo.query_column("SELECT COUNT(*) FROM sessions")?,
    ))
}

#[test]
fn testWrongPdoErrMode() -> TestResult {
    let pdo = memory_sqlite_pdo()?;
    pdo.set_err_mode(ERRMODE_SILENT);
    let error = handler(pdo, Options::default())
        .err()
        .ok_or("no exception")?;
    assert!(
        error
            .to_string()
            .contains("requires PDO error mode attribute")
    );
    assert!(format!("{error:?}").contains("PhpInvalidArgument"));
    Ok(())
}

#[test]
fn testInexistentTable() -> TestResult {
    let storage = handler(
        memory_sqlite_pdo()?,
        Options {
            db_table: "inexistent_table".to_owned(),
            ..Options::default()
        },
    )?;
    storage.open(b"", b"sid")?;
    let error = SessionHandlerInterface::read(&storage, b"id")
        .err()
        .ok_or("no exception")?;
    // \PDOException is a \RuntimeException.
    assert!(error.downcast_ref::<PdoException>().is_some());
    Ok(())
}

#[test]
fn testCreateTableTwice() -> TestResult {
    let storage = handler(memory_sqlite_pdo()?, Options::default())?;
    let error = storage.create_table().err().ok_or("no exception")?;
    assert!(error.downcast_ref::<PdoException>().is_some());
    Ok(())
}

#[test]
fn testWithLazyDsnConnection() -> TestResult {
    let (_file, dsn) = persistent_sqlite_dsn();
    let storage = PdoSessionHandler::new(PdoOrDsn::Dsn(dsn), Options::default())?;
    storage.create_table()?;
    storage.open(b"", b"sid")?;
    let data = read(&storage, "id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;
    assert_eq!("", data, "New session returns empty string data");

    storage.open(b"", b"sid")?;
    let data = read(&storage, "id")?;
    storage.close()?;
    assert_eq!("data", data, "Written value can be read back correctly");
    Ok(())
}

#[test]
fn testWithLazySavePathConnection() -> TestResult {
    let (_file, dsn) = persistent_sqlite_dsn();
    // Open is called with what ini_set('session.save_path', $dsn) would mean
    let storage = PdoSessionHandler::new(PdoOrDsn::SavePath, Options::default())?;
    storage.open(dsn.as_bytes(), b"sid")?;
    storage.create_table()?;
    let data = read(&storage, "id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;
    assert_eq!("", data, "New session returns empty string data");

    storage.open(dsn.as_bytes(), b"sid")?;
    let data = read(&storage, "id")?;
    storage.close()?;
    assert_eq!("data", data, "Written value can be read back correctly");
    Ok(())
}

#[test]
fn testReadWriteReadWithNullByte() -> TestResult {
    let session_data = b"da\0ta";
    let storage = handler(memory_sqlite_pdo()?, Options::default())?;
    storage.open(b"", b"sid")?;
    let read_data = read(&storage, "id")?;
    storage.write(b"id", session_data)?;
    storage.close()?;
    assert_eq!("", read_data, "New session returns empty string data");

    storage.open(b"", b"sid")?;
    let read_data = read(&storage, "id")?;
    storage.close()?;
    assert_eq!(
        session_data.as_slice(),
        read_data.as_bytes(),
        "Written value can be read back correctly"
    );
    Ok(())
}

type FetchAll = Arc<dyn Fn() -> Vec<Vec<Value>> + Send + Sync>;
type Execute = Arc<dyn Fn() -> PdoResult<()> + Send + Sync>;
type Binds = Arc<Mutex<Vec<(Key, Value, i64)>>>;

/// `$this->createMock(\PDOStatement::class)`: `fetchAll()` and
/// `execute()` as configured, the calls counted, the bound values kept.
#[derive(Clone)]
struct StatementMock {
    fetch_all: FetchAll,
    fetch_all_calls: Arc<AtomicUsize>,
    execute: Execute,
    execute_calls: Arc<AtomicUsize>,
    binds: Binds,
}

impl StatementMock {
    fn new() -> Self {
        Self {
            fetch_all: Arc::new(Vec::new),
            fetch_all_calls: Arc::default(),
            execute: Arc::new(|| Ok(())),
            execute_calls: Arc::default(),
            binds: Arc::default(),
        }
    }

    fn fetch_all_calls(&self) -> usize {
        self.fetch_all_calls.load(Ordering::SeqCst)
    }

    fn execute_calls(&self) -> usize {
        self.execute_calls.load(Ordering::SeqCst)
    }

    fn bound(&self, param: &Key) -> Option<(Value, i64)> {
        self.binds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .rev()
            .find(|(key, _, _)| key == param)
            .map(|(_, value, param_type)| (value.clone(), *param_type))
    }
}

impl PdoStatementInterface for StatementMock {
    fn bind_value(&mut self, param: &str, value: Value) -> PdoResult<()> {
        self.bind(&Key::from(param), value, symfony_php_pdo::PARAM_STR)
    }

    fn bind(&mut self, param: &Key, value: Value, param_type: i64) -> PdoResult<()> {
        self.binds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((param.clone(), value, param_type));
        Ok(())
    }

    fn execute(&mut self) -> PdoResult<()> {
        self.execute_calls.fetch_add(1, Ordering::SeqCst);
        (self.execute)()
    }

    fn row_count(&self) -> i64 {
        0
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        Ok(Value::Bool(false))
    }

    fn fetch_all_num(&mut self) -> PdoResult<Vec<Vec<Value>>> {
        self.fetch_all_calls.fetch_add(1, Ordering::SeqCst);
        Ok((self.fetch_all)())
    }
}

type PrepareResult = Arc<dyn Fn(&str) -> StatementMock + Send + Sync>;

/// `class MockPdo extends \PDO`.
struct MockPdo {
    driver_name: String,
    server_version: String,
    prepare_result: PrepareResult,
}

impl std::fmt::Debug for MockPdo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MockPdo")
            .field("driver_name", &self.driver_name)
            .finish_non_exhaustive()
    }
}

impl MockPdo {
    fn new(driver_name: &str, server_version: Option<&str>, prepare_result: PrepareResult) -> Self {
        Self {
            driver_name: driver_name.to_owned(),
            server_version: server_version.unwrap_or_default().to_owned(),
            prepare_result,
        }
    }
}

impl PdoInterface for MockPdo {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        self.driver_name.clone()
    }

    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        Ok(Box::new((self.prepare_result)(sql)))
    }

    fn exec(&self, _sql: &str) -> PdoResult<i64> {
        Ok(0)
    }

    fn in_transaction(&self) -> bool {
        false
    }

    fn server_version(&self) -> String {
        self.server_version.clone()
    }

    fn begin_transaction(&self) -> PdoResult<()> {
        Ok(())
    }

    fn roll_back(&self) -> PdoResult<()> {
        Ok(())
    }
}

/// `createStream($content)`: a `tmpfile()` holding it, rewound.
fn create_stream(content: &[u8]) -> Result<Value, Box<dyn std::error::Error>> {
    let stream = php2rs_compatibility_tools::value::stream::tmpfile().ok_or("tmpfile()")?;
    php2rs_compatibility_tools::value::stream::fwrite(&stream, content)?;
    php2rs_compatibility_tools::value::stream::fseek(&stream, 0, 0)?;
    Ok(Value::Resource(stream))
}

#[test]
fn testReadConvertsStreamToString() -> TestResult {
    let stream = create_stream(b"foobar")?;
    let mut statement = StatementMock::new();
    statement.fetch_all = Arc::new(move || vec![vec![stream.clone(), Value::Int(time() + 42)]]);
    let prepared = statement.clone();
    let pdo = MockPdo::new("pgsql", None, Arc::new(move |_| prepared.clone()));

    let storage = PdoSessionHandler::new(PdoOrDsn::Pdo(Arc::new(pdo)), Options::default())?;
    let result = read(&storage, "foo")?;

    assert_eq!("foobar", result);
    assert_eq!(1, statement.fetch_all_calls());
    Ok(())
}

#[test]
fn testReadLockedConvertsStreamToString() -> TestResult {
    let stream = create_stream(b"foobar")?;
    let exception: Arc<Mutex<bool>> = Arc::default();

    let mut select = StatementMock::new();
    let thrown = Arc::clone(&exception);
    select.fetch_all = Arc::new(move || {
        if *thrown.lock().unwrap_or_else(PoisonError::into_inner) {
            vec![vec![stream.clone(), Value::Int(time() + 42)]]
        } else {
            Vec::new()
        }
    });
    let mut insert = StatementMock::new();
    let thrown = Arc::clone(&exception);
    insert.execute = Arc::new(move || {
        *thrown.lock().unwrap_or_else(PoisonError::into_inner) = true;
        Err(PdoException::with_sql_state("", "23"))
    });
    let (selects, inserts) = (select.clone(), insert.clone());
    let pdo = MockPdo::new(
        "pgsql",
        None,
        Arc::new(move |statement| {
            if statement.starts_with("INSERT") {
                inserts.clone()
            } else {
                selects.clone()
            }
        }),
    );

    let storage = PdoSessionHandler::new(PdoOrDsn::Pdo(Arc::new(pdo)), Options::default())?;
    let result = read(&storage, "foo")?;

    assert_eq!("foobar", result);
    assert!(select.fetch_all_calls() >= 2);
    assert_eq!(1, insert.execute_calls());
    Ok(())
}

/// `provideLockModes()`.
#[rstest]
#[case(LOCK_NONE)]
#[case(LOCK_TRANSACTIONAL)]
fn testWriteSessionThatWasRead(#[case] lock_mode: i64) -> TestResult {
    let storage = handler(memory_sqlite_pdo()?, lock_mode_options(lock_mode))?;
    storage.open(b"", b"sid")?;
    storage.read(b"id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;

    storage.open(b"", b"sid")?;
    assert_eq!("data", read(&storage, "id")?);
    assert!(storage.write(b"id", b"new data")?);
    storage.close()?;

    storage.open(b"", b"sid")?;
    assert_eq!("new data", read(&storage, "id")?);
    storage.close()?;
    Ok(())
}

/// `provideLockModes()`.
#[rstest]
#[case(LOCK_NONE)]
#[case(LOCK_TRANSACTIONAL)]
fn testWriteDoesNotRecreateSessionDestroyedSinceRead(#[case] lock_mode: i64) -> TestResult {
    let pdo = memory_sqlite_pdo()?;
    let storage = handler(pdo.clone(), lock_mode_options(lock_mode))?;
    storage.open(b"", b"sid")?;
    storage.read(b"id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;

    storage.open(b"", b"sid")?;
    assert_eq!("data", read(&storage, "id")?);
    pdo.exec("DELETE FROM sessions")?;
    assert!(storage.write(b"id", b"new data")?);
    storage.close()?;

    assert_eq!(0, count(&pdo)?);
    Ok(())
}

fn lock_mode_options(lock_mode: i64) -> Options {
    Options {
        lock_mode,
        ..Options::default()
    }
}

#[test]
fn testReadingRequiresExactlySameId() -> TestResult {
    let storage = handler(memory_sqlite_pdo()?, Options::default())?;
    storage.open(b"", b"sid")?;
    storage.write(b"id", b"data")?;
    storage.write(b"test", b"data")?;
    storage.write(b"space ", b"data")?;
    storage.close()?;

    storage.open(b"", b"sid")?;
    let read_data_case_sensitive = read(&storage, "ID")?;
    let read_data_no_char_folding = read(&storage, "tést")?;
    let read_data_keep_space = read(&storage, "space ")?;
    let read_data_extra_space = read(&storage, "space  ")?;
    storage.close()?;

    assert_eq!(
        "", read_data_case_sensitive,
        "Retrieval by ID should be case-sensitive (collation setting)"
    );
    assert_eq!(
        "", read_data_no_char_folding,
        "Retrieval by ID should not do character folding (collation setting)"
    );
    assert_eq!(
        "data", read_data_keep_space,
        "Retrieval by ID requires spaces as-is"
    );
    assert_eq!(
        "", read_data_extra_space,
        "Retrieval by ID requires spaces as-is"
    );
    Ok(())
}

/// Simulates `session_regenerate_id(true)` which will require an INSERT
/// or UPDATE (replace).
#[test]
fn testWriteDifferentSessionIdThanRead() -> TestResult {
    let storage = handler(memory_sqlite_pdo()?, Options::default())?;
    storage.open(b"", b"sid")?;
    read(&storage, "id")?;
    storage.destroy(b"id")?;
    storage.write(b"new_id", b"data_of_new_session_id")?;
    storage.close()?;

    storage.open(b"", b"sid")?;
    let data = read(&storage, "new_id")?;
    storage.close()?;

    assert_eq!(
        "data_of_new_session_id", data,
        "Data of regenerated session id is available"
    );
    Ok(())
}

#[test]
fn testWrongUsageStillWorks() -> TestResult {
    // wrong method sequence that should no happen, but still works
    let storage = handler(memory_sqlite_pdo()?, Options::default())?;
    storage.open(b"", b"sid")?;
    storage.write(b"id", b"data")?;
    storage.write(b"other_id", b"other_data")?;
    storage.destroy(b"inexistent")?;
    storage.open(b"", b"sid")?;
    let data = read(&storage, "id")?;
    let other_data = read(&storage, "other_id")?;
    storage.close()?;

    assert_eq!("data", data);
    assert_eq!("other_data", other_data);
    Ok(())
}

#[test]
fn testSessionDestroy() -> TestResult {
    let pdo = memory_sqlite_pdo()?;
    let storage = handler(pdo.clone(), Options::default())?;

    storage.open(b"", b"sid")?;
    read(&storage, "id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;
    assert_eq!(1, count(&pdo)?);

    storage.open(b"", b"sid")?;
    read(&storage, "id")?;
    storage.destroy(b"id")?;
    storage.close()?;
    assert_eq!(0, count(&pdo)?);

    storage.open(b"", b"sid")?;
    let data = read(&storage, "id")?;
    storage.close()?;
    assert_eq!("", data, "Destroyed session returns empty string");
    Ok(())
}

#[test]
fn testUpdateTimestampWithEmptyDataDoesNotReviveExpiredSession() -> TestResult {
    let pdo = memory_sqlite_pdo()?;
    let storage = handler(pdo.clone(), Options::default())?;

    storage.open(b"", b"sid")?;
    read(&storage, "id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;
    pdo.exec(&format!(
        "UPDATE sessions SET sess_lifetime = {}",
        time() - 1
    ))?;

    storage.open(b"", b"sid")?;
    assert_eq!(
        "",
        read(&storage, "id")?,
        "Expired session returns empty string"
    );
    assert!(storage.update_timestamp(b"id", b"")?);
    storage.close()?;

    storage.open(b"", b"sid")?;
    let data = read(&storage, "id")?;
    storage.close()?;
    assert_eq!(
        "", data,
        "Expired session is not revived by updateTimestamp()"
    );
    Ok(())
}

#[test]
fn testSessionGC() -> TestResult {
    let previous_life_time = ini_set("gc_maxlifetime", "1000").unwrap_or_default();
    let pdo = memory_sqlite_pdo()?;
    let storage = handler(pdo.clone(), Options::default())?;

    storage.open(b"", b"sid")?;
    read(&storage, "id")?;
    storage.write(b"id", b"data")?;
    storage.close()?;

    storage.open(b"", b"sid")?;
    read(&storage, "gc_id")?;
    ini_set("gc_maxlifetime", "-1"); // test that you can set lifetime of a session after it has been read
    storage.write(b"gc_id", b"data")?;
    storage.close()?;
    assert_eq!(2, count(&pdo)?, "No session pruned because gc not called");

    storage.open(b"", b"sid")?;
    let data = read(&storage, "gc_id")?;
    storage.gc(-1)?;
    storage.close()?;

    ini_set("gc_maxlifetime", previous_life_time);

    assert_eq!(
        "", data,
        "Session already considered garbage, so not returning data even if it is not pruned yet"
    );
    assert_eq!(1, count(&pdo)?, "Expired session is pruned");
    Ok(())
}

#[test]
fn testGetConnection() -> TestResult {
    let storage = handler(memory_sqlite_pdo()?, Options::default())?;
    assert_eq!("sqlite", storage.get_connection()?.driver_name());
    Ok(())
}

#[test]
fn testGetConnectionConnectsIfNeeded() -> TestResult {
    let storage = PdoSessionHandler::new(
        PdoOrDsn::Dsn("sqlite::memory:".to_owned()),
        Options::default(),
    )?;
    assert_eq!("sqlite", storage.get_connection()?.driver_name());
    Ok(())
}

#[rstest]
#[case::mysql(
    "mysql://localhost/test",
    "mysql:host=localhost;dbname=test;",
    None,
    None
)]
#[case::mysql_charset(
    "mysql://localhost/test?charset=utf8mb4",
    "mysql:charset=utf8mb4;host=localhost;dbname=test;",
    None,
    None
)]
#[case::mysql_unix_socket(
    "mysql://localhost/test?unix_socket=socket.sock&charset=utf8mb4",
    "mysql:charset=utf8mb4;unix_socket=socket.sock;dbname=test;",
    None,
    None
)]
#[case::mysql_port(
    "mysql://localhost:56/test",
    "mysql:host=localhost;port=56;dbname=test;",
    None,
    None
)]
#[case::mysql2_credentials(
    "mysql2://root:pwd@localhost/test",
    "mysql:host=localhost;dbname=test;",
    Some("root"),
    Some("pwd")
)]
#[case::postgres(
    "postgres://localhost/test",
    "pgsql:host=localhost;dbname=test;",
    None,
    None
)]
#[case::postgresql_port(
    "postgresql://localhost:5634/test",
    "pgsql:host=localhost;port=5634;dbname=test;",
    None,
    None
)]
#[case::postgres_credentials(
    "postgres://root:pwd@localhost/test",
    "pgsql:host=localhost;dbname=test;",
    Some("root"),
    Some("pwd")
)]
#[case::postgresql_ssl(
    "postgresql://localhost/test?serverVersion=16&charset=utf8&sslmode=verify-full&sslrootcert=/ca.pem",
    "pgsql:host=localhost;dbname=test;sslmode=verify-full;sslrootcert=/ca.pem;",
    None,
    None
)]
#[case::pgsql_ssl_files(
    "pgsql://localhost/test?sslmode=require&sslcert=/cert.pem&sslkey=/key.pem&sslcrl=/crl.pem&gssencmode=disable",
    "pgsql:host=localhost;dbname=test;sslmode=require;sslcert=/cert.pem;sslkey=/key.pem;sslcrl=/crl.pem;gssencmode=disable;",
    None,
    None
)]
#[case::mysql_ssl_mode(
    "mysql://localhost/test?sslmode=require",
    "mysql:host=localhost;dbname=test;",
    None,
    None
)]
#[case::sqlite_relative_path("sqlite://localhost/tmp/test", "sqlite:tmp/test", None, None)]
#[case::sqlite_absolute_path("sqlite://localhost//tmp/test", "sqlite:/tmp/test", None, None)]
#[case::sqlite_relative_path_without_host("sqlite:///tmp/test", "sqlite:tmp/test", None, None)]
#[case::sqlite_absolute_path_without_host("sqlite3:////tmp/test", "sqlite:/tmp/test", None, None)]
#[case::sqlite_memory("sqlite://localhost/:memory:", "sqlite::memory:", None, None)]
#[case::mssql(
    "mssql://localhost/test",
    "sqlsrv:server=localhost;Database=test",
    None,
    None
)]
#[case::mssql_port(
    "mssql://localhost:56/test",
    "sqlsrv:server=localhost,56;Database=test",
    None,
    None
)]
fn testUrlDsn(
    #[case] url: &str,
    #[case] expected_dsn: &str,
    #[case] expected_user: Option<&str>,
    #[case] expected_password: Option<&str>,
) -> TestResult {
    let storage = PdoSessionHandler::new(PdoOrDsn::Dsn(url.to_owned()), Options::default())?;
    assert_eq!(Some(expected_dsn), storage.dsn());
    if let Some(expected_user) = expected_user {
        assert_eq!(Some(expected_user.to_owned()), storage.username());
    }
    if let Some(expected_password) = expected_password {
        assert_eq!(Some(expected_password.to_owned()), storage.password());
    }
    Ok(())
}

fn empty_schema() -> Result<Schema, Box<dyn std::error::Error>> {
    Ok(Schema::new(Vec::new(), Vec::new(), None, &[])?)
}

#[test]
fn testConfigureSchemaDifferentDatabase() -> TestResult {
    let pdo_session_handler = handler(memory_sqlite_pdo()?, Options::default())?;
    let schema = pdo_session_handler.configure_schema(empty_schema()?, Some(&|_| false))?;
    assert!(!schema.has_table("sessions"));
    Ok(())
}

#[test]
fn testConfigureSchemaSameDatabase() -> TestResult {
    let pdo_session_handler = handler(memory_sqlite_pdo()?, Options::default())?;
    let schema = pdo_session_handler.configure_schema(empty_schema()?, Some(&|_| true))?;
    assert!(schema.has_table("sessions"));
    Ok(())
}

#[test]
fn testConfigureSchemaTableExistsPdo() -> TestResult {
    let schema = empty_schema()?
        .edit()
        .add_table(Table::new("sessions")?)
        .create()?;
    let pdo_session_handler = handler(memory_sqlite_pdo()?, Options::default())?;
    let schema = pdo_session_handler.configure_schema(schema, Some(&|_| true))?;
    let table = schema.get_table("sessions")?;
    assert!(
        table.get_columns().is_empty(),
        "The table was not overwritten"
    );
    Ok(())
}

#[test]
fn testTtl() -> TestResult {
    for ttl in [Ttl::Seconds(60), Ttl::Callback(Arc::new(|| 60))] {
        let pdo = memory_sqlite_pdo()?;
        let storage = handler(
            pdo.clone(),
            Options {
                ttl: Some(ttl),
                ..Options::default()
            },
        )?;

        storage.open(b"", b"sid")?;
        read(&storage, "id")?;
        storage.write(b"id", b"data")?;
        storage.close()?;

        let lifetime = php2rs_compatibility_tools::value::numeric::int_cast(
            &pdo.query_column("SELECT sess_lifetime FROM sessions")?,
        );
        assert!((time() + 60 - lifetime).abs() <= 5);
    }
    Ok(())
}

#[test]
fn testSqlsrvDataBindingUsesStream() -> TestResult {
    let merge = StatementMock::new();
    let selects = StatementMock::new();
    let merges = merge.clone();
    let pdo = MockPdo::new(
        "sqlsrv",
        Some("10"),
        Arc::new(move |statement| {
            if statement.starts_with("MERGE") {
                merges.clone()
            } else {
                selects.clone()
            }
        }),
    );

    let storage = PdoSessionHandler::new(
        PdoOrDsn::Pdo(Arc::new(pdo)),
        Options {
            lock_mode: LOCK_NONE,
            ..Options::default()
        },
    )?;
    storage.open(b"", b"sid")?;
    read(&storage, "id")?;
    storage.write(b"id", b"test_data")?;
    storage.close()?;

    for position in [3, 6] {
        let (data, param_type) = merge.bound(&Key::Int(position)).ok_or("not bound")?;
        let Value::Resource(stream) = data else {
            return Err("not a resource".into());
        };
        assert_eq!(PARAM_LOB, param_type);
        php2rs_compatibility_tools::value::stream::rewind(&stream)?;
        assert_eq!(
            Some(PhpString::from("test_data")),
            php2rs_compatibility_tools::value::stream::stream_get_contents(&stream, None, -1)?
        );
    }
    Ok(())
}

#[test]
fn testClear() -> TestResult {
    let pdo = memory_sqlite_pdo()?;
    let storage = handler(pdo.clone(), Options::default())?;

    storage.open(b"", b"sid")?;
    storage.write(b"id1", b"data1")?;
    storage.write(b"id2", b"data2")?;
    storage.close()?;
    assert_eq!(2, count(&pdo)?);

    storage.clear()?;
    assert_eq!(0, count(&pdo)?);
    Ok(())
}
