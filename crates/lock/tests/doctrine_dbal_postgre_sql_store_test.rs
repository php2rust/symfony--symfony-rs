//! Upstream: symfony/lock Tests/Store/DoctrineDbalPostgreSqlStoreTest.php
//!
//! The tests need a PostgreSQL server at `POSTGRES_HOST` (user `postgres`,
//! password `password`) and skip without one. They run one at a time.
//! `pg_connect()`'s waiting connection in
//! `testFailedDemotionKeepsTheWriteLock` is a second DBAL connection whose
//! query runs in a thread.

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::{
    BlockingSharedLockStoreInterface as _, BlockingStoreInterface as _,
    PersistingStoreInterface as _, SharedLockStoreInterface as _,
};
use php2rs_rustfony_lock::store::doctrine_dbal_postgre_sql_store::DoctrineDbalPostgreSqlStore;
use php2rs_rustfony_lock::store::doctrine_dbal_store::DbalConnOrUrl;
use php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory;
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{Configuration, Connection, DriverManager, ParameterTypes};
use rstest::rstest;

use crate::support::method;
use crate::{
    abstract_store_test_case as base, blocking_store_test_trait as blocking,
    database_support as db, shared_lock_store_test_trait as shared,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\DoctrineDbalPostgreSqlStoreTest";

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\DoctrineDbalPostgreSqlStoreTest", name)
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

/// The lock of the server; `None` (the test skips) without
/// `POSTGRES_HOST`.
fn setup() -> Option<MutexGuard<'static, ()>> {
    db::postgres_host()?;
    Some(db::postgres_guard())
}

/// `createPostgreSqlConnection()`.
fn create_postgre_sql_connection() -> Arc<Connection> {
    let host = std::env::var("POSTGRES_HOST").unwrap();
    get_dbal_connection(&format!("pdo-pgsql://postgres:password@{host}"))
}

/// `new DoctrineDbalPostgreSqlStore($conn)`.
fn store_on(conn: &Arc<Connection>) -> DoctrineDbalPostgreSqlStore {
    DoctrineDbalPostgreSqlStore::new(DbalConnOrUrl::Connection(Arc::clone(conn))).unwrap()
}

/// `new DoctrineDbalPostgreSqlStore('pgsql+advisory://postgres:password@'
/// .getenv('POSTGRES_HOST'))`.
fn store_with_dsn() -> DoctrineDbalPostgreSqlStore {
    let host = std::env::var("POSTGRES_HOST").unwrap();
    DoctrineDbalPostgreSqlStore::new(DbalConnOrUrl::Url(format!(
        "pgsql+advisory://postgres:password@{host}"
    )))
    .unwrap()
}

/// `getStore()`.
fn get_store() -> DoctrineDbalPostgreSqlStore {
    store_on(&create_postgre_sql_connection())
}

/// `$conn->executeStatement($sql)`.
fn execute_statement(conn: &Connection, sql: &str) {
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
fn testSharedLockReadFirst() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_read_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockWriteFirst() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_write_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockReleaseReadLockFirstWriteSecondReadThird() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_release_read_lock_first_write_second_read_third(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromote() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_promote(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromoteAllowed() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_promote_allowed(&get_store(), CLASS);
}

#[test]
fn testSharedLockDemote() {
    let Some(_guard) = setup() else {
        return;
    };
    shared::shared_lock_demote(&get_store(), CLASS);
}

/// `getInvalidDrivers()`: a URL, and a SQLite connection.
#[test]
fn testInvalidDriver() {
    let cases = [
        DbalConnOrUrl::Url("sqlite:///tmp/foo.db".to_owned()),
        DbalConnOrUrl::Connection(get_dbal_connection("sqlite:///tmp/foo.db")),
    ];
    for conn_or_dsn in cases {
        let result = DoctrineDbalPostgreSqlStore::new(conn_or_dsn)
            .and_then(|store| store.exists(&Key::new("foo")));

        let e = result.unwrap_err();
        assert!(
            e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
            "{e:?}"
        );
        assert!(
            e.message().contains(
                "The adapter \"Symfony\\Component\\Lock\\Store\\DoctrineDbalPostgreSqlStore\" does not support"
            ),
            "{e:?}"
        );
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

#[test]
fn testInternalStoreIsFreedWithTheConnection() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);
    store
        .save(&Key::new(test_method(
            "testInternalStoreIsFreedWithTheConnection",
        )))
        .unwrap();

    let internal_store = Arc::downgrade(&store.internal_store());
    // unset($store, $conn): the store holds the last handle of the
    // connection, so the connection goes with the store
    drop(conn);
    drop(store);

    assert!(internal_store.upgrade().is_none());
}

/// `$waitSaveError instanceof DBALException`.
fn assert_dbal_exception(result: php2rs_rustfony_lock::exception::Result<()>, message: &str) {
    let e = result.expect_err(message);
    assert!(e.is_a("Doctrine\\DBAL\\Exception"), "{message}: {e:?}");
}

#[test]
fn testWaitAndSaveAfterConflictReleasesLockFromInternalStore() {
    let Some(_guard) = setup() else {
        return;
    };
    let method = test_method("testWaitAndSaveAfterConflictReleasesLockFromInternalStore");
    let store1 = get_store();
    let conn = create_postgre_sql_connection();
    let store2 = store_on(&conn);

    let store1_key = Key::new(&method);

    store1.save(&store1_key).unwrap();

    // set a low time out then try to wait and save, which will fail
    // because the key is already set above.
    execute_statement(&conn, "SET statement_timeout = 1");
    assert_dbal_exception(
        store2.wait_and_save(&Key::new(&method)),
        "waitAndSave should have thrown",
    );
    execute_statement(&conn, "SET statement_timeout = 0");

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
fn testWaitAndSaveReadAfterConflictReleasesLockFromInternalStore() {
    let Some(_guard) = setup() else {
        return;
    };
    let method = test_method("testWaitAndSaveReadAfterConflictReleasesLockFromInternalStore");
    let store1 = get_store();
    let conn = create_postgre_sql_connection();
    let store2 = store_on(&conn);

    let store1_key = Key::new(&method);

    store1.save(&store1_key).unwrap();

    // set a low time out then try to wait and save, which will fail
    // because the key is already set above.
    execute_statement(&conn, "SET statement_timeout = 1");
    assert_dbal_exception(
        store2.wait_and_save_read(&Key::new(&method)),
        "waitAndSaveRead should have thrown",
    );

    store1.delete(&store1_key).unwrap();
    assert!(!store1.exists(&store1_key).unwrap());

    let store2_key = Key::new(&method);
    // since the lock is going to be acquired in read mode and is not exclusive
    // this won't every throw a LockConflictedException as it would from
    // waitAndSave, but it will hang indefinitely as it waits for postgres
    // so set a time out of 2 seconds here so the test doesn't just sit forever
    execute_statement(&conn, "SET statement_timeout = 2000");
    store2.wait_and_save_read(&store2_key).unwrap();

    assert!(store2.exists(&store2_key).unwrap());
}

#[test]
fn testFailedPromotionKeepsTheReadLock() {
    let Some(_guard) = setup() else {
        return;
    };
    let store1 = get_store();
    let store2 = get_store();

    let resource = test_method("testFailedPromotionKeepsTheReadLock");
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store1.save_read(&key1).unwrap();
    store2.save_read(&key2).unwrap();

    let e = store1
        .save(&key1)
        .expect_err("The store shouldn't promote a read lock shared with another connection");
    assert!(e.is_conflicted(), "{e:?}");

    assert!(store1.exists(&key1).unwrap());

    store1.delete(&key1).unwrap();
    store2.save(&key2).unwrap();
    assert!(store2.exists(&key2).unwrap());
}

#[test]
fn testFailedBlockingPromotionKeepsTheReadLock() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store1 = store_on(&conn);
    let store2 = get_store();

    let resource = test_method("testFailedBlockingPromotionKeepsTheReadLock");
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store1.save_read(&key1).unwrap();
    store2.save_read(&key2).unwrap();

    execute_statement(&conn, "SET statement_timeout = 1");
    assert_dbal_exception(
        store1.wait_and_save(&key1),
        "The store shouldn't promote a read lock shared with another connection",
    );
    execute_statement(&conn, "SET statement_timeout = 0");

    assert!(store1.exists(&key1).unwrap());

    store1.delete(&key1).unwrap();
    store2.save(&key2).unwrap();
    assert!(store2.exists(&key2).unwrap());
}

/// `$conn->fetchOne($sql)`.
fn fetch_one(conn: &Connection, sql: &str) -> Option<Value> {
    poll(conn.fetch_one(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap()
}

#[test]
fn testFailedDemotionKeepsTheWriteLock() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);
    // Since PostgreSQL 17, the server gives the lock at once to the session
    // that holds it, so upstream's test is for the versions before.
    if fetch_one(
        &conn,
        "SELECT current_setting('server_version_num')::int >= 170000",
    ) == Some(Value::Bool(true))
    {
        return;
    }

    let key = Key::new(test_method("testFailedDemotionKeepsTheWriteLock"));
    store.save(&key).unwrap();

    // pg_connect(), with the query sent and not awaited: a thread
    let waiter = create_postgre_sql_connection();
    execute_statement(&waiter, "SET lock_timeout = 5000");
    let pid = match fetch_one(&waiter, "SELECT pg_backend_pid()") {
        Some(Value::Int(pid)) => pid,
        other => panic!("pg_backend_pid(): {other:?}"),
    };
    let lock = format!(
        "SELECT pg_advisory_lock({})",
        crc32fast::hash(key.to_string().as_bytes())
    );
    let waiting = std::thread::spawn(move || {
        poll(waiter.execute_query(&lock, &PhpArray::new(), &ParameterTypes::new()))
            .map(|_| ())
            .map_err(|e| e.message().to_string_lossy().into_owned())
    });
    while !waiting.is_finished()
        && fetch_one(
            &conn,
            &format!("SELECT count(*) FROM pg_locks WHERE NOT granted AND pid = {pid}"),
        ) == Some(Value::Int(0))
    {
        php2rs_rustfony_lock::php::usleep(10_000);
    }

    let e = store.save_read(&key).expect_err(
        "The store shouldn't demote a write lock while another connection waits for it",
    );
    assert!(e.is_conflicted(), "{e:?}");

    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    // PGSQL_TUPLES_OK
    assert_eq!(Ok(()), waiting.join().unwrap());
}

#[test]
fn testSaveAfterTheSessionIsLost() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);

    let method = test_method("testSaveAfterTheSessionIsLost");
    let key1 = Key::new(&method);
    store.save(&key1).unwrap();

    conn.close();
    store.delete(&key1).unwrap();

    let key2 = Key::new(&method);
    store.save(&key2).unwrap();

    assert!(store.exists(&key2).unwrap());
    assert!(!store.exists(&key1).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key2).unwrap());
}

#[test]
fn testSaveAfterTheSessionIsLostWithAReadLock() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);

    let method = test_method("testSaveAfterTheSessionIsLostWithAReadLock");
    let key1 = Key::new(&method);
    store.save_read(&key1).unwrap();

    conn.close();
    store.delete(&key1).unwrap();

    let key2 = Key::new(&method);
    store.save(&key2).unwrap();

    assert!(store.exists(&key2).unwrap());
    assert!(!store.exists(&key1).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key2).unwrap());
}

#[test]
fn testSaveAfterTheSessionIsLostWithoutDelete() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);

    let method = test_method("testSaveAfterTheSessionIsLostWithoutDelete");
    let key1 = Key::new(&method);
    store.save(&key1).unwrap();

    conn.close();
    assert!(!store.exists(&key1).unwrap());

    let key2 = Key::new(&method);
    store.save(&key2).unwrap();

    assert!(store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key2).unwrap());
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
    let conn = create_postgre_sql_connection();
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
    let conn = db::primary_read_replica_connection("pdo_pgsql", &create_postgre_sql_connection());
    let store = store_on(&conn);

    let key = Key::new(test_method("testLockIsHeldOnThePrimaryServer"));
    store.save(&key).unwrap();
    assert!(conn.is_connected_to_primary());

    execute_statement(&conn, "SELECT 1");
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[rstest]
#[case::exclusive(false)]
#[case::shared(true)]
fn testDeleteLeavesTransactionLockOnTheSameKey(#[case] shared: bool) {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);
    let key = Key::new(test_method("testDeleteLeavesTransactionLockOnTheSameKey"));
    poll(conn.begin_transaction()).unwrap();
    execute_statement(
        &conn,
        &format!(
            "SELECT pg_advisory_xact_lock{}({})",
            if shared { "_shared" } else { "" },
            crc32fast::hash(key.resource().as_bytes())
        ),
    );
    if shared {
        store.save_read(&key).unwrap();
    } else {
        store.save(&key).unwrap();
    }
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
    poll(conn.roll_back()).unwrap();
}

#[test]
fn testDifferentAdvisoryKeyWithSameLowBitsDoesNotKeepLockAlive() {
    let Some(_guard) = setup() else {
        return;
    };
    let conn = create_postgre_sql_connection();
    let store = store_on(&conn);
    let key = Key::new(test_method(
        "testDifferentAdvisoryKeyWithSameLowBitsDoesNotKeepLockAlive",
    ));
    store.save(&key).unwrap();

    execute_statement(&conn, "SELECT pg_advisory_unlock_all()");
    execute_statement(
        &conn,
        &format!(
            "SELECT pg_advisory_lock(4294967296 + {})",
            crc32fast::hash(key.resource().as_bytes())
        ),
    );

    assert!(!store.exists(&key).unwrap());
}
