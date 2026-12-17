//! Upstream: symfony/lock Tests/Store/PdoStoreTest.php
//!
//! The tests run one at a time on one SQLite file (`self::$dbFile`), as
//! PHPUnit runs them. The PostgreSQL tests skip without `POSTGRES_HOST`.
//! The MySQL daylight saving time test skips without `MYSQL_HOST`.
//! `testAbortAfterExpiration` is skipped upstream.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use php_value::Value;
use symfony_lock::Key;
use symfony_lock::pdo::{ERRMODE_EXCEPTION, Pdo, PdoInterface, PdoResult, PdoStatementInterface};
use symfony_lock::persisting_store_interface::PersistingStoreInterface as _;
use symfony_lock::store::pdo_store::{PdoConnOrDsn, PdoStore, PdoStoreOptions};

use crate::abstract_redis_store_test_case::uniqid;
use crate::database_support::{self as db, class_guard};
use crate::mysql_daylight_saving_time_test_trait::{self as mysql_dst, MysqlParams, MysqlStore};
use crate::support::method;
use crate::{abstract_store_test_case as base, expiring_store_test_trait as expiring};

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

/// `createMock(\PDO::class)` of `testOracleClockCountsTheTimeOfDayOnce`:
/// the `oci` driver, and one `prepare()` whose SQL it checks.
#[derive(Debug, Default)]
struct OracleMock {
    prepared: Mutex<Vec<String>>,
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
        0
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        Ok(Value::Bool(false))
    }
}

impl PdoInterface for OracleMock {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        "oci".to_owned()
    }

    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        self.prepared.lock().unwrap().push(sql.to_owned());
        Ok(Box::new(StatementStub))
    }

    fn exec(&self, _sql: &str) -> PdoResult<i64> {
        Ok(0)
    }

    fn in_transaction(&self) -> bool {
        false
    }
}

#[test]
fn testOracleClockCountsTheTimeOfDayOnce() {
    let pdo = Arc::new(OracleMock::default());

    let store = PdoStore::new(
        PdoConnOrDsn::Pdo(Arc::clone(&pdo) as Arc<dyn PdoInterface>),
        PdoStoreOptions::default(),
        0.0,
        300,
    )
    .unwrap();
    store
        .save(&Key::new(method(
            "Store\\PdoStoreTest",
            "testOracleClockCountsTheTimeOfDayOnce",
        )))
        .unwrap();

    let prepared = pdo.prepared.lock().unwrap();
    assert_eq!(1, prepared.len(), "{prepared:?}");
    assert!(
        prepared[0].contains("VALUES (:id, :token, (TRUNC(systimestamp AT TIME ZONE 'UTC', 'MI') - DATE '1970-01-01') * 86400 + EXTRACT(SECOND FROM systimestamp) + 300)"),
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
