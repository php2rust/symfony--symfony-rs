//! AbstractPdoAdapterTestCase.php at symfony/cache, for the pools of
//! `PdoAdapterTest` and `PdoTagAwareAdapterTest` over a database whose
//! table `setUpBeforeClass()` creates, with the doubles of `\PDO` that the
//! two classes use. `isPruned()` asks the table, as upstream's does.
//! `testDsnWithPostgreSQL` is in `pdo_servers_test`.
//!
//! Upstream: symfony/cache Tests/Adapter/AbstractPdoAdapterTestCase.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_cache::AdapterInterface;
use php2rs_rustfony_cache::pdo_adapter::{self, ConnOrDsn, Options, PdoAdapter, PdoConnection};
use php2rust_doctrine_dbal::driver::middleware::AbstractConnectionMiddleware;
use php2rust_doctrine_dbal::driver::{
    BoxFuture, Connection as DriverConnection, Driver as _, NativeConnection,
    Result as DriverResult, Statement, pdo_sqlite,
};
use php2rust_doctrine_dbal::{Exception as DbalException, ParameterType};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};

use crate::adapter_test_case::{Case, create_cache_pool, time_sensitive};
use crate::doctrine_dbal_adapter_test::poll;

/// `'sqlite:'.self::$dbFile` in the test's directory.
pub fn dsn(dir: &[u8]) -> String {
    format!("sqlite:{}/sf_sqlite_cache", String::from_utf8_lossy(dir))
}

/// `setUpBeforeClass()`: a database in `dir` with the table of the items.
pub fn set_up(dir: &[u8]) -> ConnOrDsn {
    if let Some(path) = php2rs_compatibility_tools::value::path::to_path(dir) {
        let _ = std::fs::create_dir_all(path);
    }
    // createTable() fails once the table exists
    let _ = PdoAdapter::create(ConnOrDsn::Dsn(dsn(dir)), b"", 0, Options::default(), None)
        .unwrap()
        .create_table();
    ConnOrDsn::Dsn(dsn(dir))
}

/// A subclass of `AbstractPdoAdapterTestCase`.
pub trait PdoCase: Case {
    /// `getConnection()` of the pool.
    fn connection(cache: &Self::Pool) -> PdoConnection;
}

/// `isPruned($cache, $name)`: no row whose id ends with the name.
pub fn is_pruned<C: PdoCase>(cache: &C::Pool, name: &[u8]) -> bool {
    let mut pattern = b"%".to_vec();
    pattern.extend_from_slice(name);
    let rows = C::connection(cache)
        .execute(
            "SELECT 1 FROM cache_items WHERE item_id LIKE :id",
            &[(
                Key::from(":id"),
                Value::String(pattern.into()),
                ParameterType::String,
            )],
        )
        .unwrap();
    rows.first().and_then(|row| row.first()) != Some(&Value::Int(1))
}

pub fn test_create_connection_returns_string_with_lazy_true() {
    let dsn = dsn(b"/tmp");
    assert!(matches!(
        pdo_adapter::create_connection(&dsn, true).unwrap(),
        ConnOrDsn::Dsn(d) if d == dsn
    ));
}

pub fn test_create_connection_returns_pdo_with_lazy_false<C: PdoCase>() {
    let pool = create_cache_pool::<C>("testCreateConnectionReturnsPDOWithLazyFalse");
    assert!(matches!(
        pdo_adapter::create_connection(&dsn(&pool.dir()), false).unwrap(),
        ConnOrDsn::Pdo(_)
    ));
}

pub fn test_cleanup_expired_items<C: PdoCase>() {
    let _clock = time_sensitive();
    let pool = create_cache_pool::<C>("testCleanupExpiredItems");
    let pdo = PdoConnection::new(&dsn(&pool.dir())).unwrap();

    let get_cache_item_count = || {
        let rows = pdo
            .execute("SELECT COUNT(*) FROM cache_items", &[])
            .unwrap();
        php2rs_compatibility_tools::value::ops::to_int(&rows[0][0])
    };

    assert_eq!(0, get_cache_item_count());

    let cache = &pool.cache;

    let mut item = cache.get_item(b"some_nice_key").unwrap();
    item.expires_after(Some(Ttl::Seconds(1)));
    item.set(Value::Int(1));

    cache.save(&item);
    assert_eq!(1, get_cache_item_count());

    sleep(2);

    let new_item = cache.get_item(item.get_key()).unwrap();
    assert!(!new_item.is_hit());
    assert_eq!(
        0,
        get_cache_item_count(),
        "PDOAdapter must clean up expired items"
    );
}

/// `provideDsnSQLite()`: a file, and `:memory:`.
pub fn test_dsn_with_sqlite<C: PdoCase>() {
    let dir = std::env::temp_dir().join(format!("sf-{}-dsn-{}", C::LABEL, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sf_sqlite_cache2");
    for (dsn, file) in [
        (format!("sqlite:{}", file.display()), Some(file)),
        ("sqlite::memory:".to_owned(), None),
    ] {
        let pool =
            PdoAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, Options::default(), None).unwrap();

        let mut item = pool.get_item(b"key").unwrap();
        item.set(Value::from("value"));
        assert!(pool.save(&item));
        if let Some(file) = file {
            let _ = std::fs::remove_file(file);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

pub fn test_shutdown_reset_closes_the_connection_created_from_a_dsn<C: PdoCase>() {
    let pool = create_cache_pool::<C>("testShutdownResetClosesTheConnectionCreatedFromADsn");
    let cache = &pool.cache;
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    let connection = C::connection(cache).downgrade();

    cache.reset_pool();
    assert!(connection.upgrade().is_some());

    cache.reset_pool_with(true);
    assert!(connection.upgrade().is_none());

    assert_eq!(Value::from("bar"), cache.get_item(b"foo").unwrap().get());
}

/// The anonymous `\PDO` classes: they record the queries they prepare.
pub struct RecordingPdo {
    inner: AbstractConnectionMiddleware,
    pub queries: Mutex<Vec<String>>,
    /// What runs before the next statement that starts with a text is
    /// prepared.
    pub before: Mutex<Option<Before>>,
    /// `getAttribute(PDO::ATTR_SERVER_VERSION)`, when it is not SQLite's.
    pub server_version: Mutex<Option<&'static str>>,
}

type Before = (&'static str, Box<dyn FnOnce() + Send>);

impl RecordingPdo {
    /// `new class('sqlite:'.$path) extends \PDO`; `sqlite::memory:` without
    /// a path.
    pub fn new(path: Option<&str>) -> Arc<Self> {
        let mut params = PhpArray::new();
        match path {
            Some(path) => params.insert("path", Value::from(path)),
            None => params.insert("memory", Value::Bool(true)),
        }
        let sqlite = poll(pdo_sqlite::Driver.connect(&params)).unwrap();
        Arc::new(Self {
            inner: AbstractConnectionMiddleware::new(sqlite),
            queries: Mutex::default(),
            before: Mutex::default(),
            server_version: Mutex::default(),
        })
    }
}

impl DriverConnection for RecordingPdo {
    fn prepare<'a>(
        &'a self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Statement>, DbalException>> {
        self.queries.lock().unwrap().push(sql.to_owned());
        let before = self
            .before
            .lock()
            .unwrap()
            .take_if(|(start, _)| sql.starts_with(*start));
        if let Some((_, before)) = before {
            before();
        }
        self.inner.prepare(sql)
    }

    fn query<'a>(
        &'a self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn DriverResult>, DbalException>> {
        self.inner.query(sql)
    }

    fn quote(&self, value: &[u8]) -> Result<PhpString, DbalException> {
        self.inner.quote(value)
    }

    fn exec<'a>(&'a self, sql: &'a str) -> BoxFuture<'a, Result<i64, DbalException>> {
        self.inner.exec(sql)
    }

    fn last_insert_id(&self) -> BoxFuture<'_, Result<Value, DbalException>> {
        self.inner.last_insert_id()
    }

    fn begin_transaction(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        self.inner.begin_transaction()
    }

    fn commit(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        self.inner.commit()
    }

    fn roll_back(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        self.inner.roll_back()
    }

    fn get_server_version(&self) -> BoxFuture<'_, Result<String, DbalException>> {
        if let Some(version) = *self.server_version.lock().unwrap() {
            return Box::pin(async move { Ok(version.to_owned()) });
        }
        self.inner.get_server_version()
    }

    fn get_native_connection(&self) -> NativeConnection {
        self.inner.get_native_connection()
    }
}

/// A mock of `\PDOStatement`: what its `execute()` calls give, `true` or
/// the `PDOException` of a missing table; another call fails the test.
#[derive(Default)]
pub struct StatementMock(pub VecDeque<bool>);

/// The result of a statement without rows.
struct NoRows;

impl DriverResult for NoRows {
    fn class(&self) -> &'static str {
        "PDOStatement"
    }

    fn fetch_numeric(&mut self) -> Result<Option<PhpArray>, DbalException> {
        Ok(None)
    }

    fn fetch_associative(&mut self) -> Result<Option<PhpArray>, DbalException> {
        Ok(None)
    }

    fn row_count(&self) -> Result<i64, DbalException> {
        Ok(0)
    }

    fn column_count(&self) -> Result<usize, DbalException> {
        Ok(0)
    }

    fn free(&mut self) {}
}

impl Statement for StatementMock {
    fn bind_value(&mut self, _: &Key, _: Value, _: ParameterType) -> Result<(), DbalException> {
        Ok(())
    }

    fn execute(&mut self) -> BoxFuture<'_, Result<Box<dyn DriverResult>, DbalException>> {
        let succeeds = self.0.pop_front().expect("no other execute()");
        Box::pin(async move {
            if succeeds {
                return Ok(Box::new(NoRows) as Box<dyn DriverResult>);
            }
            Err(DbalException::driver(
                DbalException::PDO_EXCEPTION,
                "The tags table does not exist.",
                Some("42P01".to_owned()),
                7,
            ))
        })
    }
}

/// A mock of `\PDO`: the statements that its `prepare()` calls give, and
/// the statements that `exec()` got. The other methods are not called.
pub struct PdoMock {
    pub statements: Mutex<VecDeque<StatementMock>>,
    pub executed: Mutex<Vec<String>>,
}

impl PdoMock {
    pub fn new(statements: impl IntoIterator<Item = StatementMock>) -> Arc<Self> {
        Arc::new(Self {
            statements: Mutex::new(statements.into_iter().collect()),
            executed: Mutex::default(),
        })
    }
}

impl DriverConnection for PdoMock {
    fn prepare<'a>(
        &'a self,
        _: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Statement>, DbalException>> {
        let statement = self.statements.lock().unwrap().pop_front();
        let statement = statement.expect("no other prepare()");
        Box::pin(async move { Ok(Box::new(statement) as Box<dyn Statement>) })
    }

    fn query<'a>(
        &'a self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn DriverResult>, DbalException>> {
        panic!("query({sql})")
    }

    fn quote(&self, _: &[u8]) -> Result<PhpString, DbalException> {
        panic!("quote()")
    }

    fn exec<'a>(&'a self, sql: &'a str) -> BoxFuture<'a, Result<i64, DbalException>> {
        self.executed.lock().unwrap().push(sql.to_owned());
        Box::pin(async { Ok(0) })
    }

    fn last_insert_id(&self) -> BoxFuture<'_, Result<Value, DbalException>> {
        panic!("lastInsertId()")
    }

    fn begin_transaction(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        panic!("beginTransaction()")
    }

    fn commit(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        panic!("commit()")
    }

    fn roll_back(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        panic!("rollBack()")
    }

    fn get_server_version(&self) -> BoxFuture<'_, Result<String, DbalException>> {
        panic!("getAttribute(PDO::ATTR_SERVER_VERSION)")
    }

    fn get_native_connection(&self) -> NativeConnection {
        panic!("getNativeConnection()")
    }
}

/// The stub of a `\PDO` on whose database the table does not exist: its
/// statements are prepared, and throw when they run (`testMissingTableIsNotReportedOnExecution`).
#[derive(Clone, Copy)]
pub struct MissingTable {
    pub sql_state: &'static str,
    pub code: i64,
    pub message: &'static str,
}

impl MissingTable {
    fn error(self) -> DbalException {
        DbalException::driver(
            DbalException::PDO_EXCEPTION,
            self.message,
            Some(self.sql_state.to_owned()),
            self.code,
        )
    }
}

impl Statement for MissingTable {
    fn bind_value(&mut self, _: &Key, _: Value, _: ParameterType) -> Result<(), DbalException> {
        Ok(())
    }

    fn execute(&mut self) -> BoxFuture<'_, Result<Box<dyn DriverResult>, DbalException>> {
        let error = self.error();
        Box::pin(async move { Err(error) })
    }
}

impl DriverConnection for MissingTable {
    fn prepare<'a>(
        &'a self,
        _: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Statement>, DbalException>> {
        Box::pin(async move { Ok(Box::new(*self) as Box<dyn Statement>) })
    }

    fn query<'a>(
        &'a self,
        _: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn DriverResult>, DbalException>> {
        Box::pin(async move { Err(self.error()) })
    }

    fn quote(&self, _: &[u8]) -> Result<PhpString, DbalException> {
        panic!("quote()")
    }

    fn exec<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Result<i64, DbalException>> {
        Box::pin(async move { Err(self.error()) })
    }

    fn last_insert_id(&self) -> BoxFuture<'_, Result<Value, DbalException>> {
        panic!("lastInsertId()")
    }

    fn begin_transaction(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        panic!("beginTransaction()")
    }

    fn commit(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        panic!("commit()")
    }

    fn roll_back(&self) -> BoxFuture<'_, Result<(), DbalException>> {
        panic!("rollBack()")
    }

    fn get_server_version(&self) -> BoxFuture<'_, Result<String, DbalException>> {
        Box::pin(async { Ok(String::new()) })
    }

    fn get_native_connection(&self) -> NativeConnection {
        panic!("getNativeConnection()")
    }
}

/// `testClearPreservesPrefixesWithDifferentCase`.
pub fn clear_preserves_prefixes_with_different_case<C: Case>() {
    let pool = create_cache_pool::<C>("testClearPreservesPrefixesWithDifferentCase");
    for (key, value) in [(&b"shop.item"[..], 1), (b"SHOP.item", 2)] {
        let mut item = pool.get_item(key).unwrap();
        item.set(Value::Int(value));
        pool.save(&item);
    }

    assert!(pool.clear_prefix(b"shop."));
    assert!(!pool.has_item(b"shop.item").unwrap());
    assert_eq!(Value::Int(2), pool.get_item(b"SHOP.item").unwrap().get());
}
