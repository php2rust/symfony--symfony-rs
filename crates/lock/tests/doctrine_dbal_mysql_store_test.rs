//! Upstream: symfony/lock Tests/Store/DoctrineDbalMysqlStoreTest.php
//!
//! The tests need a MySQL or MariaDB server at `MYSQL_HOST` and skip
//! without one. They run one at a time.

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{Key as PhpKey, PhpArray, PhpString, Value};
use php2rs_rustfony_lock::persisting_store_interface::{
    BlockingStoreInterface as _, PersistingStoreInterface as _,
};
use php2rs_rustfony_lock::store::doctrine_dbal_mysql_store::DoctrineDbalMysqlStore;
use php2rs_rustfony_lock::store::doctrine_dbal_store::DbalConnOrUrl;
use php2rs_rustfony_lock::store::in_memory_store;
use php2rs_rustfony_lock::{Key, php};
use php2rust_doctrine_dbal::cache::ArrayResult;
use php2rust_doctrine_dbal::driver::BoxFuture;
use php2rust_doctrine_dbal::platforms::{AbstractPlatform, MariaDBPlatform};
use php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory;
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{
    Configuration, Connection, ConnectionOverrides, DriverManager, Exception as DbalException,
    ParameterTypes, Result as DbalResult,
};

use crate::support::method;
use crate::{
    abstract_store_test_case as base, blocking_store_test_trait as blocking, database_support as db,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\DoctrineDbalMysqlStoreTest";

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\DoctrineDbalMysqlStoreTest", name)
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

/// `getDbalConnection($dsn)`.
fn get_dbal_connection(dsn: &str) -> Arc<Connection> {
    let params = DsnParser::new([("sqlite", "pdo_sqlite")])
        .parse(dsn.as_bytes())
        .unwrap();
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));

    Arc::new(DriverManager::get_connection(params, Some(config)).unwrap())
}

/// The lock of the server; `None` (the test skips) without `MYSQL_HOST`.
fn setup() -> Option<MutexGuard<'static, ()>> {
    db::mysql_params("")?;
    Some(db::mysql_guard())
}

/// `getMysqlDsn($scheme)`.
fn get_mysql_dsn(scheme: &str) -> String {
    let params = db::mysql_params("").unwrap();
    format!(
        "{scheme}://{}:{}@{}",
        params.user, params.password, params.host
    )
}

/// `createMysqlConnection()`.
fn connection() -> Arc<Connection> {
    get_dbal_connection(&get_mysql_dsn("pdo-mysql"))
}

/// `new DoctrineDbalMysqlStore($conn)`.
fn store_on(conn: &Arc<Connection>) -> DoctrineDbalMysqlStore {
    DoctrineDbalMysqlStore::new(DbalConnOrUrl::Connection(Arc::clone(conn))).unwrap()
}

/// `getStore()`.
fn get_store() -> DoctrineDbalMysqlStore {
    store_on(&connection())
}

/// `new DoctrineDbalMysqlStore(self::getMysqlDsn('mysql+advisory'))`.
fn store_with_dsn() -> DoctrineDbalMysqlStore {
    DoctrineDbalMysqlStore::new(DbalConnOrUrl::Url(get_mysql_dsn("mysql+advisory"))).unwrap()
}

/// `$conn->executeStatement($sql)`.
fn execute(conn: &Connection, sql: &str) {
    poll(conn.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap();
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
    let resource = "DoctrineDbalMysqlStoreTest::testResourcesDifferingOnlyByCase";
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

/// `getInvalidDrivers()`: a URL, and a SQLite connection.
#[test]
fn testInvalidDriver() {
    let cases = [
        DbalConnOrUrl::Url("sqlite:///tmp/foo.db".to_owned()),
        DbalConnOrUrl::Connection(get_dbal_connection("sqlite:///tmp/foo.db")),
    ];
    for conn_or_dsn in cases {
        let result = DoctrineDbalMysqlStore::new(conn_or_dsn)
            .and_then(|store| store.exists(&Key::new("foo")));

        let e = result.unwrap_err();
        assert!(
            e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
            "{e:?}"
        );
        assert!(
            e.message().contains(
                "The adapter \"Symfony\\Component\\Lock\\Store\\DoctrineDbalMysqlStore\" does not support"
            ),
            "{e:?}"
        );
    }
}

/// `getSupportedServerVersions()`: MySQL and MariaDB.
#[test]
fn testSupportedPlatforms() {
    for server_version in ["8.0.0", "10.6.0-MariaDB"] {
        let mut params = PhpArray::new();
        params.insert("driver", Value::from("pdo_mysql"));
        params.insert("serverVersion", Value::from(server_version));
        store_on(&Arc::new(
            DriverManager::get_connection(params, None).unwrap(),
        ));
    }
}

#[test]
fn testSaveAfterConflict() {
    let Some(_guard) = setup() else {
        return;
    };
    let store1 = get_store();
    let store2 = get_store();

    let key = Key::new(test_method("testSaveAfterConflict"));

    store1.save(&key).unwrap();
    assert!(store1.exists(&key).unwrap());

    let lock_conflicted = store2.save(&key).is_err_and(|e| e.is_conflicted());

    assert!(lock_conflicted);
    assert!(!store2.exists(&key).unwrap());

    store1.delete(&key).unwrap();

    store2.save(&key).unwrap();
    assert!(store2.exists(&key).unwrap());
}

/// `setStatementTimeout($conn, $seconds)`: MySQL expresses the statement
/// timeout in milliseconds, MariaDB in seconds.
fn set_statement_timeout(conn: &Connection, milliseconds: u32) {
    let platform = poll(conn.get_database_platform())
        .unwrap()
        .class()
        .to_owned();
    if platform.contains("MariaDB") {
        execute(
            conn,
            &format!(
                "SET SESSION max_statement_time={:.6}",
                f64::from(milliseconds) / 1000.0
            ),
        );
    } else {
        execute(
            conn,
            &format!("SET SESSION max_execution_time={milliseconds}"),
        );
    }
}

#[test]
fn testWaitAndSaveAfterConflictReleasesLockFromInternalStore() {
    let Some(_guard) = setup() else {
        return;
    };
    let method = test_method("testWaitAndSaveAfterConflictReleasesLockFromInternalStore");
    let store1 = get_store();
    let conn = connection();
    let store2 = store_on(&conn);

    let store1_key = Key::new(&method);

    store1.save(&store1_key).unwrap();

    // set a low time out then try to wait and save, which will fail
    // because the key is already set above.
    set_statement_timeout(&conn, 1);
    let e = store2
        .wait_and_save(&Key::new(&method))
        .expect_err("waitAndSave should have thrown");
    assert!(e.is_a("Doctrine\\DBAL\\Exception"), "{e:?}");
    set_statement_timeout(&conn, 0);

    store1.delete(&store1_key).unwrap();
    assert!(!store1.exists(&store1_key).unwrap());

    let store2_key = Key::new(&method);
    let lock_conflicted = store2
        .wait_and_save(&store2_key)
        .is_err_and(|e| e.is_conflicted());

    assert!(
        !lock_conflicted,
        "lock should be available now that its been remove from $store1"
    );
    assert!(store2.exists(&store2_key).unwrap());
}

#[test]
fn testCloseClosesTheConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let store = store_with_dsn();
    let conn = Arc::clone(store.connection());
    let key = Key::new(test_method("testCloseClosesTheConnection"));
    assert!(!store.exists(&key).unwrap());
    assert!(conn.is_connected());

    store.close();
    assert!(!conn.is_connected());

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
    let conn = Arc::clone(store.connection());
    let key = Key::new(test_method("testCloseKeepsTheConnectionWhileALockIsHeld"));
    store.save(&key).unwrap();

    store.close();
    assert!(conn.is_connected());
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    store.close();
    assert!(!conn.is_connected());
}

#[test]
fn testCloseKeepsAnInjectedConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = connection();
    let store = store_on(&conn);
    assert!(
        !store
            .exists(&Key::new(test_method("testCloseKeepsAnInjectedConnection")))
            .unwrap()
    );

    store.close();

    assert!(conn.is_connected());
}

#[test]
fn testLockIsHeldOnThePrimaryServer() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = db::primary_read_replica_connection("pdo_mysql", &connection());
    let store = store_on(&conn);

    let key = Key::new(test_method("testLockIsHeldOnThePrimaryServer"));
    store.save(&key).unwrap();
    assert!(conn.is_connected_to_primary());

    execute(&conn, "DO 1");
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

/// `createStub(Connection::class)` of `testWaitAndSaveOnMariaDb`:
/// `MariaDB` gives NULL when the timeout of `GET_LOCK()` is negative.
struct MariaDbStub {
    platform: MariaDBPlatform,
}

impl ConnectionOverrides for MariaDbStub {
    fn execute_query<'c, 'a>(
        &'a self,
        connection: &'c Connection,
        _sql: &'a str,
        params: &'a PhpArray,
        _types: &'a ParameterTypes,
    ) -> Option<BoxFuture<'a, Result<DbalResult<'c>, DbalException>>>
    where
        'c: 'a,
    {
        let timeout = params.get(&PhpKey::from("timeout")).map_or(0, db::int);
        let value = if timeout < 0 {
            Value::Null
        } else {
            Value::Int(1)
        };
        let rows = ArrayResult::new(vec![PhpString::from("1")], vec![PhpArray::list([value])]);
        Some(Box::pin(async move {
            Ok(DbalResult::new(Box::new(rows), connection))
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
}

#[test]
fn testWaitAndSaveOnMariaDb() {
    let conn = Arc::new(Connection::with_overrides(
        PhpArray::new(),
        Arc::new(php2rust_doctrine_dbal::driver::pdo_mysql::Driver),
        None,
        Arc::new(MariaDbStub {
            platform: MariaDBPlatform::default(),
        }),
    ));

    let store = store_on(&conn);
    let key = Key::new(test_method("testWaitAndSaveOnMariaDb"));
    store.wait_and_save(&key).unwrap();

    assert!(store.exists(&key).unwrap());
}
