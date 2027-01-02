//! Upstream: symfony/lock Tests/Store/DoctrineDbalStoreTest.php
//!
//! The tests run one at a time on one SQLite file (`self::$dbFile`), as
//! PHPUnit runs them. The PostgreSQL tests skip without `POSTGRES_HOST`.
//! The MySQL daylight saving time test skips without `MYSQL_HOST`.
//! `testAbortAfterExpiration` is skipped upstream.
//!
//! The PHPUnit doubles of `Connection` are connections with
//! [`ConnectionOverrides`]: the statements, the transaction state and the
//! platform come from the double. The platform stubs answer
//! `getCreateTablesSQL()` with `['create sql stmt']`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_lock::pdo::{Pdo, PdoInterface as _};
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use php2rs_rustfony_lock::store::database_table_trait::TableOptions;
use php2rs_rustfony_lock::store::doctrine_dbal_store::{
    CLASS as STORE, DbalConnOrUrl, DoctrineDbalStore,
};
use php2rs_rustfony_lock::{Exception, Key, php};
use php2rust_doctrine_dbal::cache::ArrayResult;
use php2rust_doctrine_dbal::driver::BoxFuture;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::schema::{DefaultSchemaManagerFactory, Schema, Table};
use php2rust_doctrine_dbal::{
    Configuration, Connection, ConnectionOverrides, DriverManager, Exception as DbalException,
    ParameterTypes, Result as DbalResult, TransactionIsolationLevel,
};
use rstest::rstest;

use crate::abstract_redis_store_test_case::uniqid;
use crate::database_support::{self as db, class_guard};
use crate::mysql_daylight_saving_time_test_trait::{self as mysql_dst, MysqlParams, MysqlStore};
use crate::support::method;
use crate::{
    abstract_store_test_case as base, expiring_store_test_trait as expiring,
    fresh_key_test_trait as fresh,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\DoctrineDbalStoreTest";

/// `getClockDelay()`.
const CLOCK_DELAY: i32 = 1_000_000;

/// `TableNotFoundException::class`.
const TABLE_NOT_FOUND: &str = "Doctrine\\DBAL\\Exception\\TableNotFoundException";

/// `ConnectionLost::class`.
const CONNECTION_LOST: &str = "Doctrine\\DBAL\\Exception\\ConnectionLost";

/// `DeadlockException::class`.
const DEADLOCK: &str = "Doctrine\\DBAL\\Exception\\DeadlockException";

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\DoctrineDbalStoreTest", name)
}

/// Runs a call of the DBAL port, which finishes when it is first polled.
fn poll<F: std::future::Future>(future: F) -> F::Output {
    match std::pin::pin!(future)
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the DBAL call did not finish at once"),
    }
}

/// `$config` with `DefaultSchemaManagerFactory`.
fn dbal_config() -> Configuration {
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));
    config
}

/// `['driver' => 'pdo_sqlite', 'path' => $path]`.
fn sqlite_params(path: &str) -> PhpArray {
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_sqlite"));
    params.insert("path", Value::from(path));
    params
}

/// `new DoctrineDbalStore(DriverManager::getConnection(['driver' =>
/// 'pdo_sqlite', 'path' => $path], $config))`.
fn sqlite_store(path: &str) -> DoctrineDbalStore {
    let conn = DriverManager::get_connection(sqlite_params(path), Some(dbal_config())).unwrap();
    // On a busy disk, the flushes and the journal file can take longer than the TTL of the locks
    execute(&conn, "PRAGMA synchronous = OFF");
    execute(&conn, "PRAGMA journal_mode = MEMORY");
    DoctrineDbalStore::with_connection(DbalConnOrUrl::Connection(Arc::new(conn))).unwrap()
}

/// `$conn->executeStatement($sql)`.
fn execute(conn: &Connection, sql: &str) {
    poll(conn.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap();
}

/// `DriverManager::getConnection(['driver' => 'pdo_sqlite', 'memory' =>
/// true], $config)`.
fn memory() -> Arc<Connection> {
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_sqlite"));
    params.insert("memory", Value::Bool(true));
    Arc::new(DriverManager::get_connection(params, Some(dbal_config())).unwrap())
}

/// `new DoctrineDbalStore($conn, [], $gcProbability)`.
fn store_on(conn: &Arc<Connection>, gc_probability: f64) -> DoctrineDbalStore {
    DoctrineDbalStore::new(
        DbalConnOrUrl::Connection(Arc::clone(conn)),
        TableOptions::default(),
        gc_probability,
        300,
    )
    .unwrap()
}

/// `self::$dbFile`, made and given its table by `setUpBeforeClass()`.
fn db_file() -> &'static str {
    static FILE: OnceLock<String> = OnceLock::new();
    FILE.get_or_init(|| {
        let file = db::tempnam("sf_sqlite_lock");
        sqlite_store(&file).create_table().unwrap();
        file
    })
}

/// The tests of the class, one at a time.
fn setup() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    class_guard(&GUARD)
}

/// `getStore()`.
fn get_store() -> DoctrineDbalStore {
    sqlite_store(db_file())
}

/// Not upstream: a connection with the parameter `async` has to wait, which
/// the store cannot do. It says so, and does not connect to the server.
#[test]
fn an_async_connection_is_refused() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let _runtime = runtime.enter();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let port = server.local_addr().unwrap().port();
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_pgsql"));
    params.insert("host", Value::from("127.0.0.1"));
    params.insert("port", Value::Int(port.into()));
    params.insert("async", Value::Bool(true));
    let conn = DriverManager::get_connection(params, Some(dbal_config())).unwrap();
    let store =
        DoctrineDbalStore::with_connection(DbalConnOrUrl::Connection(Arc::new(conn))).unwrap();

    let error = store.create_table().unwrap_err();

    assert!(
        error
            .to_string()
            .contains("a synchronous call cannot wait for the database"),
        "{error}"
    );
    assert_eq!(
        server.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn testSave() {
    let _guard = setup();
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let _guard = setup();
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let _guard = setup();
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let _guard = setup();
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    let _guard = setup();
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let _guard = setup();
    base::delete_isolated(&get_store(), CLASS);
}

#[test]
fn testExpiration() {
    let _guard = setup();
    expiring::expiration(&get_store(), CLOCK_DELAY);
}

#[test]
fn testRefreshLock() {
    let _guard = setup();
    expiring::refresh_lock(&get_store(), CLOCK_DELAY);
}

#[test]
fn testSetExpiration() {
    let _guard = setup();
    expiring::set_expiration(&get_store());
}

#[test]
fn testExpiredLockCleaned() {
    let _guard = setup();
    expiring::expired_lock_cleaned(&get_store(), CLASS);
}

/// `provideDsnWithSQLite()`: two files, and memory.
#[test]
fn testDsnWithSQLite() {
    let db_file = db::tempnam("sf_sqlite_cache");
    let cases = [
        (
            format!("sqlite://localhost/{db_file}1"),
            Some(format!("{db_file}1")),
        ),
        (
            format!("sqlite3:///{db_file}3"),
            Some(format!("{db_file}3")),
        ),
        ("sqlite://localhost/:memory:".to_owned(), None),
    ];
    for (dsn, file) in cases {
        let key = Key::new(test_method("testDsnWithSQLite"));
        let result = DoctrineDbalStore::with_connection(DbalConnOrUrl::Url(dsn.clone()))
            .and_then(|store| store.save(&key).and_then(|()| store.exists(&key)));
        if let Some(file) = file {
            let _ = std::fs::remove_file(file);
        }
        assert!(result.unwrap(), "{dsn}");
    }
    let _ = std::fs::remove_file(db_file);
}

#[test]
fn testDsnWithPostgreSQL() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();

    let key = Key::new(test_method("testDsnWithPostgreSQL"));
    let result = DoctrineDbalStore::with_connection(DbalConnOrUrl::Url(format!(
        "pgsql://postgres:password@{host}"
    )))
    .and_then(|store| store.save(&key).and_then(|()| store.exists(&key)));

    let pdo = Pdo::new(
        &format!("pgsql:host={host};user=postgres;password=password"),
        None,
        None,
    )
    .unwrap();
    pdo.exec("DROP TABLE IF EXISTS lock_keys").unwrap();
    assert!(result.unwrap());
}

/// `DriverManager::getConnection(['driver' => 'pdo_pgsql', 'host' =>
/// $host, 'user' => 'postgres', 'password' => 'password'], $config)`.
fn postgres_connection(host: &str) -> Arc<Connection> {
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_pgsql"));
    params.insert("host", Value::from(host));
    params.insert("user", Value::from("postgres"));
    params.insert("password", Value::from("password"));
    Arc::new(DriverManager::get_connection(params, Some(dbal_config())).unwrap())
}

/// The `finally` block of the PostgreSQL tests, run when the test ends or
/// fails: roll back, and drop the table.
struct PostgresFinally<'a>(&'a Connection);

impl Drop for PostgresFinally<'_> {
    fn drop(&mut self) {
        if self.0.is_transaction_active() {
            let _ = poll(self.0.roll_back());
        }
        let _ = poll(self.0.execute_statement(
            "DROP TABLE IF EXISTS lock_keys",
            &PhpArray::new(),
            &ParameterTypes::new(),
        ));
    }
}

#[test]
fn testSaveDoesNotAbortSurroundingPostgresTransactionOnLockContention() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();

    let conn = postgres_connection(&host);
    let resource = uniqid(&test_method(
        "testSaveDoesNotAbortSurroundingPostgresTransactionOnLockContention",
    ));

    let run = || {
        let store =
            DoctrineDbalStore::with_connection(DbalConnOrUrl::Connection(Arc::clone(&conn)))
                .unwrap();
        store.create_table().unwrap();

        let owner = Key::new(&resource);
        store.save(&owner).unwrap();

        poll(conn.begin_transaction()).unwrap();

        let contender = Key::new(&resource);
        let e = store
            .save(&contender)
            .expect_err("LockConflictedException was expected.");
        assert!(e.is_conflicted(), "{e:?}");

        assert_eq!(
            Some(Value::from("alive")),
            poll(conn.fetch_one("SELECT 'alive'", &PhpArray::new(), &ParameterTypes::new()))
                .unwrap(),
            "The surrounding transaction must remain usable after a lock conflict."
        );
        poll(conn.roll_back()).unwrap();
    };
    let _finally = PostgresFinally(&conn);
    run();
}

#[test]
fn testSavePostgresRefreshesSameKeyInsideTransaction() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();

    let conn = postgres_connection(&host);

    let run = || {
        let store =
            DoctrineDbalStore::with_connection(DbalConnOrUrl::Connection(Arc::clone(&conn)))
                .unwrap();
        store.create_table().unwrap();

        let key = Key::new(uniqid(&test_method(
            "testSavePostgresRefreshesSameKeyInsideTransaction",
        )));
        store.save(&key).unwrap();

        poll(conn.begin_transaction()).unwrap();
        store.save(&key).unwrap();
        assert!(store.exists(&key).unwrap());
        poll(conn.roll_back()).unwrap();
    };
    let _finally = PostgresFinally(&conn);
    run();
}

/// `createStub($platform)`: a subclass of the platform with
/// `getCreateTablesSQL()` giving `['create sql stmt']`. The methods
/// `AbstractPlatform` declares abstract answer as a PHPUnit stub answers
/// an unconfigured call (an empty string).
struct PlatformStub {
    class: &'static str,
}

macro_rules! declarations {
    ($($name:ident),*) => {
        $(
            fn $name(&self, _column: &PhpArray) -> Result<PhpString, DbalException> {
                Ok(PhpString::from(""))
            }
        )*
    };
}

impl AbstractPlatform for PlatformStub {
    fn class(&self) -> &str {
        self.class
    }

    declarations!(
        get_boolean_type_declaration_sql,
        get_integer_type_declaration_sql,
        get_big_int_type_declaration_sql,
        get_small_int_type_declaration_sql,
        get_clob_type_declaration_sql,
        get_blob_type_declaration_sql,
        get_date_time_type_declaration_sql,
        get_date_type_declaration_sql,
        get_time_type_declaration_sql
    );

    fn get_current_database_expression(&self) -> Result<String, DbalException> {
        Ok(String::new())
    }

    fn get_set_transaction_isolation_sql(
        &self,
        _level: TransactionIsolationLevel,
    ) -> Result<String, DbalException> {
        Ok(String::new())
    }

    fn get_create_tables_sql(&self, _tables: &[Table]) -> Result<Vec<String>, DbalException> {
        Ok(vec!["create sql stmt".to_owned()])
    }
}

/// `createStub(PostgreSQLPlatform::class)` and the other platforms, named
/// as the subclass of the platform that PHPUnit makes.
const POSTGRESQL: &str = "PostgreSQLPlatform_Stub";
const SQLITE: &str = "SQLitePlatform_Stub";
const SQLSERVER: &str = "SQLServerPlatform_Stub";
const ORACLE: &str = "OraclePlatform_Stub";
const MYSQL: &str = "AbstractMySQLPlatform_Stub";
const ABSTRACT: &str = "AbstractPlatform_Stub";

/// What a call of the mock's `executeStatement()` checks and gives.
enum Expect {
    /// `$this->stringContains($text)`.
    Contains(&'static str),
    /// `$this->matches($text)`.
    Matches(&'static str),
}

/// What the call gives: rows, or the exception it throws.
enum Return {
    Rows(i64),
    Throw(&'static str),
}

/// `createMock(Connection::class)`: `executeStatement()` takes its
/// `$series` in order (then gives 1), `isTransactionActive()` gives the
/// value, and `getDatabasePlatform()` the stub. It counts the calls.
struct ConnectionMock {
    series: Mutex<VecDeque<(Expect, Return)>>,
    statements: Mutex<Vec<String>>,
    transaction_active: bool,
    platform: PlatformStub,
    platform_calls: Mutex<usize>,
}

impl ConnectionMock {
    fn new(
        series: Vec<(Expect, Return)>,
        transaction_active: bool,
        platform: &'static str,
    ) -> Arc<Self> {
        Arc::new(Self {
            series: Mutex::new(series.into()),
            statements: Mutex::new(Vec::new()),
            transaction_active,
            platform: PlatformStub { class: platform },
            platform_calls: Mutex::new(0),
        })
    }

    /// `new DoctrineDbalStore($conn, [], $gcProbability)` over the mock.
    fn store(self: &Arc<Self>, gc_probability: f64) -> DoctrineDbalStore {
        let conn = Connection::with_overrides(
            sqlite_params(":memory:"),
            Arc::new(php2rust_doctrine_dbal::driver::pdo_sqlite::Driver),
            None,
            Arc::clone(self) as Arc<dyn ConnectionOverrides>,
        );
        DoctrineDbalStore::new(
            DbalConnOrUrl::Connection(Arc::new(conn)),
            TableOptions::default(),
            gc_probability,
            300,
        )
        .unwrap()
    }

    fn statements(&self) -> Vec<String> {
        self.statements.lock().unwrap().clone()
    }
}

impl ConnectionOverrides for ConnectionMock {
    fn execute_query<'c, 'a>(
        &'a self,
        connection: &'c Connection,
        sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<DbalResult<'c>, DbalException>>>
    where
        'c: 'a,
    {
        self.statements.lock().unwrap().push(sql.to_owned());
        // `rowCount()` and `fetchOne()` are 1
        let rows = ArrayResult::new(
            vec![PhpString::from("1")],
            vec![PhpArray::list([Value::Int(1)])],
        );
        Some(Box::pin(async move {
            Ok(DbalResult::new(Box::new(rows), connection))
        }))
    }

    fn execute_statement<'a>(
        &'a self,
        _connection: &'a Connection,
        sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        // `createSavepoint()`, `releaseSavepoint()` and `rollbackSavepoint()` are mocked methods of their own
        if sql.contains("SAVEPOINT") {
            return Some(Box::pin(async { Ok(0) }));
        }
        self.statements.lock().unwrap().push(sql.to_owned());
        let next = self.series.lock().unwrap().pop_front();
        let result = match next {
            Some((expect, ret)) => {
                match expect {
                    Expect::Contains(text) => assert!(sql.contains(text), "{sql}"),
                    Expect::Matches(text) => assert_eq!(text, sql),
                }
                match ret {
                    Return::Rows(rows) => Ok(rows),
                    Return::Throw(class) => Err(DbalException::new(class, "")),
                }
            }
            None => Ok(1),
        };
        Some(Box::pin(async move { result }))
    }

    fn get_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<
        BoxFuture<'a, Result<&'a (dyn AbstractPlatform + Send + Sync + 'static), DbalException>>,
    > {
        *self.platform_calls.lock().unwrap() += 1;
        let platform: &(dyn AbstractPlatform + Send + Sync + 'static) = &self.platform;
        Some(Box::pin(async move { Ok(platform) }))
    }

    fn is_transaction_active(&self, _connection: &Connection) -> Option<bool> {
        Some(self.transaction_active)
    }
}

/// The `$series` of the table creation tests: a `TableNotFoundException`
/// on the INSERT, the CREATE, and the INSERT again.
fn create_series() -> Vec<(Expect, Return)> {
    vec![
        (
            Expect::Contains("INSERT INTO"),
            Return::Throw(TABLE_NOT_FOUND),
        ),
        (Expect::Matches("create sql stmt"), Return::Rows(1)),
        (Expect::Contains("INSERT INTO"), Return::Rows(1)),
    ]
}

/// `providePlatforms()`.
#[test]
fn testCreatesTableInTransaction() {
    for platform in [POSTGRESQL, SQLITE, SQLSERVER] {
        let conn = ConnectionMock::new(create_series(), true, platform);
        let store = conn.store(0.01);

        let key = Key::new(test_method("testCreatesTableInTransaction"));
        store.save(&key).unwrap();

        assert!(
            conn.statements().len() >= 3,
            "{platform}: {:?}",
            conn.statements()
        );
        assert!(conn.series.lock().unwrap().is_empty(), "{platform}");
    }
}

#[test]
fn testTableCreationInTransactionNotSupported() {
    let conn = ConnectionMock::new(
        vec![
            (
                Expect::Contains("INSERT INTO"),
                Return::Throw(TABLE_NOT_FOUND),
            ),
            (Expect::Contains("INSERT INTO"), Return::Rows(1)),
        ],
        true,
        ABSTRACT,
    );
    let store = conn.store(0.01);

    let key = Key::new(test_method("testTableCreationInTransactionNotSupported"));
    store.save(&key).unwrap();

    assert!(conn.statements().len() >= 2, "{:?}", conn.statements());
    assert!(conn.series.lock().unwrap().is_empty());
    assert!(*conn.platform_calls.lock().unwrap() >= 2);
}

#[test]
fn testCreatesTableOutsideTransaction() {
    let conn = ConnectionMock::new(create_series(), false, ABSTRACT);
    let store = conn.store(0.01);

    let key = Key::new(test_method("testCreatesTableOutsideTransaction"));
    store.save(&key).unwrap();

    assert!(conn.statements().len() >= 3, "{:?}", conn.statements());
    assert!(conn.series.lock().unwrap().is_empty());
}

/// PHP's check is that the DSN is not in the exception's trace; a Rust
/// error has no trace, so the check is on the error itself.
#[test]
fn testDsnIsNotExposedInTrace() {
    let e = DoctrineDbalStore::new(
        DbalConnOrUrl::Url("pgsql://user:s3cr3t@localhost/db".to_owned()),
        TableOptions::default(),
        2.0,
        300,
    )
    .expect_err("An exception should have been thrown.");
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert!(!format!("{e:?}").contains("s3cr3t"), "{e:?}");
}

/// `createStub(Connection::class)`: a connection the test never uses.
fn connection_stub() -> DoctrineDbalStore {
    ConnectionMock::new(Vec::new(), false, ABSTRACT).store(0.01)
}

/// `new Schema()`.
fn empty_schema() -> Schema {
    Schema::new(Vec::new(), Vec::new(), None, &[]).unwrap()
}

#[test]
fn testConfigureSchemaDifferentDatabase() {
    let dbal_store = connection_stub();
    let schema = dbal_store
        .configure_schema(empty_schema(), |_| false)
        .unwrap();
    assert!(!schema.has_table("lock_keys"));
}

#[test]
fn testConfigureSchemaSameDatabase() {
    let dbal_store = connection_stub();
    let schema = dbal_store
        .configure_schema(empty_schema(), |_| true)
        .unwrap();
    assert!(schema.has_table("lock_keys"));
}

#[test]
fn testConfigureSchemaTableExists() {
    let schema = empty_schema()
        .edit()
        .add_table(Table::new("lock_keys").unwrap())
        .create()
        .unwrap();

    let dbal_store = connection_stub();
    let schema = dbal_store.configure_schema(schema, |_| true).unwrap();
    let table = schema.get_table("lock_keys").unwrap();
    assert!(
        table.get_columns().is_empty(),
        "The table was not overwritten"
    );
}

/// `provideIntegerExpirationPlatforms()`.
#[rstest]
#[case::mysql(MYSQL, "CEIL(UNIX_TIMESTAMP() + MICROSECOND(NOW(6)) / 1e6")]
#[case::postgre_sql(
    POSTGRESQL,
    "CEIL(CAST(EXTRACT(epoch FROM statement_timestamp()) AS DOUBLE PRECISION)"
)]
#[case::oracle(
    ORACLE,
    "CEIL((TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp)"
)]
#[case::sql_server(
    SQLSERVER,
    "CEILING(CAST(DATEDIFF_BIG(ms, '1970-01-01', SYSUTCDATETIME()) AS FLOAT) / 1000.0"
)]
fn testExpirationIsRoundedUpToTheNextSecond(
    #[case] platform: &'static str,
    #[case] expiration: &str,
) {
    let conn = ConnectionMock::new(Vec::new(), false, platform);
    let store = conn.store(0.0);
    let key = Key::new(test_method("testExpirationIsRoundedUpToTheNextSecond"));
    store.save(&key).unwrap();
    store.put_off_expiration(&key, 300.0).unwrap();

    let queries = conn.statements();
    assert_eq!(2, queries.len(), "{queries:?}");
    assert!(
        queries[0].contains(&format!("VALUES (?, ?, {expiration} + 300)")),
        "{queries:?}"
    );
    assert!(
        queries[1].contains(&format!("SET key_expiration = {expiration} + 300)")),
        "{queries:?}"
    );
}

#[test]
fn testPostgreSqlClockIsTheTimeOfTheStatement() {
    let conn = ConnectionMock::new(Vec::new(), false, POSTGRESQL);
    let store = conn.store(1.0);
    let key = Key::new(test_method("testPostgreSqlClockIsTheTimeOfTheStatement"));
    store.save(&key).unwrap();
    store.put_off_expiration(&key, 300.0).unwrap();
    store.exists(&key).unwrap();

    let queries = conn.statements();
    assert_eq!(4, queries.len(), "{queries:?}");
    for sql in &queries {
        assert!(
            sql.contains("EXTRACT(epoch FROM statement_timestamp())"),
            "{sql}"
        );
        assert!(!sql.to_lowercase().contains("now()"), "{sql}");
    }
}

#[test]
fn testOracleClockCountsTheTimeOfDayOnce() {
    let conn = ConnectionMock::new(Vec::new(), false, ORACLE);
    let store = conn.store(0.0);
    store
        .save(&Key::new(test_method(
            "testOracleClockCountsTheTimeOfDayOnce",
        )))
        .unwrap();

    let statements = conn.statements();
    assert_eq!(1, statements.len(), "{statements:?}");
    assert!(
        statements[0].contains("VALUES (?, ?, CEIL((TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp) + 300)"),
        "{statements:?}"
    );
}

#[test]
fn testPutOffExpirationKeepsTheFractionalPartOfTheTtl() {
    let _guard = setup();
    let conn = Arc::new(
        DriverManager::get_connection(sqlite_params(db_file()), Some(dbal_config())).unwrap(),
    );
    let key = Key::new(test_method(
        "testPutOffExpirationKeepsTheFractionalPartOfTheTtl",
    ));
    let store =
        DoctrineDbalStore::with_connection(DbalConnOrUrl::Connection(Arc::clone(&conn))).unwrap();

    store.save(&key).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    store.put_off_expiration(&key, 1.9).unwrap();

    let token = key
        .get_state("Symfony\\Component\\Lock\\Store\\DoctrineDbalStore")
        .unwrap();
    let expiration = poll(conn.fetch_one(
        "SELECT key_expiration FROM lock_keys WHERE key_token = ?",
        &PhpArray::list([token]),
        &ParameterTypes::new(),
    ))
    .unwrap()
    .unwrap();
    let expiration: f64 = expiration
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .parse()
        .unwrap();
    assert!(expiration > now + 1.5, "{expiration} {now}");
}

/// `DriverManager::getConnection(['driver' => 'pdo_mysql'] + $params,
/// $config)`.
fn mysql_connection(params: &MysqlParams) -> Arc<Connection> {
    let mut connection_params = PhpArray::new();
    connection_params.insert("driver", Value::from("pdo_mysql"));
    connection_params.insert("host", Value::from(params.host.as_str()));
    connection_params.insert("user", Value::from(params.user.as_str()));
    connection_params.insert("password", Value::from(params.password.as_str()));
    connection_params.insert("dbname", Value::from(params.dbname));
    Arc::new(DriverManager::get_connection(connection_params, Some(dbal_config())).unwrap())
}

/// `createMysqlStore()`: `new DoctrineDbalStore($conn, [], 0.0)` and
/// `$conn->executeStatement(...)`.
fn create_mysql_store(params: &MysqlParams) -> MysqlStore {
    let conn = mysql_connection(params);
    let store = DoctrineDbalStore::new(
        DbalConnOrUrl::Connection(Arc::clone(&conn)),
        TableOptions::default(),
        0.0,
        300,
    )
    .unwrap();
    (
        Box::new(store),
        Box::new(move |sql: &str| {
            poll(conn.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap();
        }),
    )
}

#[test]
fn testMysqlLockSurvivesDaylightSavingTimeChange() {
    mysql_dst::mysql_lock_survives_daylight_saving_time_change(&create_mysql_store);
}

#[test]
fn testExistsOnFreshKeyDoesNotCreateState() {
    let _guard = setup();
    fresh::exists_on_fresh_key_does_not_create_state(&get_store());
}

#[test]
fn testDeleteOnFreshKeyDoesNotCreateState() {
    let _guard = setup();
    fresh::delete_on_fresh_key_does_not_create_state(&get_store());
}

#[test]
fn testPutOffExpirationOnFreshKeyThrows() {
    let _guard = setup();
    expiring::put_off_expiration_on_fresh_key_throws(&get_store(), CLASS);
}

#[test]
fn testCloseClosesTheConnection() {
    let _guard = setup();
    let store = DoctrineDbalStore::with_connection(DbalConnOrUrl::Url(format!(
        "sqlite://localhost/{}",
        db_file()
    )))
    .unwrap();
    let conn = Arc::clone(store.connection());
    let key = Key::new(test_method("testCloseClosesTheConnection"));
    store.save(&key).unwrap();
    assert!(conn.is_connected());

    store.close();
    assert!(!conn.is_connected());

    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testCloseKeepsAnInjectedConnection() {
    let _guard = setup();
    let store = get_store();
    let conn = Arc::clone(store.connection());
    let key = Key::new(test_method("testCloseKeepsAnInjectedConnection"));
    store.save(&key).unwrap();

    store.close();

    assert!(conn.is_connected());
    store.delete(&key).unwrap();
}

#[test]
fn testRefreshDoesNotTakeOverTheExpiredLockOfAnotherOwner() {
    let connection = memory();
    let store = store_on(&connection, 0.01);
    let resource = test_method("testRefreshDoesNotTakeOverTheExpiredLockOfAnotherOwner");
    let key = Key::new(&resource);
    let other = Key::new(&resource);
    store.save(&key).unwrap();
    execute(&connection, "UPDATE lock_keys SET key_expiration = 0");
    store.save(&other).unwrap();
    execute(&connection, "UPDATE lock_keys SET key_expiration = 0");

    let e = store.put_off_expiration(&key, 30.0).unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");
}

#[test]
fn testRefreshAnExpiredLockThatNobodyElseAcquired() {
    let connection = memory();
    let store = store_on(&connection, 0.01);
    let key = Key::new(test_method(
        "testRefreshAnExpiredLockThatNobodyElseAcquired",
    ));
    store.save(&key).unwrap();
    execute(&connection, "UPDATE lock_keys SET key_expiration = 0");
    assert!(!store.exists(&key).unwrap());

    store.put_off_expiration(&key, 30.0).unwrap();

    assert!(store.exists(&key).unwrap());
}

/// `provideKeyNamesThatAreHashed()`.
#[rstest]
#[case::uppercase("Report")]
#[case::longer_than_64_chars(&"a".repeat(65))]
fn testKeyNamedAfterTheHashOfAnotherKeyIsADifferentLock(#[case] resource: &str) {
    let _guard = setup();
    let store = get_store();
    let key = Key::new(resource);
    let hash_key = Key::new(php::sha256_hex(resource.as_bytes()));

    store.save(&key).unwrap();
    store.save(&hash_key).unwrap();

    assert!(store.exists(&key).unwrap());
    assert!(store.exists(&hash_key).unwrap());

    store.delete(&key).unwrap();
    store.delete(&hash_key).unwrap();
}

/// `provideKeyNamesThatPostgreSqlCannotStore()`. Its data set `not UTF-8`
/// is not here: the resource of a [`Key`] is a `String`.
#[test]
fn testKeyNamesThatPostgreSqlCannotStore() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();
    let conn = postgres_connection(&host);
    let _finally = PostgresFinally(&conn);
    let store = store_on(&conn, 0.01);
    store.create_table().unwrap();

    let keys = ["report\0a", "report\0b"].map(Key::new);
    for key in &keys {
        store.save(key).unwrap();
    }

    for key in &keys {
        assert!(store.exists(key).unwrap(), "{key:?}");
    }
}

/// The key names of the test, without `"caf\xE9"`: the resource of a
/// [`Key`] is a `String`.
#[test]
fn testMysqlKeyNamesThatTheCollationComparesAsEqualAreDifferentLocks() {
    db::with_mysql_database("symfony_lock_test", |params| {
        let (store, _) = create_mysql_store(params);

        let keys = ["report", "Report", "cafe", "café"].map(Key::new);
        for key in &keys {
            store.save(key).unwrap();
        }

        for key in &keys {
            assert!(store.exists(key).unwrap(), "{key:?}");
        }
    });
}

#[test]
fn testSaveCreatesTheTableInsidePostgresTransaction() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();
    let conn = postgres_connection(&host);
    execute(&conn, "DROP TABLE IF EXISTS lock_keys");
    let _finally = PostgresFinally(&conn);
    let store = store_on(&conn, 0.01);

    poll(conn.begin_transaction()).unwrap();
    let key = Key::new(uniqid(&test_method(
        "testSaveCreatesTheTableInsidePostgresTransaction",
    )));
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    assert_eq!(
        Some(Value::from("alive")),
        poll(conn.fetch_one("SELECT 'alive'", &PhpArray::new(), &ParameterTypes::new())).unwrap()
    );
    poll(conn.commit()).unwrap();

    assert!(store.exists(&key).unwrap());
}

/// `new class('sqlite://localhost/:memory:') extends DoctrineDbalStore`:
/// another process creates the table at the same time, so the `CREATE
/// TABLE` runs twice.
#[derive(Default)]
struct ConcurrentCreation {
    creating: AtomicBool,
}

impl ConnectionOverrides for ConcurrentCreation {
    fn execute_statement<'a>(
        &'a self,
        connection: &'a Connection,
        sql: &'a str,
        params: &'a PhpArray,
        types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        if !sql.starts_with("CREATE TABLE") || self.creating.swap(true, Ordering::SeqCst) {
            return None;
        }
        Some(Box::pin(async move {
            connection.execute_statement(sql, params, types).await?;
            let result = connection.execute_statement(sql, params, types).await;
            self.creating.store(false, Ordering::SeqCst);
            result
        }))
    }
}

#[test]
fn testSaveSucceedsWhenTheTableIsCreatedConcurrently() {
    let mut params = PhpArray::new();
    params.insert("memory", Value::Bool(true));
    let store = store_on(
        &Arc::new(Connection::with_overrides(
            params,
            Arc::new(php2rust_doctrine_dbal::driver::pdo_sqlite::Driver),
            Some(dbal_config()),
            Arc::new(ConcurrentCreation::default()),
        )),
        0.01,
    );
    let key = Key::new(test_method(
        "testSaveSucceedsWhenTheTableIsCreatedConcurrently",
    ));

    store.save(&key).unwrap();

    assert!(store.exists(&key).unwrap());
}

#[test]
fn testSaveThrowsTheCreationErrorWhenTheTableCannotBeCreated() {
    let conn = memory();
    execute(&conn, "PRAGMA query_only = 1");
    let store = store_on(&conn, 0.01);

    let e = store
        .save(&Key::new(test_method(
            "testSaveThrowsTheCreationErrorWhenTheTableCannotBeCreated",
        )))
        .unwrap_err();
    assert!(
        e.is_a("Doctrine\\DBAL\\Exception\\ReadOnlyException"),
        "{e:?}"
    );
    assert!(e.message().contains("readonly database"), "{e:?}");
}

#[test]
fn testSaveSucceedsWhenThePruneFailsOutsideATransaction() {
    let conn = memory();
    let store = store_on(&conn, 1.0);
    store.create_table().unwrap();
    execute(
        &conn,
        "INSERT INTO lock_keys VALUES ('expired', 'token', 0)",
    );
    execute(
        &conn,
        "CREATE TRIGGER fail_prune BEFORE DELETE ON lock_keys BEGIN SELECT RAISE(ABORT, 'Prune failed'); END",
    );
    let key = Key::new(test_method(
        "testSaveSucceedsWhenThePruneFailsOutsideATransaction",
    ));

    store.save(&key).unwrap();

    assert!(store.exists(&key).unwrap());
}

/// The connection of
/// `testSaveThrowsWhenThePruneLosesTheConnectionInsideATransaction`: the
/// statement without parameters loses the connection, which ends the
/// transaction.
struct PruneLosesConnection {
    transaction_active: AtomicBool,
    platform: PlatformStub,
}

impl ConnectionOverrides for PruneLosesConnection {
    fn execute_statement<'a>(
        &'a self,
        _connection: &'a Connection,
        _sql: &'a str,
        params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        let result = if params.is_empty() {
            self.transaction_active.store(false, Ordering::SeqCst);
            Err(DbalException::new(CONNECTION_LOST, ""))
        } else {
            Ok(1)
        };
        Some(Box::pin(async move { result }))
    }

    fn get_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<
        BoxFuture<'a, Result<&'a (dyn AbstractPlatform + Send + Sync + 'static), DbalException>>,
    > {
        let platform: &(dyn AbstractPlatform + Send + Sync + 'static) = &self.platform;
        Some(Box::pin(async move { Ok(platform) }))
    }

    fn is_transaction_active(&self, _connection: &Connection) -> Option<bool> {
        Some(self.transaction_active.load(Ordering::SeqCst))
    }
}

/// A store over a connection with these overrides.
fn store_with_overrides(
    overrides: Arc<dyn ConnectionOverrides>,
    gc_probability: f64,
) -> DoctrineDbalStore {
    store_on(
        &Arc::new(Connection::with_overrides(
            sqlite_params(":memory:"),
            Arc::new(php2rust_doctrine_dbal::driver::pdo_sqlite::Driver),
            None,
            overrides,
        )),
        gc_probability,
    )
}

#[test]
fn testSaveThrowsWhenThePruneLosesTheConnectionInsideATransaction() {
    let store = store_with_overrides(
        Arc::new(PruneLosesConnection {
            transaction_active: AtomicBool::new(true),
            platform: PlatformStub { class: MYSQL },
        }),
        1.0,
    );

    let e = store
        .save(&Key::new(test_method(
            "testSaveThrowsWhenThePruneLosesTheConnectionInsideATransaction",
        )))
        .unwrap_err();
    assert!(e.is_a(CONNECTION_LOST), "{e:?}");
}

/// `createDeadlockedConnection($deadlock, $inTransaction)`.
struct DeadlockedConnection {
    in_transaction: bool,
    platform: PlatformStub,
}

impl ConnectionOverrides for DeadlockedConnection {
    fn execute_query<'c, 'a>(
        &'a self,
        _connection: &'c Connection,
        _sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<DbalResult<'c>, DbalException>>>
    where
        'c: 'a,
    {
        Some(Box::pin(async {
            Err(DbalException::new(DEADLOCK, "Deadlock"))
        }))
    }

    fn execute_statement<'a>(
        &'a self,
        _connection: &'a Connection,
        _sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        Some(Box::pin(async {
            Err(DbalException::new(DEADLOCK, "Deadlock"))
        }))
    }

    fn get_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<
        BoxFuture<'a, Result<&'a (dyn AbstractPlatform + Send + Sync + 'static), DbalException>>,
    > {
        let platform: &(dyn AbstractPlatform + Send + Sync + 'static) = &self.platform;
        Some(Box::pin(async move { Ok(platform) }))
    }

    fn is_transaction_active(&self, _connection: &Connection) -> Option<bool> {
        Some(self.in_transaction)
    }
}

fn deadlocked_store(in_transaction: bool) -> DoctrineDbalStore {
    store_with_overrides(
        Arc::new(DeadlockedConnection {
            in_transaction,
            platform: PlatformStub { class: MYSQL },
        }),
        0.01,
    )
}

#[track_caller]
fn assert_deadlock(e: &Exception) {
    assert!(e.is_a(DEADLOCK), "{e:?}");
    assert_eq!("Deadlock", e.message());
}

#[test]
fn testSaveConflictsWhenTheUpdateDeadlocksOutsideATransaction() {
    let e = deadlocked_store(false)
        .save(&Key::new(test_method(
            "testSaveConflictsWhenTheUpdateDeadlocksOutsideATransaction",
        )))
        .expect_err("The save should have failed.");

    assert!(e.is_conflicted(), "{e:?}");
    assert_deadlock(e.previous().unwrap());
}

#[test]
fn testSaveThrowsWhenTheUpdateDeadlocksInsideATransaction() {
    let e = deadlocked_store(true)
        .save(&Key::new(test_method(
            "testSaveThrowsWhenTheUpdateDeadlocksInsideATransaction",
        )))
        .unwrap_err();

    assert_deadlock(&e);
}

#[test]
fn testPutOffExpirationThrowsOnDeadlock() {
    let key = Key::new(test_method("testPutOffExpirationThrowsOnDeadlock"));
    key.set_state(STORE, Value::from("token"));

    let e = deadlocked_store(false)
        .put_off_expiration(&key, 300.0)
        .unwrap_err();

    assert_deadlock(&e);
}

/// `createConnectionLosingTheFirstStatement($platform, $inTransaction)`.
struct ConnectionLosingTheFirstStatement {
    platform: PlatformStub,
    in_transaction: bool,
    lost: AtomicBool,
    insert_lost: AtomicBool,
}

impl ConnectionLosingTheFirstStatement {
    /// `$run($result)`: the first call loses the connection.
    fn run(&self) -> Result<(), DbalException> {
        if self.lost.swap(true, Ordering::SeqCst) {
            Ok(())
        } else {
            Err(DbalException::new(CONNECTION_LOST, ""))
        }
    }
}

impl ConnectionOverrides for ConnectionLosingTheFirstStatement {
    fn execute_query<'c, 'a>(
        &'a self,
        connection: &'c Connection,
        _sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<DbalResult<'c>, DbalException>>>
    where
        'c: 'a,
    {
        // `rowCount()` is 0 and `fetchOne()` gives false after a lost INSERT
        let rows = if self.insert_lost.load(Ordering::SeqCst) {
            Vec::new()
        } else {
            vec![PhpArray::list([Value::Int(1)])]
        };
        let result = self.run().map(|()| {
            DbalResult::new(
                Box::new(ArrayResult::new(vec![PhpString::from("1")], rows)),
                connection,
            )
        });
        Some(Box::pin(async move { result }))
    }

    fn execute_statement<'a>(
        &'a self,
        _connection: &'a Connection,
        _sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        let result = self.run();
        self.insert_lost.store(result.is_err(), Ordering::SeqCst);
        Some(Box::pin(async move { result.map(|()| 1) }))
    }

    fn delete<'a>(
        &'a self,
        _connection: &'a Connection,
        _table: &'a str,
        _criteria: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        let result = self.run().map(|()| 1);
        Some(Box::pin(async move { result }))
    }

    fn get_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<
        BoxFuture<'a, Result<&'a (dyn AbstractPlatform + Send + Sync + 'static), DbalException>>,
    > {
        let platform: &(dyn AbstractPlatform + Send + Sync + 'static) = &self.platform;
        Some(Box::pin(async move { Ok(platform) }))
    }

    fn is_transaction_active(&self, _connection: &Connection) -> Option<bool> {
        Some(self.in_transaction)
    }
}

/// What a store does with the key; whether the result is not `false`.
type Operation = fn(&DoctrineDbalStore, &Key) -> php2rs_rustfony_lock::exception::Result<bool>;

fn save(store: &DoctrineDbalStore, key: &Key) -> php2rs_rustfony_lock::exception::Result<bool> {
    store.save(key).map(|()| true)
}

fn put_off(store: &DoctrineDbalStore, key: &Key) -> php2rs_rustfony_lock::exception::Result<bool> {
    store.put_off_expiration(key, 300.0).map(|()| true)
}

fn delete(store: &DoctrineDbalStore, key: &Key) -> php2rs_rustfony_lock::exception::Result<bool> {
    store.delete(key).map(|()| true)
}

fn exists(store: &DoctrineDbalStore, key: &Key) -> php2rs_rustfony_lock::exception::Result<bool> {
    store.exists(key)
}

fn on_a_lost_connection(
    test: &str,
    platform: &'static str,
    in_transaction: bool,
    operation: Operation,
) -> php2rs_rustfony_lock::exception::Result<bool> {
    let store = store_with_overrides(
        Arc::new(ConnectionLosingTheFirstStatement {
            platform: PlatformStub { class: platform },
            in_transaction,
            lost: AtomicBool::new(false),
            insert_lost: AtomicBool::new(false),
        }),
        0.0,
    );
    let key = Key::new(test_method(test));
    key.set_state(STORE, Value::from("token"));

    operation(&store, &key)
}

/// `provideStatementsOnALostConnection()`.
#[rstest]
#[case::save(MYSQL, save)]
#[case::save_on_postgre_sql(POSTGRESQL, save)]
#[case::put_off_expiration(MYSQL, put_off)]
#[case::delete(MYSQL, delete)]
#[case::exists(MYSQL, exists)]
fn testStatementRunsAgainWhenTheConnectionIsLost(
    #[case] platform: &'static str,
    #[case] operation: Operation,
) {
    assert!(
        on_a_lost_connection(
            "testStatementRunsAgainWhenTheConnectionIsLost",
            platform,
            false,
            operation,
        )
        .unwrap()
    );
}

/// `provideStatementsOnALostConnection()`.
#[rstest]
#[case::save(MYSQL, save)]
#[case::save_on_postgre_sql(POSTGRESQL, save)]
#[case::put_off_expiration(MYSQL, put_off)]
#[case::delete(MYSQL, delete)]
#[case::exists(MYSQL, exists)]
fn testLosingTheConnectionInsideATransactionIsReported(
    #[case] platform: &'static str,
    #[case] operation: Operation,
) {
    let e = on_a_lost_connection(
        "testLosingTheConnectionInsideATransactionIsReported",
        platform,
        true,
        operation,
    )
    .unwrap_err();
    assert!(e.is_a(CONNECTION_LOST), "{e:?}");
}

#[test]
fn testSaveAfterMysqlEndedTheConnection() {
    db::with_mysql_database("symfony_lock_test", |params| {
        let admin = mysql_connection(params);
        let conn = mysql_connection(params);
        let store = store_on(&conn, 0.0);
        store.create_table().unwrap();
        let id = poll(conn.fetch_one(
            "SELECT CONNECTION_ID()",
            &PhpArray::new(),
            &ParameterTypes::new(),
        ))
        .unwrap()
        .unwrap();
        execute(&admin, &format!("KILL {}", db::int(&id)));

        let key = Key::new(test_method("testSaveAfterMysqlEndedTheConnection"));
        store.save(&key).unwrap();

        assert!(store.exists(&key).unwrap());
    });
}
