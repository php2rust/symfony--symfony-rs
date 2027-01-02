//! Upstream: symfony/lock Tests/Store/PostgreSqlStoreTest.php
//!
//! The tests need a PostgreSQL server at `POSTGRES_HOST` (user `postgres`,
//! password `password`) and skip without one. They run one at a time.
//! `pg_connect()`'s waiting connection in
//! `testFailedDemotionKeepsTheWriteLock` is a second `Pdo` whose query
//! runs in a thread.

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::pdo::{Pdo, PdoInterface as _};
use php2rs_rustfony_lock::persisting_store_interface::{
    BlockingSharedLockStoreInterface as _, BlockingStoreInterface as _,
    PersistingStoreInterface as _, SharedLockStoreInterface as _,
};
use php2rs_rustfony_lock::store::postgre_sql_store::{
    PostgreSqlConnOrDsn, PostgreSqlStore, PostgreSqlStoreOptions,
};
use php2rs_rustfony_lock::{Key, php};
use rstest::rstest;

use crate::support::{method, time_sensitive};
use crate::{
    abstract_store_test_case as base, blocking_store_test_trait as blocking,
    database_support as db, shared_lock_store_test_trait as shared,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\PostgreSqlStoreTest";

/// `__METHOD__` of a test of this class.
fn test_method(name: &str) -> String {
    method("Store\\PostgreSqlStoreTest", name)
}

/// `getPostgresHost()` and the lock of the server; `None` (the test
/// skips) without `POSTGRES_HOST`.
fn setup() -> Option<(String, MutexGuard<'static, ()>)> {
    let host = db::postgres_host()?;
    Some((host, db::postgres_guard()))
}

/// `getStore()`.
fn get_store_on(host: &str) -> PostgreSqlStore {
    PostgreSqlStore::with_dsn(
        &format!("pgsql:host={host}"),
        Some("postgres"),
        Some("password"),
    )
    .unwrap()
}

/// `getStore()` for the trait tests.
fn get_store() -> PostgreSqlStore {
    get_store_on(&std::env::var("POSTGRES_HOST").unwrap())
}

/// `new \PDO('pgsql:host='.$host, 'postgres', 'password')` with
/// `ERRMODE_EXCEPTION`.
fn pdo(host: &str) -> Arc<Pdo> {
    Arc::new(
        Pdo::new(
            &format!("pgsql:host={host}"),
            Some("postgres"),
            Some("password"),
        )
        .unwrap(),
    )
}

/// `new PostgreSqlStore($pdo)`.
fn store_on(pdo: &Arc<Pdo>) -> PostgreSqlStore {
    PostgreSqlStore::new(
        PostgreSqlConnOrDsn::Pdo(
            Arc::clone(pdo) as Arc<dyn php2rs_rustfony_lock::pdo::PdoInterface>
        ),
        PostgreSqlStoreOptions::default(),
    )
    .unwrap()
}

#[test]
fn testSave() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    base::delete_isolated(&get_store(), CLASS);
}

#[test]
fn testBlockingLocks() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    blocking::blocking_locks(get_store);
}

#[test]
fn testSharedLockReadFirst() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    shared::shared_lock_read_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockWriteFirst() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    shared::shared_lock_write_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockReleaseReadLockFirstWriteSecondReadThird() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    shared::shared_lock_release_read_lock_first_write_second_read_third(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromote() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    shared::shared_lock_promote(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromoteAllowed() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    shared::shared_lock_promote_allowed(&get_store(), CLASS);
}

#[test]
fn testSharedLockDemote() {
    let Some((_host, _guard)) = setup() else {
        return;
    };
    shared::shared_lock_demote(&get_store(), CLASS);
}

#[test]
fn testInvalidDriver() {
    // upstream's "sqlite:/tmp/foo.db"; Windows has no /tmp
    let file = std::env::temp_dir().join("foo.db");
    let dsn = format!("sqlite:{}", file.display());
    let store = PostgreSqlStore::with_dsn(&dsn, None, None).unwrap();

    let e = store.exists(&Key::new("foo")).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert!(
        e.message().contains(
            "The adapter \"Symfony\\Component\\Lock\\Store\\PostgreSqlStore\" does not support"
        ),
        "{e:?}"
    );
}

#[test]
fn testSaveAfterConflict() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store1 = get_store_on(&host);
    let store2 = get_store_on(&host);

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
fn testWaitAndSaveOnANewConnectionAfterTheOldOneIsFreed() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let method = test_method("testWaitAndSaveOnANewConnectionAfterTheOldOneIsFreed");
    {
        let pdo = pdo(&host);
        store_on(&pdo).save(&Key::new(&method)).unwrap();
    }

    // PHP reuses the object id of the freed connection for the new one
    let pdo = pdo(&host);
    pdo.exec("SET lock_timeout = 5000").unwrap();
    let store = store_on(&pdo);

    let key = Key::new(&method);
    // the server can still be ending the old session
    store.wait_and_save(&key).unwrap();
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
}

/// `$waitSaveError instanceof \PDOException`.
fn assert_pdo_exception(result: php2rs_rustfony_lock::exception::Result<()>, message: &str) {
    let e = result.expect_err(message);
    assert!(e.is_a("PDOException"), "{message}: {e:?}");
}

#[test]
fn testWaitAndSaveAfterConflictReleasesLockFromInternalStore() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let method = test_method("testWaitAndSaveAfterConflictReleasesLockFromInternalStore");
    let store1 = get_store_on(&host);
    let pdo = pdo(&host);
    let store2 = store_on(&pdo);

    let store1_key = Key::new(&method);

    store1.save(&store1_key).unwrap();

    // set a low time out then try to wait and save, which will fail
    // because the key is already set above.
    pdo.exec("SET statement_timeout = 1").unwrap();
    assert_pdo_exception(
        store2.wait_and_save(&Key::new(&method)),
        "waitAndSave should have thrown",
    );
    pdo.exec("SET statement_timeout = 0").unwrap();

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
    let Some((host, _guard)) = setup() else {
        return;
    };
    let method = test_method("testWaitAndSaveReadAfterConflictReleasesLockFromInternalStore");
    let store1 = get_store_on(&host);
    let pdo = pdo(&host);
    let store2 = store_on(&pdo);

    let store1_key = Key::new(&method);

    store1.save(&store1_key).unwrap();

    // set a low time out then try to wait and save, which will fail
    // because the key is already set above.
    pdo.exec("SET statement_timeout = 1").unwrap();
    assert_pdo_exception(
        store2.wait_and_save_read(&Key::new(&method)),
        "waitAndSave should have thrown",
    );

    store1.delete(&store1_key).unwrap();
    assert!(!store1.exists(&store1_key).unwrap());

    let store2_key = Key::new(&method);
    // since the lock is going to be acquired in read mode and is not exclusive
    // this won't every throw a LockConflictedException as it would from
    // waitAndSave, but it will hang indefinitely as it waits for postgres
    // so set a time out of 2 seconds here so the test doesn't just sit forever
    pdo.exec("SET statement_timeout = 20000").unwrap();
    store2.wait_and_save_read(&store2_key).unwrap();

    assert!(store2.exists(&store2_key).unwrap());
}

#[test]
fn testFailedPromotionKeepsTheReadLock() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store1 = get_store_on(&host);
    let store2 = get_store_on(&host);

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
    let Some((host, _guard)) = setup() else {
        return;
    };
    let pdo = pdo(&host);
    let store1 = store_on(&pdo);
    let store2 = get_store_on(&host);

    let resource = test_method("testFailedBlockingPromotionKeepsTheReadLock");
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store1.save_read(&key1).unwrap();
    store2.save_read(&key2).unwrap();

    pdo.exec("SET statement_timeout = 1").unwrap();
    assert_pdo_exception(
        store1.wait_and_save(&key1),
        "The store shouldn't promote a read lock shared with another connection",
    );
    pdo.exec("SET statement_timeout = 0").unwrap();

    assert!(store1.exists(&key1).unwrap());

    store1.delete(&key1).unwrap();
    store2.save(&key2).unwrap();
    assert!(store2.exists(&key2).unwrap());
}

#[test]
fn testFailedDemotionKeepsTheWriteLock() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let pdo = pdo(&host);
    let store = store_on(&pdo);
    // Since PostgreSQL 17, the server gives the lock at once to the session
    // that holds it, so upstream's test is for the versions before.
    if pdo
        .query_column("SELECT current_setting('server_version_num')::int >= 170000")
        .unwrap()
        == Value::Bool(true)
    {
        return;
    }

    let key = Key::new(test_method("testFailedDemotionKeepsTheWriteLock"));
    store.save(&key).unwrap();

    // pg_connect(), with the query sent and not awaited: a thread
    let waiter = Pdo::new(
        &format!("pgsql:host={host}"),
        Some("postgres"),
        Some("password"),
    )
    .unwrap();
    waiter.exec("SET lock_timeout = 5000").unwrap();
    let pid = waiter.query_column("SELECT pg_backend_pid()").unwrap();
    let pid = match pid {
        Value::Int(pid) => pid,
        other => panic!("pg_backend_pid(): {other:?}"),
    };
    let lock = format!(
        "SELECT pg_advisory_lock({})",
        crc32fast::hash(key.to_string().as_bytes())
    );
    let waiting = std::thread::spawn(move || waiter.query_column(&lock));
    while !waiting.is_finished()
        && pdo
            .query_column(&format!(
                "SELECT count(*) FROM pg_locks WHERE NOT granted AND pid = {pid}"
            ))
            .unwrap()
            == Value::Int(0)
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
    assert!(waiting.join().unwrap().is_ok());
}

#[test]
fn testSaveAfterTheSessionLostTheLock() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let pdo = pdo(&host);
    let store = store_on(&pdo);

    let method = test_method("testSaveAfterTheSessionLostTheLock");
    let key1 = Key::new(&method);
    store.save(&key1).unwrap();

    pdo.exec("SELECT pg_advisory_unlock_all()").unwrap();
    assert!(!store.exists(&key1).unwrap());

    let key2 = Key::new(&method);
    store.save(&key2).unwrap();

    assert!(store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key2).unwrap());
}

/// `$conn->get()` of the `WeakReference` is `is_connected()`.
#[test]
fn testCloseClosesTheConnection() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store = get_store_on(&host);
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
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store = get_store_on(&host);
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
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store = store_on(&pdo(&host));

    store.close().unwrap();

    assert!(store.is_connected());
}

/// Ends the connections of an application: `SELECT
/// pg_terminate_backend(pid, 5000) ...` gives true.
fn terminate_backend(host: &str, application_name: &str) {
    let terminated = pdo(host)
        .query_column(&format!(
            "SELECT pg_terminate_backend(pid, 5000) FROM pg_stat_activity WHERE application_name = '{application_name}'"
        ))
        .unwrap();
    assert_eq!(Value::Bool(true), terminated);
}

/// `new PostgreSqlStore($dsn.';application_name='.$name)`.
fn store_of_application(host: &str, application_name: &str) -> PostgreSqlStore {
    PostgreSqlStore::with_dsn(
        &format!(
            "pgsql:host={host};user=postgres;password=password;application_name={application_name}"
        ),
        None,
        None,
    )
    .unwrap()
}

#[test]
fn testReconnectsAfterTheServerEndedTheConnection() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let _clock = time_sensitive();
    let store = store_of_application(&host, "sf_postgresql_store");
    let resource = test_method("testReconnectsAfterTheServerEndedTheConnection");
    let lost = Key::new(&resource);
    store.save(&lost).unwrap();
    terminate_backend(&host, "sf_postgresql_store");
    php::sleep(1);

    let e = store
        .save(&Key::new("other"))
        .expect_err("Losing the locks of the session should be reported.");
    assert!(e.is_a("PDOException"), "{e:?}");

    assert!(!store.exists(&lost).unwrap());
    let key = Key::new(&resource);
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
}

#[test]
fn testCloseAfterTheServerEndedTheConnection() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let _clock = time_sensitive();
    let store = store_of_application(&host, "sf_postgresql_store_close");
    let key = Key::new(test_method("testCloseAfterTheServerEndedTheConnection"));
    store.save(&key).unwrap();
    store.delete(&key).unwrap();
    terminate_backend(&host, "sf_postgresql_store_close");
    php::sleep(1);

    store.close().unwrap();

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
}

#[rstest]
#[case::exclusive(false)]
#[case::shared(true)]
fn testDeleteLeavesTransactionLockOnTheSameKey(#[case] shared: bool) {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let conn = pdo(&host);
    let store = store_on(&conn);
    let key = Key::new(test_method("testDeleteLeavesTransactionLockOnTheSameKey"));
    conn.begin_transaction().unwrap();
    conn.exec(&format!(
        "SELECT pg_advisory_xact_lock{}({})",
        if shared { "_shared" } else { "" },
        crc32fast::hash(key.resource().as_bytes())
    ))
    .unwrap();
    if shared {
        store.save_read(&key).unwrap();
    } else {
        store.save(&key).unwrap();
    }
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
    conn.roll_back().unwrap();
}

#[test]
fn testDifferentAdvisoryKeyWithSameLowBitsDoesNotKeepLockAlive() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let conn = pdo(&host);
    let store = store_on(&conn);
    let key = Key::new(test_method(
        "testDifferentAdvisoryKeyWithSameLowBitsDoesNotKeepLockAlive",
    ));
    store.save(&key).unwrap();

    conn.exec("SELECT pg_advisory_unlock_all()").unwrap();
    conn.exec(&format!(
        "SELECT pg_advisory_lock(4294967296 + {})",
        crc32fast::hash(key.resource().as_bytes())
    ))
    .unwrap();

    assert!(!store.exists(&key).unwrap());
}
