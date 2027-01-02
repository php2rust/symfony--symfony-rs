//! Upstream: symfony/lock Tests/Store/MysqlStoreTest.php
//!
//! The tests need a MySQL or MariaDB server at `MYSQL_HOST` (upstream's
//! `MYSQL_DSN` is `mysql:host=` with it) and skip without one. They run
//! one at a time.

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::pdo::{
    ERRMODE_EXCEPTION, Pdo, PdoInterface, PdoResult, PdoStatementInterface,
};
use php2rs_rustfony_lock::persisting_store_interface::{
    BlockingStoreInterface as _, PersistingStoreInterface as _,
};
use php2rs_rustfony_lock::store::in_memory_store;
use php2rs_rustfony_lock::store::mysql_store::{MysqlConnOrDsn, MysqlStore, MysqlStoreOptions};
use php2rs_rustfony_lock::{Key, php};

use crate::support::{method, time_sensitive};
use crate::{
    abstract_store_test_case as base, blocking_store_test_trait as blocking, database_support as db,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\MysqlStoreTest";

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\MysqlStoreTest", name)
}

/// The lock of the server; `None` (the test skips) without `MYSQL_HOST`.
fn setup() -> Option<MutexGuard<'static, ()>> {
    db::mysql_params("")?;
    Some(db::mysql_guard())
}

/// `getEnv()`: the DSN, the user and the password.
fn get_env() -> (String, String, String) {
    let params = db::mysql_params("").unwrap();
    (
        format!("mysql:host={}", params.host),
        params.user,
        params.password,
    )
}

/// `getPdo()`.
fn connection() -> Arc<Pdo> {
    let (dsn, user, password) = get_env();
    Arc::new(Pdo::new(&dsn, Some(&user), Some(&password)).unwrap())
}

/// `new MysqlStore($pdo)`.
fn store_on(pdo: &Arc<Pdo>) -> MysqlStore {
    MysqlStore::new(
        MysqlConnOrDsn::Pdo(Arc::clone(pdo) as Arc<dyn PdoInterface>),
        MysqlStoreOptions::default(),
    )
    .unwrap()
}

/// `getStore()`.
fn get_store() -> MysqlStore {
    store_on(&connection())
}

/// `new MysqlStore($dsn, ['db_username' => $user, 'db_password' =>
/// $pass])`.
fn store_with_dsn() -> MysqlStore {
    let (dsn, user, password) = get_env();
    MysqlStore::with_dsn(&dsn, Some(&user), Some(&password)).unwrap()
}

/// `$pdo->exec($sql)`.
fn execute(pdo: &Pdo, sql: &str) {
    pdo.exec(sql).unwrap();
}

#[test]
fn testSave() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let Some(_guard) = setup() else {
        return;
    };
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some(_guard) = setup() else {
        return;
    };
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some(_guard) = setup() else {
        return;
    };
    base::delete_isolated(&get_store(), CLASS);
}

#[test]
fn testBlockingLocks() {
    let Some(_guard) = setup() else {
        return;
    };
    blocking::blocking_locks(get_store);
}

#[test]
fn testOtherConnConflictException() {
    let Some(_guard) = setup() else {
        return;
    };
    let store_a = get_store();
    let store_b = get_store();

    let key = Key::new(test_method("testOtherConnConflictException"));
    store_a.save(&key).unwrap();

    assert!(!store_b.exists(&key).unwrap());

    let e = store_b
        .save(&key)
        .expect_err("Expected exception: LockConflictedException");
    assert!(e.is_conflicted(), "{e:?}");
    assert!(e.message().contains("acquired by other"), "{e:?}");
}

/// `clone $key` has the state of the key: a key made from its data.
#[test]
fn testExistsOnKeyClone() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = get_store();

    let key = Key::new(test_method("testExistsOnKeyClone"));
    store.save(&key).unwrap();

    let clone = Key::new(key.resource());
    clone.set_state(
        in_memory_store::CLASS,
        key.get_state(in_memory_store::CLASS).unwrap(),
    );
    assert!(store.exists(&key).unwrap());
    assert!(store.exists(&clone).unwrap());
}

#[test]
fn testDeleteKeyWhileNotOwned() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = get_store();

    let key_a = Key::new(test_method("testDeleteKeyWhileNotOwned"));
    let key_b = Key::new(test_method("testDeleteKeyWhileNotOwned"));

    store.save(&key_a).unwrap(); // OK
    let e = store
        .save(&key_b) // Conflict
        .expect_err("The store shouldn't save the second key");
    assert!(e.is_conflicted(), "{e:?}");

    store.delete(&key_b).unwrap();
    assert!(store.exists(&key_a).unwrap());
    assert!(!store.exists(&key_b).unwrap());
}

#[test]
fn testStoresAreStateless() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = connection();

    let store_a = store_on(&conn);
    let store_b = store_on(&conn);
    let key = Key::new(test_method("testStoresAreStateless"));

    store_a.save(&key).unwrap();
    assert!(store_a.exists(&key).unwrap());
    assert!(store_b.exists(&key).unwrap());

    store_b.delete(&key).unwrap();
    assert!(!store_b.exists(&key).unwrap());
    assert!(!store_a.exists(&key).unwrap());
}

#[test]
fn testDsnConstructor() {
    let Some(_guard) = setup() else {
        return;
    };
    store_with_dsn()
        .save(&Key::new(test_method("testDsnConstructor")))
        .unwrap();
}

/// The driver's prepares are the server's already
/// (`PDO::ATTR_EMULATE_PREPARES` off).
#[test]
fn testNativePreparedStatements() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = store_on(&connection());

    let key = Key::new(test_method("testNativePreparedStatements"));
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

/// `DO RELEASE_LOCK('<hash of the key>')`.
fn release_lock(key: &Key) -> String {
    format!(
        "DO RELEASE_LOCK('{}')",
        php::sha256_hex(key.resource().as_bytes())
    )
}

#[test]
fn testPutOffExpirationWhenLockIsLost() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = connection();
    let store = store_on(&conn);

    let key = Key::new(test_method("testPutOffExpirationWhenLockIsLost"));
    store.save(&key).unwrap();

    execute(&conn, &release_lock(&key));

    let e = store.put_off_expiration(&key, 300.0).unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");
}

#[test]
fn testDeleteReleasesTheResourceWhenLockIsLost() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = connection();
    let store = store_on(&conn);

    let key = Key::new(test_method("testDeleteReleasesTheResourceWhenLockIsLost"));
    store.save(&key).unwrap();

    execute(&conn, &release_lock(&key));
    store.delete(&key).unwrap();

    let new_key = Key::new(test_method("testDeleteReleasesTheResourceWhenLockIsLost"));
    store.save(&new_key).unwrap();

    assert!(store.exists(&new_key).unwrap());
}

#[test]
fn testResourcesDifferingOnlyByCase() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = get_store();

    // short enough to be a valid MySQL lock name (64 chars) as is
    let resource = "MysqlStoreTest::testResourcesDifferingOnlyByCase";
    let key_lower = Key::new(resource.to_lowercase());
    let key_upper = Key::new(resource.to_uppercase());

    store.save(&key_lower).unwrap();

    store.save(&key_upper).unwrap();
    assert!(store.exists(&key_upper).unwrap());
    store.delete(&key_upper).unwrap();

    assert!(!store.exists(&key_upper).unwrap());
    assert!(store.exists(&key_lower).unwrap());

    let e = get_store()
        .save(&Key::new(resource.to_lowercase()))
        .expect_err("The lock held by $keyLower was released by another key");
    assert!(e.is_conflicted(), "{e:?}");
}

#[test]
fn testDriverRequirement() {
    let pdo = Pdo::new("sqlite::memory:", None, None).unwrap();
    let e = MysqlStore::new(
        MysqlConnOrDsn::Pdo(Arc::new(pdo)),
        MysqlStoreOptions::default(),
    )
    .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
}

#[test]
fn testExceptionModeRequirement() {
    let Some(_guard) = setup() else {
        return;
    };
    let pdo = connection();
    // PDO::ERRMODE_SILENT
    pdo.set_err_mode(0);
    let e = MysqlStore::new(MysqlConnOrDsn::Pdo(pdo), MysqlStoreOptions::default()).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
}

/// A `\PDO` with `PDO::ATTR_STRINGIFY_FETCHES`.
#[derive(Debug)]
struct StringifiedPdo(Arc<Pdo>);

struct StringifiedStatement(Box<dyn PdoStatementInterface>);

impl PdoStatementInterface for StringifiedStatement {
    fn bind_value(&mut self, param: &str, value: Value) -> PdoResult<()> {
        self.0.bind_value(param, value)
    }

    fn execute(&mut self) -> PdoResult<()> {
        self.0.execute()
    }

    fn row_count(&self) -> i64 {
        self.0.row_count()
    }

    fn fetch_column(&mut self) -> PdoResult<Value> {
        Ok(match self.0.fetch_column()? {
            Value::Int(i) => Value::from(i.to_string()),
            value => value,
        })
    }
}

impl PdoInterface for StringifiedPdo {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        self.0.driver_name()
    }

    fn prepare(&self, sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        Ok(Box::new(StringifiedStatement(self.0.prepare(sql)?)))
    }

    fn exec(&self, sql: &str) -> PdoResult<i64> {
        self.0.exec(sql)
    }

    fn in_transaction(&self) -> bool {
        self.0.in_transaction()
    }
}

#[test]
fn testStringifiedFetches() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = MysqlStore::new(
        MysqlConnOrDsn::Pdo(Arc::new(StringifiedPdo(connection()))),
        MysqlStoreOptions::default(),
    )
    .unwrap();

    let key = Key::new(test_method("testStringifiedFetches"));
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

/// `$conn->get()` of the `WeakReference` is `is_connected()`.
#[test]
fn testCloseClosesTheConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = store_with_dsn();
    let key = Key::new(test_method("testCloseClosesTheConnection"));
    assert!(!store.exists(&key).unwrap());
    assert!(store.is_connected());

    store.close().unwrap();
    assert!(!store.is_connected());

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
}

#[test]
fn testCloseKeepsTheConnectionWhileALockIsHeld() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = store_with_dsn();
    let key = Key::new(test_method("testCloseKeepsTheConnectionWhileALockIsHeld"));
    store.save(&key).unwrap();

    store.close().unwrap();
    assert!(store.is_connected());
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    store.close().unwrap();
    assert!(!store.is_connected());
}

#[test]
fn testCloseKeepsAnInjectedConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = store_on(&connection());

    store.close().unwrap();

    assert!(store.is_connected());
}

#[test]
fn testWaitAndSaveOnMariaDb() {
    let store = MysqlStore::new(
        MysqlConnOrDsn::Pdo(Arc::new(db::MariaDbStub)),
        MysqlStoreOptions::default(),
    )
    .unwrap();
    let key = Key::new(test_method("testWaitAndSaveOnMariaDb"));
    store.wait_and_save(&key).unwrap();

    assert!(store.exists(&key).unwrap());
}

/// `killConnectionHolding($key)`.
fn kill_connection_holding(key: &Key) {
    let pdo = connection();
    let id = pdo
        .query_column(&format!(
            "SELECT IS_USED_LOCK('{}')",
            php::sha256_hex(key.resource().as_bytes())
        ))
        .unwrap();
    let id = db::int(&id);
    assert!(id > 0, "{id}");
    execute(&pdo, &format!("KILL {id}"));
}

/// Whether the exception is a `\PDOException`: the locks of the session
/// are lost, which should be reported.
#[track_caller]
fn assert_pdo_exception<T: std::fmt::Debug>(result: php2rs_rustfony_lock::exception::Result<T>) {
    let e = result.expect_err("Losing the locks of the session should be reported.");
    assert!(e.is_a("PDOException"), "{e:?}");
}

#[test]
fn testReconnectsAfterTheServerEndedTheConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let _clock = time_sensitive();
    let store = store_with_dsn();
    let resource = test_method("testReconnectsAfterTheServerEndedTheConnection");
    let lost = Key::new(&resource);
    store.save(&lost).unwrap();
    assert!(store.exists(&lost).unwrap());
    kill_connection_holding(&lost);
    php::sleep(1);

    assert_pdo_exception(store.save(&Key::new("other")));

    assert!(!store.exists(&lost).unwrap());
    let key = Key::new(&resource);
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testCloseAfterTheServerEndedTheConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let _clock = time_sensitive();
    let store = store_with_dsn();
    let resource = test_method("testCloseAfterTheServerEndedTheConnection");
    let key = Key::new(&resource);
    store.save(&key).unwrap();
    kill_connection_holding(&key);
    php::sleep(1);

    store.close().unwrap();

    assert_pdo_exception(store.exists(&key));

    store.close().unwrap();
    let key = Key::new(&resource);
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
}
