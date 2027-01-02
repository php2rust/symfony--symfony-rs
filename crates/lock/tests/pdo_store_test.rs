//! Upstream: symfony/lock Tests/Store/PdoStoreTest.php
//!
//! The tests run one at a time on one SQLite file (`self::$dbFile`), as
//! PHPUnit runs them. The PostgreSQL tests skip without `POSTGRES_HOST`.
//! The MySQL daylight saving time test skips without `MYSQL_HOST`.
//! `testAbortAfterExpiration` is skipped upstream.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::pdo::{
    ERRMODE_EXCEPTION, Pdo, PdoException, PdoInterface, PdoResult, PdoStatementInterface,
};
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use php2rs_rustfony_lock::store::pdo_store::{PdoConnOrDsn, PdoStore, PdoStoreOptions};
use php2rs_rustfony_lock::{Exception, Key, php};
use rstest::rstest;

use crate::abstract_redis_store_test_case::uniqid;
use crate::database_support::{self as db, class_guard};
use crate::mysql_daylight_saving_time_test_trait::{self as mysql_dst, MysqlParams, MysqlStore};
use crate::support::{method, time_sensitive};
use crate::{
    abstract_store_test_case as base, expiring_store_test_trait as expiring,
    fresh_key_test_trait as fresh,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\PdoStoreTest";

/// `getClockDelay()`.
const CLOCK_DELAY: i32 = 1_000_000;

/// `self::$dbFile`, made and given its table by `setUpBeforeClass()`.
fn db_file() -> &'static str {
    static FILE: OnceLock<String> = OnceLock::new();
    FILE.get_or_init(|| {
        let file = db::tempnam("sf_sqlite_lock");
        PdoStore::with_dsn(&format!("sqlite:{file}"))
            .unwrap()
            .create_table()
            .unwrap();
        file
    })
}

/// The tests of the class, one at a time.
fn setup() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    class_guard(&GUARD)
}

/// `getStore()`: on a busy disk, the flushes and the journal file can take
/// longer than the TTL of the locks.
fn get_store() -> PdoStore {
    let pdo = Pdo::new(&format!("sqlite:{}", db_file()), None, None).unwrap();
    pdo.exec("PRAGMA synchronous = OFF").unwrap();
    pdo.exec("PRAGMA journal_mode = MEMORY").unwrap();

    store_on(&pdo)
}

/// `new \PDO('sqlite::memory:')`.
fn memory() -> Pdo {
    Pdo::new("sqlite::memory:", None, None).unwrap()
}

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\PdoStoreTest", name)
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

#[test]
fn testInvalidTtl() {
    let _guard = setup();
    let e = get_store()
        .put_off_expiration(&Key::new("toto"), 0.1)
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidTtlException"),
        "{e:?}"
    );
}

#[test]
fn testInvalidTtlConstruct() {
    let e = PdoStore::new(
        PdoConnOrDsn::Dsn(format!("sqlite:{}", db_file())),
        PdoStoreOptions::default(),
        0.1,
        0,
    )
    .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidTtlException"),
        "{e:?}"
    );
}

/// `provideDsnWithSQLite()`: a file, and memory.
#[test]
fn testDsnWithSQLite() {
    let db_file = db::tempnam("sf_sqlite_cache");
    let cases = [
        (format!("sqlite:{db_file}2"), Some(format!("{db_file}2"))),
        ("sqlite::memory:".to_owned(), None),
    ];
    for (dsn, file) in cases {
        let key = Key::new(method("Store\\PdoStoreTest", "testDsnWithSQLite"));
        let store = PdoStore::with_dsn(&dsn).unwrap();

        let result = store.save(&key).and_then(|()| store.exists(&key));
        if let Some(file) = file {
            let _ = std::fs::remove_file(file);
        }
        assert!(result.unwrap(), "{dsn}");
    }
    let _ = std::fs::remove_file(db_file);
}

/// `'pgsql:host='.$host.';user=postgres;password=password'`.
fn postgres_dsn(host: &str) -> String {
    format!("pgsql:host={host};user=postgres;password=password")
}

/// `$pdo->exec('DROP TABLE IF EXISTS lock_keys')`.
fn drop_table(pdo: &Pdo) {
    pdo.exec("DROP TABLE IF EXISTS lock_keys").unwrap();
}

#[test]
fn testDsnWithPostgreSQL() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();

    let key = Key::new(method("Store\\PdoStoreTest", "testDsnWithPostgreSQL"));
    let dsn = postgres_dsn(&host);

    let store = PdoStore::with_dsn(&dsn).unwrap();
    let result = store.save(&key).and_then(|()| store.exists(&key));
    drop_table(&Pdo::new(&dsn, None, None).unwrap());
    assert!(result.unwrap());
}

/// The `finally` block of the PostgreSQL tests, run when the test ends or
/// fails: roll back, and drop the table.
struct PostgresFinally<'a>(&'a Pdo);

impl Drop for PostgresFinally<'_> {
    fn drop(&mut self) {
        if self.0.in_transaction() {
            let _ = self.0.roll_back();
        }
        let _ = self.0.exec("DROP TABLE IF EXISTS lock_keys");
    }
}

/// `new PdoStore($pdo)` over a `\PDO` the test keeps.
fn store_on(pdo: &Pdo) -> PdoStore {
    PdoStore::new(
        PdoConnOrDsn::Pdo(Arc::new(pdo.clone())),
        PdoStoreOptions::default(),
        0.01,
        300,
    )
    .unwrap()
}

#[test]
fn testSaveDoesNotAbortSurroundingPostgresTransactionOnLockContention() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();

    let pdo = Pdo::new(&postgres_dsn(&host), None, None).unwrap();
    let resource = uniqid(&method(
        "Store\\PdoStoreTest",
        "testSaveDoesNotAbortSurroundingPostgresTransactionOnLockContention",
    ));

    let run = || {
        let store = store_on(&pdo);
        store.create_table().unwrap();

        let owner = Key::new(&resource);
        store.save(&owner).unwrap();

        pdo.begin_transaction().unwrap();

        let contender = Key::new(&resource);
        let e = store
            .save(&contender)
            .expect_err("LockConflictedException was expected.");
        assert!(e.is_conflicted(), "{e:?}");

        assert_eq!(
            Value::from("alive"),
            pdo.query_column("SELECT 'alive'").unwrap(),
            "The surrounding transaction must remain usable after a lock conflict."
        );
        pdo.roll_back().unwrap();
    };
    let _finally = PostgresFinally(&pdo);
    run();
}

#[test]
fn testSavePostgresRefreshesSameKeyInsideTransaction() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();

    let pdo = Pdo::new(&postgres_dsn(&host), None, None).unwrap();

    let run = || {
        let store = store_on(&pdo);
        store.create_table().unwrap();

        let key = Key::new(uniqid(&method(
            "Store\\PdoStoreTest",
            "testSavePostgresRefreshesSameKeyInsideTransaction",
        )));
        store.save(&key).unwrap();

        pdo.begin_transaction().unwrap();
        store.save(&key).unwrap();
        assert!(store.exists(&key).unwrap());
        pdo.roll_back().unwrap();
    };
    let _finally = PostgresFinally(&pdo);
    run();
}

/// `createStub(\PDO::class)`: a driver's name, and the SQL that
/// `prepare()` and `exec()` get.
#[derive(Debug)]
struct PdoStub {
    driver: &'static str,
    queries: Mutex<Vec<String>>,
}

impl PdoStub {
    fn new(driver: &'static str) -> Arc<Self> {
        Arc::new(Self {
            driver,
            queries: Mutex::new(Vec::new()),
        })
    }

    /// `new PdoStore($pdo, [], $gcProbability)`.
    fn store(self: &Arc<Self>, gc_probability: f64) -> PdoStore {
        PdoStore::new(
            PdoConnOrDsn::Pdo(Arc::clone(self) as Arc<dyn PdoInterface>),
            PdoStoreOptions::default(),
            gc_probability,
            300,
        )
        .unwrap()
    }

    fn queries(&self) -> Vec<String> {
        self.queries.lock().unwrap().clone()
    }
}

/// `createStub(\PDOStatement::class)`.
struct StatementStub;

impl PdoStatementInterface for StatementStub {
    fn bind_value(&mut self, _param: &str, _value: Value) -> PdoResult<()> {
        Ok(())
    }

    fn execute(&mut self) -> PdoResult<()> {
        Ok(())
    }

    fn row_count(&self) -> i64 {
        1
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        Ok(Value::Bool(false))
    }
}

impl PdoInterface for PdoStub {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        self.driver.to_owned()
    }

    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        self.queries.lock().unwrap().push(sql.to_owned());
        Ok(Box::new(StatementStub))
    }

    fn exec(&self, sql: &str) -> PdoResult<i64> {
        self.queries.lock().unwrap().push(sql.to_owned());
        Ok(0)
    }

    fn in_transaction(&self) -> bool {
        false
    }
}

/// `provideIntegerExpirationDrivers()`.
#[rstest]
#[case::mysql("mysql", "CEIL(UNIX_TIMESTAMP() + MICROSECOND(NOW(6)) / 1e6")]
#[case::postgre_sql(
    "pgsql",
    "CEIL(CAST(EXTRACT(epoch FROM statement_timestamp()) AS DOUBLE PRECISION)"
)]
#[case::oracle(
    "oci",
    "CEIL((TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp)"
)]
#[case::sql_server(
    "sqlsrv",
    "CEILING(CAST(DATEDIFF_BIG(ms, '1970-01-01', SYSUTCDATETIME()) AS FLOAT) / 1000.0"
)]
fn testExpirationIsRoundedUpToTheNextSecond(
    #[case] driver: &'static str,
    #[case] expiration: &str,
) {
    let pdo = PdoStub::new(driver);
    let store = pdo.store(0.0);
    let key = Key::new(method(
        "Store\\PdoStoreTest",
        "testExpirationIsRoundedUpToTheNextSecond",
    ));
    store.save(&key).unwrap();
    store.put_off_expiration(&key, 300.0).unwrap();

    let queries = pdo.queries();
    assert_eq!(2, queries.len(), "{queries:?}");
    assert!(
        queries[0].contains(&format!("VALUES (:id, :token, {expiration} + 300)")),
        "{queries:?}"
    );
    assert!(
        queries[1].contains(&format!("SET key_expiration = {expiration} + 300)")),
        "{queries:?}"
    );
}

#[test]
fn testPostgreSqlClockIsTheTimeOfTheStatement() {
    let pdo = PdoStub::new("pgsql");
    let store = pdo.store(1.0);
    let key = Key::new(method(
        "Store\\PdoStoreTest",
        "testPostgreSqlClockIsTheTimeOfTheStatement",
    ));
    store.save(&key).unwrap();
    store.put_off_expiration(&key, 300.0).unwrap();
    store.exists(&key).unwrap();

    let queries = pdo.queries();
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
    let pdo = PdoStub::new("oci");
    let store = pdo.store(0.0);
    store
        .save(&Key::new(method(
            "Store\\PdoStoreTest",
            "testOracleClockCountsTheTimeOfDayOnce",
        )))
        .unwrap();

    let prepared = pdo.queries();
    assert_eq!(1, prepared.len(), "{prepared:?}");
    assert!(
        prepared[0].contains("VALUES (:id, :token, CEIL((TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp) + 300)"),
        "{prepared:?}"
    );
}

/// `createMysqlStore()`: `new PdoStore($pdo, [], 0.0)` and `$pdo->exec(...)`.
fn create_mysql_store(params: &MysqlParams) -> MysqlStore {
    let pdo = Pdo::new(
        &format!("mysql:host={};dbname={}", params.host, params.dbname),
        Some(&params.user),
        Some(&params.password),
    )
    .unwrap();
    let store = PdoStore::new(
        PdoConnOrDsn::Pdo(Arc::new(pdo.clone())),
        PdoStoreOptions::default(),
        0.0,
        300,
    )
    .unwrap();
    (
        Box::new(store),
        Box::new(move |sql: &str| {
            pdo.exec(sql).unwrap();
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

/// `$conn->get()` of the
/// `WeakReference` is `is_connected()`.
#[test]
fn testCloseClosesTheConnection() {
    let _guard = setup();
    let store = PdoStore::with_dsn(&format!("sqlite:{}", db_file())).unwrap();
    let key = Key::new(format!("{CLASS}::testCloseClosesTheConnection"));
    store.save(&key).unwrap();
    assert!(store.is_connected());

    store.close();
    assert!(!store.is_connected());

    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testCloseKeepsAnInjectedConnection() {
    let _guard = setup();
    let pdo = Pdo::new(&format!("sqlite:{}", db_file()), None, None).unwrap();
    let store = PdoStore::new(
        PdoConnOrDsn::Pdo(Arc::new(pdo)),
        PdoStoreOptions::default(),
        0.01,
        300,
    )
    .unwrap();

    store.close();

    assert!(store.is_connected());
}

#[test]
fn testRefreshDoesNotTakeOverTheExpiredLockOfAnotherOwner() {
    let connection = memory();
    let store = store_on(&connection);
    let resource = test_method("testRefreshDoesNotTakeOverTheExpiredLockOfAnotherOwner");
    let key = Key::new(&resource);
    let other = Key::new(&resource);
    store.save(&key).unwrap();
    connection
        .exec("UPDATE lock_keys SET key_expiration = 0")
        .unwrap();
    store.save(&other).unwrap();
    connection
        .exec("UPDATE lock_keys SET key_expiration = 0")
        .unwrap();

    let e = store.put_off_expiration(&key, 30.0).unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");
}

#[test]
fn testRefreshAnExpiredLockThatNobodyElseAcquired() {
    let connection = memory();
    let store = store_on(&connection);
    let key = Key::new(test_method(
        "testRefreshAnExpiredLockThatNobodyElseAcquired",
    ));
    store.save(&key).unwrap();
    connection
        .exec("UPDATE lock_keys SET key_expiration = 0")
        .unwrap();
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
    let conn = Pdo::new(&postgres_dsn(&host), None, None).unwrap();
    let _finally = PostgresFinally(&conn);
    let store = store_on(&conn);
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
fn testReconnectsAfterTheServerEndedTheConnection() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();
    let _clock = time_sensitive();
    let dsn = postgres_dsn(&host);
    let pdo = Pdo::new(&dsn, None, None).unwrap();
    let _finally = PostgresFinally(&pdo);

    let store = PdoStore::with_dsn(&format!("{dsn};application_name=sf_pdo_store")).unwrap();
    let key = Key::new(test_method(
        "testReconnectsAfterTheServerEndedTheConnection",
    ));
    store.save(&key).unwrap();
    let terminated = pdo
        .query_column("SELECT pg_terminate_backend(pid, 5000) FROM pg_stat_activity WHERE application_name = 'sf_pdo_store'")
        .unwrap();
    assert_eq!(Value::Bool(true), terminated);
    php::sleep(1);

    assert!(store.exists(&key).unwrap());
}

#[test]
fn testSaveCreatesTheTableInsidePostgresTransaction() {
    let Some(host) = db::postgres_host() else {
        return;
    };
    let _guard = db::postgres_guard();
    let pdo = Pdo::new(&postgres_dsn(&host), None, None).unwrap();
    pdo.exec("DROP TABLE IF EXISTS lock_keys").unwrap();
    let _finally = PostgresFinally(&pdo);
    let store = store_on(&pdo);

    pdo.begin_transaction().unwrap();
    let key = Key::new(uniqid(&test_method(
        "testSaveCreatesTheTableInsidePostgresTransaction",
    )));
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    assert_eq!(
        Value::from("alive"),
        pdo.query_column("SELECT 'alive'").unwrap()
    );
    pdo.commit().unwrap();

    assert!(store.exists(&key).unwrap());
}

/// `new class('sqlite::memory:') extends PdoStore`: another process
/// creates the table at the same time, so the `CREATE TABLE` runs twice.
#[derive(Debug)]
struct ConcurrentCreation(Pdo);

impl PdoInterface for ConcurrentCreation {
    fn err_mode(&self) -> i64 {
        self.0.err_mode()
    }

    fn driver_name(&self) -> String {
        self.0.driver_name()
    }

    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        self.0.prepare(sql)
    }

    fn exec(&self, sql: &str) -> PdoResult<i64> {
        if sql.starts_with("CREATE TABLE") {
            self.0.exec(sql)?;
        }
        self.0.exec(sql)
    }

    fn in_transaction(&self) -> bool {
        self.0.in_transaction()
    }
}

#[test]
fn testSaveSucceedsWhenTheTableIsCreatedConcurrently() {
    let store = store_over(Arc::new(ConcurrentCreation(memory())), 0.01);
    let key = Key::new(test_method(
        "testSaveSucceedsWhenTheTableIsCreatedConcurrently",
    ));

    store.save(&key).unwrap();

    assert!(store.exists(&key).unwrap());
}

/// `new PdoStore($pdo, [], $gcProbability)`.
fn store_over(pdo: Arc<dyn PdoInterface>, gc_probability: f64) -> PdoStore {
    PdoStore::new(
        PdoConnOrDsn::Pdo(pdo),
        PdoStoreOptions::default(),
        gc_probability,
        300,
    )
    .unwrap()
}

#[test]
fn testSaveThrowsTheCreationErrorWhenTheTableCannotBeCreated() {
    let pdo = memory();
    pdo.exec("PRAGMA query_only = 1").unwrap();
    let store = store_on(&pdo);

    let e = store
        .save(&Key::new(test_method(
            "testSaveThrowsTheCreationErrorWhenTheTableCannotBeCreated",
        )))
        .unwrap_err();
    assert!(e.is_a("PDOException"), "{e:?}");
    assert!(e.message().contains("readonly database"), "{e:?}");
}

/// A store that prunes at each save, on a table with an expired row and a
/// trigger that makes the prune fail with `RAISE($raise, 'Prune failed')`.
fn store_with_failing_prune(pdo: &Pdo, raise: &str) -> PdoStore {
    let store = store_over(Arc::new(pdo.clone()), 1.0);
    store.create_table().unwrap();
    pdo.exec("INSERT INTO lock_keys VALUES ('expired', 'token', 0)")
        .unwrap();
    pdo.exec(&format!("CREATE TRIGGER fail_prune BEFORE DELETE ON lock_keys BEGIN SELECT RAISE({raise}, 'Prune failed'); END"))
        .unwrap();
    store
}

#[test]
fn testSaveSucceedsWhenThePruneFailsOutsideATransaction() {
    let pdo = memory();
    let store = store_with_failing_prune(&pdo, "ABORT");
    let key = Key::new(test_method(
        "testSaveSucceedsWhenThePruneFailsOutsideATransaction",
    ));

    store.save(&key).unwrap();

    assert!(store.exists(&key).unwrap());
}

#[test]
fn testSaveThrowsWhenTheFailedPruneRollsBackTheTransaction() {
    let pdo = memory();
    let store = store_with_failing_prune(&pdo, "ROLLBACK");
    pdo.begin_transaction().unwrap();

    let e = store
        .save(&Key::new(test_method(
            "testSaveThrowsWhenTheFailedPruneRollsBackTheTransaction",
        )))
        .unwrap_err();
    assert!(e.is_a("PDOException"), "{e:?}");
    assert!(e.message().contains("Prune failed"), "{e:?}");
}

/// `createFailingPdo($exception, $inTransaction)`: a `mysql` connection
/// whose statements all fail.
#[derive(Debug)]
struct FailingPdo {
    exception: PdoException,
    in_transaction: bool,
}

struct FailingStatement(PdoException);

impl PdoStatementInterface for FailingStatement {
    fn bind_value(&mut self, _param: &str, _value: Value) -> PdoResult<()> {
        Ok(())
    }

    fn execute(&mut self) -> PdoResult<()> {
        Err(self.0.clone())
    }

    fn row_count(&self) -> i64 {
        0
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        Ok(Value::Null)
    }
}

impl PdoInterface for FailingPdo {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        "mysql".to_owned()
    }

    fn prepare(&self, _sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        Ok(Box::new(FailingStatement(self.exception.clone())))
    }

    fn exec(&self, _sql: &str) -> PdoResult<i64> {
        Ok(0)
    }

    fn in_transaction(&self) -> bool {
        self.in_transaction
    }
}

/// The error of `save()` on a `createFailingPdo()` whose exception is
/// `createPdoException($sqlState, $code)`.
fn failing_save(test: &str, sql_state: &str, code: i64, in_transaction: bool) -> Exception {
    let exception = PdoException {
        message: "Statement failed".to_owned(),
        sql_state: Some(sql_state.to_owned()),
        code,
    };
    let store = store_over(
        Arc::new(FailingPdo {
            exception,
            in_transaction,
        }),
        0.01,
    );

    store
        .save(&Key::new(test_method(test)))
        .expect_err("The save should have failed.")
}

/// Whether the exception is the one of `createPdoException()`.
#[track_caller]
fn assert_statement_failed(e: &Exception) {
    assert!(e.is_a("PDOException"), "{e:?}");
    assert_eq!("Statement failed", e.message());
}

#[test]
fn testSaveConflictsWhenTheUpdateDeadlocksOutsideATransaction() {
    let e = failing_save(
        "testSaveConflictsWhenTheUpdateDeadlocksOutsideATransaction",
        "40001",
        1213,
        false,
    );

    assert!(e.is_conflicted(), "{e:?}");
    assert_statement_failed(e.previous().unwrap());
}

#[test]
fn testSaveThrowsWhenTheUpdateDeadlocksInsideATransaction() {
    assert_statement_failed(&failing_save(
        "testSaveThrowsWhenTheUpdateDeadlocksInsideATransaction",
        "40001",
        1213,
        true,
    ));
}

#[test]
fn testSaveThrowsWhenTheUpdateFailsWithoutDeadlock() {
    assert_statement_failed(&failing_save(
        "testSaveThrowsWhenTheUpdateFailsWithoutDeadlock",
        "HY000",
        2006,
        false,
    ));
}
