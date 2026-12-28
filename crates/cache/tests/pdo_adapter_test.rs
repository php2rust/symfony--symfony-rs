//! PdoAdapterTest.php at symfony/cache: `new PdoAdapter('sqlite:'.$dbFile,
//! 'ns', $defaultLifetime)`, with the tests that it inherits from
//! AbstractPdoAdapterTestCase.php (`abstract_pdo_adapter_test_case`) and
//! AdapterTestCase.php (`adapter_test_case`).
//! `testLifetimeEndingAfter2038WithPostgreSQL` is `n/a` (upstream skips it
//! without a PostgreSQL server; only `sqlite:` DSNs connect here).
//!
//! Upstream: symfony/cache Tests/Adapter/PdoAdapterTest.php Tests/Adapter/AbstractPdoAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::Weak;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_rustfony_cache::pdo_adapter::{ConnOrDsn, Options, PdoAdapter, PdoConnection};
use php2rs_rustfony_cache::{AdapterInterface, PruneableInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};

use crate::abstract_pdo_adapter_test_case::{self as pdo_cases, PdoCase, RecordingPdo, dsn};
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
