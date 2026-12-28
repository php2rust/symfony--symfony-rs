//! Upstream: symfony/lock Tests/Store/PdoStoreTest.php
//!
//! The tests run one at a time on one SQLite file (`self::$dbFile`), as
//! PHPUnit runs them. The PostgreSQL tests skip without `POSTGRES_HOST`.
//! The MySQL daylight saving time test skips without `MYSQL_HOST`.
//! `testAbortAfterExpiration` is skipped upstream.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::pdo::{
    ERRMODE_EXCEPTION, Pdo, PdoInterface, PdoResult, PdoStatementInterface,
};
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use php2rs_rustfony_lock::store::pdo_store::{PdoConnOrDsn, PdoStore, PdoStoreOptions};
use rstest::rstest;

use crate::abstract_redis_store_test_case::uniqid;
use crate::database_support::{self as db, class_guard};
use crate::mysql_daylight_saving_time_test_trait::{self as mysql_dst, MysqlParams, MysqlStore};
use crate::support::method;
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

/// `getStore()`.
fn get_store() -> PdoStore {
    PdoStore::with_dsn(&format!("sqlite:{}", db_file())).unwrap()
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
    let store = get_store();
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
