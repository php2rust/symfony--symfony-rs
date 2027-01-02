//! DoctrineDbalAdapterTest.php at symfony/cache: `new
//! DoctrineDbalAdapter(DriverManager::getConnection(['driver' =>
//! 'pdo_sqlite', 'path' => $dbFile]), '', $defaultLifetime)`, with the
//! AdapterTestCase.php tests it inherits (`adapter_test_case`).
//! `isPruned()` asks the table, as upstream's does.
//!
//! PHPUnit's stubs and mocks become: a driver middleware that wraps the
//! driver in an `AbstractDriverMiddleware` (the stub of `Middleware`); a
//! `pdo_mysql` connection that never connects (the stub of `Connection`
//! with a MySQL driver); and, for the mock of `Connection` in
//! `testSavepointIsRolledBackOnFailure`, a SQLite connection whose
//! `isTransactionActive()` is overridden to give `true` and whose
//! statements are recorded, with a table name on which `prepare()` fails.
//! `testDsnWithPostgreSQL` is `n/a` (upstream skips it without a
//! PostgreSQL server).
//!
//! Upstream: symfony/cache Tests/Adapter/DoctrineDbalAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::doctrine_dbal_adapter::{ConnOrDsn, DoctrineDbalAdapter, Options};
use php2rs_rustfony_cache::{PruneableInterface, ResettableInterface};
use php2rust_doctrine_dbal::cache::ArrayResult;
use php2rust_doctrine_dbal::driver::middleware::{AbstractDriverMiddleware, Middleware};
use php2rust_doctrine_dbal::driver::{BoxFuture, Driver};
use php2rust_doctrine_dbal::platforms::{AbstractPlatform, PostgreSQLPlatform, SharedPlatform};
use php2rust_doctrine_dbal::schema::{DefaultSchemaManagerFactory, Schema, Table};
use php2rust_doctrine_dbal::{
    Configuration, Connection, ConnectionOverrides, DriverManager, Exception as DbalException,
    ParameterTypes, Result as DbalResult,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;

/// `self::$dbFile` in the test's directory.
fn db_file(dir: &[u8]) -> String {
    format!("{}/sf_sqlite_cache", String::from_utf8_lossy(dir))
}

/// `['driver' => 'pdo_sqlite', 'path' => $path]`.
fn sqlite_params(path: &str) -> PhpArray {
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_sqlite"));
    params.insert("path", Value::from(path));
    params
}

/// `getDbalConfig()`.
fn dbal_config() -> Configuration {
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));
    config
}

/// `DriverManager::getConnection(['driver' => 'pdo_sqlite', 'path' =>
/// $path], $this->getDbalConfig())`.
fn sqlite_connection(path: &str) -> Arc<Connection> {
    Arc::new(DriverManager::get_connection(sqlite_params(path), Some(dbal_config())).unwrap())
}

/// A fresh directory for a test that makes its own database files.
fn test_dir(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("sf-dbal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

fn create(conn: Arc<Connection>) -> DoctrineDbalAdapter {
    DoctrineDbalAdapter::create(
        ConnOrDsn::Connection(conn),
        b"",
        0,
        Options::default(),
        None,
    )
    .unwrap()
}

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = DoctrineDbalAdapter;

    const LABEL: &'static str = "doctrine-dbal";

    fn create(dir: &[u8], default_lifetime: i64) -> DoctrineDbalAdapter {
        if let Some(path) = php2rs_compatibility_tools::value::path::to_path(dir) {
            let _ = std::fs::create_dir_all(path);
        }
        DoctrineDbalAdapter::create(
            ConnOrDsn::Connection(sqlite_connection(&db_file(dir))),
            b"",
            default_lifetime,
            Options::default(),
            None,
        )
        .unwrap()
    }
}

/// `$conn->executeQuery($sql, $params)->fetchOne()`.
fn fetch_one(conn: &Connection, sql: &str, params: &PhpArray) -> Option<Value> {
    let mut result = poll(conn.execute_query(sql, params, &ParameterTypes::new())).unwrap();
    result.fetch_one().unwrap()
}

/// Runs a call of the DBAL port, which finishes when it is first polled.
pub fn poll<F: std::future::Future>(future: F) -> F::Output {
    match std::pin::pin!(future)
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the DBAL call did not finish at once"),
    }
}

impl cases::PruneCase for Case {
    /// `isPruned($cache, $name)`: no row whose id ends with the name.
    fn is_pruned(cache: &DoctrineDbalAdapter, name: &[u8]) -> bool {
        let mut pattern = b"%".to_vec();
        pattern.extend_from_slice(name);
        let mut params = PhpArray::new();
        params.insert(0, Value::String(pattern.into()));
        let one = fetch_one(
            cache.backend().connection(),
            "SELECT 1 FROM cache_items WHERE item_id LIKE ?",
            &params,
        );
        one.as_ref()
            .map(php2rs_compatibility_tools::value::ops::to_int)
            != Some(1)
    }
}

#[test]
fn testGet() {
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testExpiration() {
    cases::test_expiration::<Case>();
}

#[test]
fn testNotUnserializable() {
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testPrune() {
    cases::test_prune::<Case>();
}

#[test]
fn testClearPrefix() {
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testNullByteInKey() {
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

#[test]
fn testDefaultLifeTime() {
    cases::test_default_life_time::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingSql() {
    cases::test_clear_with_sub_namespace_containing_sql::<Case>();
}

#[test]
fn testClearWithSubNamespaceContainingLikeWildcards() {
    cases::test_clear_with_sub_namespace_containing_like_wildcards::<Case>();
}

/// The stub of `Middleware` whose `wrap()` gives an anonymous
/// `AbstractDriverMiddleware` over the first connection's driver.
struct WrapIn(Arc<dyn Driver>);

impl Middleware for WrapIn {
    fn wrap(&self, _driver: Arc<dyn Driver>) -> Arc<dyn Driver> {
        Arc::new(AbstractDriverMiddleware::new(Arc::clone(&self.0)))
    }
}

#[test]
fn testConfigureSchemaDecoratedDbalDriver() {
    let db_file = format!("{}/db", test_dir("decorated"));

    let connection = sqlite_connection(&db_file);

    let mut config = dbal_config();
    config.set_middlewares(vec![Arc::new(WrapIn(Arc::clone(connection.get_driver())))]);

    let connection =
        Arc::new(DriverManager::get_connection(sqlite_params(&db_file), Some(config)).unwrap());

    let adapter = create(connection);
    adapter.create_table().unwrap();

    let mut item = adapter.get_item(b"key").unwrap();
    item.set(Value::from("value"));
    assert!(adapter.save(&item));
}

fn new_schema() -> Schema {
    Schema::new(Vec::new(), Vec::new(), None, &[]).unwrap()
}

#[test]
fn testConfigureSchema() {
    let db_file = format!("{}/db", test_dir("configure"));
    let connection = sqlite_connection(&db_file);

    let adapter = create(Arc::clone(&connection));
    let schema = adapter
        .configure_schema(new_schema(), &connection, |_| true)
        .unwrap();
    assert!(schema.has_table("cache_items"));
}

/// `createConnection()`: the stub of a `Connection` whose driver is a
/// MySQL driver; it never connects.
fn create_connection() -> Connection {
    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_mysql"));
    DriverManager::get_connection(params, None).unwrap()
}

#[test]
fn testConfigureSchemaDifferentDbalConnection() {
    let dir = test_dir("different");
    let other_connection = create_connection();

    let adapter = <Case as cases::Case>::create(dir.as_bytes(), 0);
    let schema = adapter
        .configure_schema(new_schema(), &other_connection, |_| false)
        .unwrap();
    assert!(!schema.has_table("cache_items"));
}

#[test]
fn testConfigureSchemaTableExists() {
    let db_file = format!("{}/db", test_dir("exists"));
    let connection = sqlite_connection(&db_file);
    let schema = new_schema()
        .edit()
        .add_table(Table::new("cache_items").unwrap())
        .create()
        .unwrap();

    let adapter = create(Arc::clone(&connection));
    let schema = adapter
        .configure_schema(schema, &connection, |_| true)
        .unwrap();
    let table = schema.get_table("cache_items").unwrap();
    assert!(
        table.get_columns().is_empty(),
        "The table was not overwritten"
    );
}

/// `provideDsnWithSQLite()`.
#[test]
fn testDsnWithSQLite() {
    let db_file = format!("{}/sf_sqlite_cache", test_dir("dsn"));
    for (name, dsn, file) in [
        (
            "SQLite file",
            format!("sqlite://localhost/{db_file}1"),
            Some(format!("{db_file}1")),
        ),
        (
            "SQLite3 file",
            format!("sqlite3:///{db_file}3"),
            Some(format!("{db_file}3")),
        ),
        (
            "SQLite in memory",
            "sqlite://localhost/:memory:".to_owned(),
            None,
        ),
    ] {
        let pool =
            DoctrineDbalAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, Options::default(), None)
                .unwrap();

        let mut item = pool.get_item(b"key").unwrap();
        item.set(Value::from("value"));
        assert!(pool.save(&item), "{name}");
        if let Some(file) = file {
            let _ = std::fs::remove_file(file);
        }
    }
}

#[test]
fn testSaveWithinActiveTransactionUsesSavepoint() {
    let db_file = format!("{}/db", test_dir("savepoint"));
    let connection = sqlite_connection(&db_file);
    let adapter = create(Arc::clone(&connection));
    adapter.create_table().unwrap();

    poll(connection.begin_transaction()).unwrap();
    let mut item = adapter.get_item(b"savepoint_key").unwrap();
    item.set(Value::from("savepoint_value"));
    adapter.save(&item);

    assert!(
        connection.is_transaction_active(),
        "Outer transaction must still be active after cache save"
    );
    poll(connection.commit()).unwrap();

    assert_eq!(
        Value::from("savepoint_value"),
        adapter.get_item(b"savepoint_key").unwrap().get()
    );
}

/// The mock of `Connection` with a `PostgreSQLPlatform`:
/// `isTransactionActive()` gives `true`, and the statements it runs are
/// recorded.
struct RecordingConnection {
    platform: SharedPlatform,
    statements: Mutex<Vec<String>>,
}

impl ConnectionOverrides for RecordingConnection {
    fn execute_statement<'a>(
        &'a self,
        _connection: &'a Connection,
        sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        self.statements.lock().unwrap().push(sql.to_owned());
        None
    }

    fn is_transaction_active(&self, _connection: &Connection) -> Option<bool> {
        Some(true)
    }

    fn get_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<
        BoxFuture<'a, Result<&'a (dyn AbstractPlatform + Send + Sync + 'static), DbalException>>,
    > {
        Some(Box::pin(async { Ok(&*self.platform) }))
    }

    fn get_shared_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<BoxFuture<'a, Result<SharedPlatform, DbalException>>> {
        Some(Box::pin(async { Ok(self.platform.clone()) }))
    }
}

/// The stub of `Connection` with a `PostgreSQLPlatform`: the queries give
/// one expired item, the statements change one row.
struct PostgreSqlStub {
    platform: SharedPlatform,
    queries: Mutex<Vec<String>>,
}

impl ConnectionOverrides for PostgreSqlStub {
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
        self.queries.lock().unwrap().push(sql.to_owned());
        // fetchOne() of the stub gives null, fetchAllNumeric() a row
        let rows = if sql.starts_with("SELECT 1 ") {
            Vec::new()
        } else {
            vec![PhpArray::list([Value::from("key"), Value::Null])]
        };
        let result = ArrayResult::new(vec!["id".into(), "data".into()], rows);
        Some(Box::pin(async move {
            Ok(DbalResult::new(Box::new(result), connection))
        }))
    }

    fn execute_statement<'a>(
        &'a self,
        _connection: &'a Connection,
        sql: &'a str,
        _params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<i64, DbalException>>> {
        self.queries.lock().unwrap().push(sql.to_owned());
        Some(Box::pin(async { Ok(1) }))
    }

    fn get_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<
        BoxFuture<'a, Result<&'a (dyn AbstractPlatform + Send + Sync + 'static), DbalException>>,
    > {
        Some(Box::pin(async { Ok(&*self.platform) }))
    }

    fn get_shared_database_platform<'a>(
        &'a self,
        _connection: &'a Connection,
    ) -> Option<BoxFuture<'a, Result<SharedPlatform, DbalException>>> {
        Some(Box::pin(async { Ok(self.platform.clone()) }))
    }
}

#[test]
fn testLifetimeIsNotAddedToTimeOnPostgreSQL() {
    let db_file = format!("{}/db", test_dir("postgresql"));
    let stub = Arc::new(PostgreSqlStub {
        platform: Arc::new(PostgreSQLPlatform::new()),
        queries: Mutex::default(),
    });
    let conn = Arc::new(Connection::with_overrides(
        sqlite_params(&db_file),
        Arc::clone(sqlite_connection(&db_file).get_driver()),
        Some(dbal_config()),
        Arc::clone(&stub) as Arc<dyn ConnectionOverrides>,
    ));
    let pool = create(conn);

    assert!(!pool.has_item(b"key").unwrap());
    assert!(!pool.get_item(b"key").unwrap().is_hit());
    assert!(PruneableInterface::prune(&pool));

    let queries = stub.queries.lock().unwrap().clone();
    assert_eq!(4, queries.len(), "{queries:?}");
    for query in queries {
        assert!(!query.contains("item_lifetime + item_time"), "{query}");
    }
}

#[test]
fn testSavepointIsRolledBackOnFailure() {
    let db_file = format!("{}/db", test_dir("rollback"));
    let sqlite = sqlite_connection(&db_file);
    let recorder = Arc::new(RecordingConnection {
        platform: Arc::new(PostgreSQLPlatform::new()),
        statements: Mutex::default(),
    });
    let conn = Arc::new(Connection::with_overrides(
        sqlite_params(&db_file),
        Arc::clone(sqlite.get_driver()),
        Some(dbal_config()),
        Arc::clone(&recorder) as Arc<dyn ConnectionOverrides>,
    ));

    // prepare() fails: the table name is not valid SQL
    let options = Options {
        table: "cache items".to_owned(),
        ..Options::default()
    };
    let adapter =
        DoctrineDbalAdapter::create(ConnOrDsn::Connection(conn), b"", 0, options, None).unwrap();

    let mut item = adapter.get_item(b"key").unwrap();
    item.set(Value::from("value"));
    // the statements of getItem()
    recorder.statements.lock().unwrap().clear();
    // doSave() throws; save() gives false
    assert!(!adapter.save(&item));

    let statements = recorder.statements.lock().unwrap().clone();
    let created = statements
        .iter()
        .filter(|s| *s == "SAVEPOINT cache_save")
        .count();
    let rolled_back = statements
        .iter()
        .filter(|s| *s == "ROLLBACK TO SAVEPOINT cache_save")
        .count();
    assert_eq!(1, created, "{statements:?}");
    assert_eq!(1, rolled_back, "{statements:?}");
    assert!(
        !statements
            .iter()
            .any(|s| s.starts_with("RELEASE SAVEPOINT")),
        "{statements:?}"
    );
}

fn save_foo(cache: &DoctrineDbalAdapter) {
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
}

#[test]
fn testShutdownResetClosesTheConnectionCreatedFromADsn() {
    let dir = test_dir("shutdown-dsn");
    let dsn = format!("sqlite://localhost/{dir}/sf_sqlite_cache");
    let cache =
        DoctrineDbalAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, Options::default(), None).unwrap();
    save_foo(&cache);

    cache.reset();
    assert!(cache.backend().connection().is_connected());

    cache.reset_with(true);
    assert!(!cache.backend().connection().is_connected());

    assert_eq!(Value::from("bar"), cache.get_item(b"foo").unwrap().get());
}

#[test]
fn testShutdownResetKeepsAConnectionPassedToTheConstructor() {
    let dir = test_dir("shutdown-connection");
    let connection = sqlite_connection(&db_file(dir.as_bytes()));
    let cache = create(Arc::clone(&connection));
    save_foo(&cache);
    cache.reset_with(true);

    assert!(connection.is_connected());
}

#[test]
fn testClearPreservesPrefixesWithDifferentCase() {
    crate::abstract_pdo_adapter_test_case::clear_preserves_prefixes_with_different_case::<Case>();
}
