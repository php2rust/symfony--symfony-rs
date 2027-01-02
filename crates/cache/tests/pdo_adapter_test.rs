//! PdoAdapterTest.php at symfony/cache: `new PdoAdapter('sqlite:'.$dbFile,
//! 'ns', $defaultLifetime)`, with the tests that it inherits from
//! AbstractPdoAdapterTestCase.php (`abstract_pdo_adapter_test_case`) and
//! AdapterTestCase.php (`adapter_test_case`).
//! `testLifetimeEndingAfter2038WithPostgreSQL` is in `pdo_servers_test`.
//!
//! Upstream: symfony/cache Tests/Adapter/PdoAdapterTest.php Tests/Adapter/AbstractPdoAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::pdo_adapter::{ConnOrDsn, Options, PdoAdapter, PdoConnection};
use php2rs_rustfony_cache::{AdapterInterface, PruneableInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use rstest::{Context, rstest};
use symfony_cache_contracts::NamespacedPoolInterface as _;

use crate::abstract_pdo_adapter_test_case::{
    self as pdo_cases, MissingTable, PdoCase, RecordingPdo, dsn,
};
use crate::adapter_test_case::{self as cases, time_sensitive};

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = PdoAdapter;

    const LABEL: &'static str = "pdo";

    fn create(dir: &[u8], default_lifetime: i64) -> PdoAdapter {
        PdoAdapter::create(
            pdo_cases::set_up(dir),
            b"ns",
            default_lifetime,
            Options::default(),
            None,
        )
        .unwrap()
    }
}

impl PdoCase for Case {
    fn connection(cache: &PdoAdapter) -> PdoConnection {
        cache.backend().get_connection().unwrap()
    }
}

impl cases::PruneCase for Case {
    fn is_pruned(cache: &PdoAdapter, name: &[u8]) -> bool {
        pdo_cases::is_pruned::<Self>(cache, name)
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

#[test]
fn testCreateConnectionReturnsStringWithLazyTrue() {
    pdo_cases::test_create_connection_returns_string_with_lazy_true();
}

#[test]
fn testCreateConnectionReturnsPDOWithLazyFalse() {
    pdo_cases::test_create_connection_returns_pdo_with_lazy_false::<Case>();
}

#[test]
fn testCleanupExpiredItems() {
    pdo_cases::test_cleanup_expired_items::<Case>();
}

#[test]
fn testDsnWithSQLite() {
    pdo_cases::test_dsn_with_sqlite::<Case>();
}

#[test]
fn testShutdownResetClosesTheConnectionCreatedFromADsn() {
    pdo_cases::test_shutdown_reset_closes_the_connection_created_from_a_dsn::<Case>();
}

#[test]
fn testShutdownResetKeepsAConnectionPassedToTheConstructor() {
    let pool =
        cases::create_cache_pool::<Case>("testShutdownResetKeepsAConnectionPassedToTheConstructor");
    let pdo = PdoConnection::new(&dsn(&pool.dir())).unwrap();
    let cache = PdoAdapter::create(
        ConnOrDsn::Pdo(pdo.clone()),
        b"",
        0,
        Options::default(),
        None,
    )
    .unwrap();
    cache.reset_pool_with(true);

    assert!(Weak::ptr_eq(
        &pdo.downgrade(),
        &cache.backend().get_connection().unwrap().downgrade()
    ));
}

#[test]
fn testLifetimeIsNotAddedToTimeOnPostgreSQL() {
    let _clock = time_sensitive();
    let pdo = RecordingPdo::new(None);
    let connection = PdoConnection::from_connection(pdo.clone(), "pgsql");
    let pool =
        PdoAdapter::create(ConnOrDsn::Pdo(connection), b"", 0, Options::default(), None).unwrap();
    pool.create_table().unwrap();
    let mut item = pool.get_item(b"key").unwrap();
    item.set(Value::from("value"));
    item.expires_after(Some(Ttl::Seconds(1)));
    assert!(pool.save(&item));

    sleep(2);
    pdo.queries.lock().unwrap().clear();

    assert!(!pool.has_item(b"key").unwrap());
    assert!(!pool.get_item(b"key").unwrap().is_hit());
    assert!(PruneableInterface::prune(&pool));

    let queries = pdo.queries.lock().unwrap().clone();
    assert_eq!(4, queries.len(), "{queries:?}");
    for query in queries {
        assert!(!query.contains("item_lifetime + item_time"), "{query}");
    }
}

#[test]
fn testClearPreservesPrefixesWithDifferentCase() {
    pdo_cases::clear_preserves_prefixes_with_different_case::<Case>();
}

fn save(pool: &PdoAdapter, key: &[u8], value: &str) -> bool {
    let mut item = pool.get_item(key).unwrap();
    item.set(Value::from(value));
    pool.save(&item)
}

#[test]
fn testLongKeyUpdateSurvivesSubNamespaceRecreation() {
    let pool = cases::create_cache_pool::<Case>("testLongKeyUpdateSurvivesSubNamespaceRecreation");
    let reports = |pool: &PdoAdapter| pool.with_sub_namespace(b"reports").unwrap();
    let key = [b'k'; 250];
    save(&reports(&pool), &key, "old");

    pool.has_item(&key).unwrap();
    assert!(save(&reports(&pool), &key, "new"));

    let other = <Case as cases::Case>::create(&pool.dir(), 0);
    assert_eq!(
        Value::from("new"),
        reports(&other).get_item(&key).unwrap().get()
    );
}

#[test]
fn testLongKeysWithTheSameXxh128HashDoNotCollide() {
    let key = |first: u8, second: u8| {
        [
            &[0xb8, 0xfe, 0x6c, 0x39, first, 0, 0, 0][..],
            &[b'-'; 56],
            &[0x7c, 0x01, 0x81, 0x2c, second, 0, 0, 0],
            &[b'-'; 184],
        ]
        .concat()
    };
    let (key1, key2) = (key(1, 2), key(2, 1));
    assert_eq!(
        twox_hash::XxHash3_128::oneshot(&key1),
        twox_hash::XxHash3_128::oneshot(&key2)
    );

    let cache = cases::create_cache_pool::<Case>("testLongKeysWithTheSameXxh128HashDoNotCollide");
    assert!(save(&cache, &key1, "value 1"));

    assert!(!cache.get_item(&key2).unwrap().is_hit());
}

/// `provideOperationsOnLockedDatabase()`.
#[rstest]
#[case::delete_item("IMMEDIATE", |pool: &PdoAdapter| pool.delete_item(b"key").unwrap())]
#[case::delete_items("IMMEDIATE", |pool: &PdoAdapter| pool.delete_items(&[b"key1", b"key2"]).unwrap())]
#[case::clear("IMMEDIATE", |pool: &PdoAdapter| pool.clear())]
#[case::prune("IMMEDIATE", |pool: &PdoAdapter| pool.prune())]
#[case::prune_locked_for_reading_too("EXCLUSIVE", |pool: &PdoAdapter| pool.prune())]
fn testLockedDatabaseIsReported(
    #[context] context: Context,
    #[case] lock: &str,
    #[case] operation: fn(&PdoAdapter) -> bool,
) {
    let directory = cases::create_cache_pool::<Case>(&format!(
        "testLockedDatabaseIsReported-{}",
        context.case.unwrap()
    ));
    let dsn = dsn(&directory.dir());
    // \PDO::ATTR_TIMEOUT => 0
    let mut options = PhpArray::new();
    options.insert(
        "db_connection_options",
        Value::Array(std::iter::once((2, Value::Int(0))).collect()),
    );
    let options = Options::from_array(&options);
    let pdo = PdoAdapter::create(ConnOrDsn::Dsn(dsn.clone()), b"", 0, options, None)
        .unwrap()
        .get_connection()
        .unwrap();
    let pool = PdoAdapter::create(ConnOrDsn::Pdo(pdo), b"ns", 0, Options::default(), None).unwrap();
    let other = PdoConnection::new(&dsn).unwrap();
    other.exec(&format!("BEGIN {lock}")).unwrap();

    let result = operation(&pool);
    other.exec("ROLLBACK").unwrap();
    assert!(!result);
}

#[test]
fn testMissingTableIsNotReported() {
    let dsn = ConnOrDsn::Dsn("sqlite::memory:".to_owned());
    let pool = PdoAdapter::create(dsn, b"", 0, Options::default(), None).unwrap();

    assert!(pool.delete_item(b"key").unwrap());
    assert!(pool.clear());
    assert!(pool.prune());
}

/// `provideMissingTableErrors()`.
#[rstest]
#[case::mysql("mysql", "42S02", 1146, "Table 'db.cache_items' doesn't exist")]
#[case::oci(
    "oci",
    "HY000",
    942,
    "OCIStmtExecute: ORA-00942: table or view does not exist"
)]
#[case::pgsql("pgsql", "42P01", 7, "ERROR:  relation \"cache_items\" does not exist")]
#[case::sqlsrv("sqlsrv", "42S02", 208, "Invalid object name 'cache_items'.")]
#[case::sqlsrv_truncate(
    "sqlsrv",
    "42000",
    4701,
    "Cannot find the object \"cache_items\" because it does not exist or you do not have permissions."
)]
fn testMissingTableIsNotReportedOnExecution(
    #[case] driver: &'static str,
    #[case] sql_state: &'static str,
    #[case] code: i64,
    #[case] message: &'static str,
) {
    let pdo = PdoConnection::from_connection(
        Arc::new(MissingTable {
            sql_state,
            code,
            message,
        }),
        driver,
    );
    let pool = PdoAdapter::create(ConnOrDsn::Pdo(pdo), b"", 0, Options::default(), None).unwrap();

    assert!(pool.delete_item(b"key").unwrap());
    assert!(pool.clear());
    assert!(pool.prune());
}
