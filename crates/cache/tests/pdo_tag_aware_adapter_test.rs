//! PdoTagAwareAdapterTest.php at symfony/cache: `new
//! PdoTagAwareAdapter('sqlite:'.$dbFile, 'ns', $defaultLifetime)`, with the
//! tests that it inherits from AbstractPdoAdapterTestCase.php
//! (`abstract_pdo_adapter_test_case`) and AdapterTestCase.php
//! (`adapter_test_case`) and those of TagAwareTestTrait.php
//! (`tag_aware_test_trait`, whose `testGetMetadata` replaces
//! `AdapterTestCase`'s). `testOptionsAreNotExposedInTrace` is `n/a`: a Rust
//! error has no trace with arguments.
//!
//! Upstream: symfony/cache Tests/Adapter/PdoTagAwareAdapterTest.php Tests/Adapter/AbstractPdoAdapterTestCase.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::pdo_adapter::{ConnOrDsn, Options, PdoConnection};
use php2rs_rustfony_cache::pdo_tag_aware_adapter::{PdoTagAwareAdapter, TagOptions};
use php2rs_rustfony_cache::{PruneableInterface, TagAwareAdapterInterface};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache_contracts::ItemInterface;

use crate::abstract_pdo_adapter_test_case::{
    self as pdo_cases, PdoCase, PdoMock, RecordingPdo, StatementMock,
};
use crate::{adapter_test_case as cases, tag_aware_test_trait as tag_cases};

/// `new PdoTagAwareAdapter($connOrDsn, $namespace, $defaultLifetime)`.
fn pool(conn_or_dsn: ConnOrDsn, namespace: &[u8], default_lifetime: i64) -> PdoTagAwareAdapter {
    PdoTagAwareAdapter::create(
        conn_or_dsn,
        namespace,
        default_lifetime,
        Options::default(),
        TagOptions::default(),
        None,
    )
    .unwrap()
}

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = PdoTagAwareAdapter;

    const LABEL: &'static str = "pdo-tag-aware";

    fn create(dir: &[u8], default_lifetime: i64) -> PdoTagAwareAdapter {
        pool(pdo_cases::set_up(dir), b"ns", default_lifetime)
    }
}

impl PdoCase for Case {
    fn connection(cache: &PdoTagAwareAdapter) -> PdoConnection {
        cache.backend().get_connection().unwrap()
    }
}

impl cases::PruneCase for Case {
    fn is_pruned(cache: &PdoTagAwareAdapter, name: &[u8]) -> bool {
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
fn testInvalidTag() {
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    tag_cases::test_tags_are_cleaned_on_save::<Case>();
}

#[test]
fn testTagsAreCleanedOnDelete() {
    tag_cases::test_tags_are_cleaned_on_delete::<Case>();
}

#[test]
fn testTagsAreKeptOnSaveAfterConcurrentRemoval() {
    tag_cases::test_tags_are_kept_on_save_after_concurrent_removal::<Case>();
}

#[test]
fn testTagItemExpiry() {
    tag_cases::test_tag_item_expiry::<Case>();
}

#[test]
fn testGetMetadata() {
    tag_cases::test_get_metadata::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    tag_cases::test_namespaces_and_tags::<Case>();
}

#[test]
fn testKeysCannotOverwriteTags() {
    tag_cases::test_keys_cannot_overwrite_tags::<Case>();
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

/// `$pool->save($pool->getItem($key)->set($value)->tag($tags))`.
fn save(pool: &PdoTagAwareAdapter, key: &[u8], value: &str, tags: &[&str]) {
    let mut item = pool.get_item(key).unwrap();
    item.set(Value::from(value));
    for tag in tags {
        item.tag(&Value::from(*tag)).unwrap();
    }
    pool.save(&item);
}

#[test]
fn testDeletedItemIsNotInvalidatedByItsFormerTags() {
    let pool = cases::create_cache_pool::<Case>("testDeletedItemIsNotInvalidatedByItsFormerTags");
    save(&pool, b"deleted_item", "foo", &["former_tag"]);
    pool.delete_item(b"deleted_item").unwrap();

    save(&pool, b"deleted_item", "bar", &[]);
    pool.cache.invalidate_tags(&[b"former_tag"]).unwrap();

    assert!(pool.get_item(b"deleted_item").unwrap().is_hit());
}

#[test]
fn testStatementsDoNotMixNamedAndPositionalParameters() {
    let created =
        cases::create_cache_pool::<Case>("testStatementsDoNotMixNamedAndPositionalParameters");
    let dsn = pdo_cases::dsn(&created.dir());
    let pdo = RecordingPdo::new(dsn.strip_prefix("sqlite:"));

    let pool = pool(
        ConnOrDsn::Pdo(PdoConnection::from_connection(pdo.clone(), "sqlite")),
        b"ns",
        0,
    );
    save(&pool, b"foo", "bar", &["tag1", "tag2"]);
    save(&pool, b"foo", "bar", &["tag1"]);
    pool.delete_item(b"foo").unwrap();
    pool.invalidate_tags(&[b"tag1"]).unwrap();

    let queries = pdo.queries.lock().unwrap().clone();
    assert_ne!(queries, [] as [String; 0]);
    for query in queries {
        let named = query
            .split(':')
            .skip(1)
            .any(|rest| rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
        assert!(
            !(query.contains('?') && named),
            "Query \"{query}\" mixes named and positional parameters."
        );
    }
}

/// A mock of `\PDO` whose driver is `pgsql`.
fn pgsql(pdo: &Arc<PdoMock>) -> ConnOrDsn {
    ConnOrDsn::Pdo(PdoConnection::from_connection(pdo.clone(), "pgsql"))
}

#[test]
fn testInvalidateTagsWithMissingTableWhenExecutionIsDeferred() {
    let pdo = PdoMock::new([StatementMock([false].into())]);

    assert!(
        pool(pgsql(&pdo), b"", 0)
            .invalidate_tags(&[b"unused"])
            .unwrap()
    );
    assert!(pdo.statements.lock().unwrap().is_empty());
    assert!(pdo.executed.lock().unwrap().is_empty());
}

#[test]
fn testPruneCreatesMissingTagsTableWhenExecutionIsDeferred() {
    let pdo = PdoMock::new([
        StatementMock([true].into()),
        StatementMock([false, true].into()),
    ]);

    assert!(PruneableInterface::prune(&pool(pgsql(&pdo), b"", 0)));
    assert!(pdo.statements.lock().unwrap().is_empty());
    assert_eq!(2, pdo.executed.lock().unwrap().len());
}

/// `tempnam(sys_get_temp_dir(), 'sf_sqlite_cache')`, removed on drop.
struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("sf_sqlite_cache-{name}-{}", std::process::id())))
    }

    fn pool(&self) -> PdoTagAwareAdapter {
        let dsn = format!("sqlite:{}", self.0.display());
        pool(ConnOrDsn::Dsn(dsn), b"", 0)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn testPruneWithoutTables() {
    let file = TempFile::new("prune");
    let pool = file.pool();

    assert!(PruneableInterface::prune(&pool));
    assert!(PruneableInterface::prune(&pool));
}

#[test]
fn testInvalidateTagsWithoutTables() {
    let file = TempFile::new("invalidate");
    let pool = file.pool();

    assert!(pool.invalidate_tags(&[b"foo"]).unwrap());
    assert!(pool.invalidate_tags(&[b"foo"]).unwrap());
}

#[test]
fn testClearedItemIsNotInvalidatedByItsFormerTags() {
    let created =
        cases::create_cache_pool::<Case>("testClearedItemIsNotInvalidatedByItsFormerTags");
    save(&created, b"cleared_item", "foo", &["former_tag"]);
    let other_pool = pool(ConnOrDsn::Dsn(pdo_cases::dsn(&created.dir())), b"other", 0);
    save(&other_pool, b"kept_item", "foo", &["kept_tag"]);
    created.clear();

    save(&created, b"cleared_item", "bar", &[]);
    created.cache.invalidate_tags(&[b"former_tag"]).unwrap();

    assert!(created.get_item(b"cleared_item").unwrap().is_hit());

    other_pool.invalidate_tags(&[b"kept_tag"]).unwrap();

    assert!(!other_pool.get_item(b"kept_item").unwrap().is_hit());
}

#[test]
fn testInvalidatedTagDoesNotDeleteItemSavedAgainWithoutIt() {
    let pool =
        cases::create_cache_pool::<Case>("testInvalidatedTagDoesNotDeleteItemSavedAgainWithoutIt");
    save(&pool, b"invalidated_item", "foo", &["invalidated_tag"]);
    pool.cache.invalidate_tags(&[b"invalidated_tag"]).unwrap();

    save(&pool, b"invalidated_item", "bar", &[]);
    pool.cache.invalidate_tags(&[b"invalidated_tag"]).unwrap();

    assert!(pool.get_item(b"invalidated_item").unwrap().is_hit());
}

#[test]
fn testItemSavedDuringInvalidationKeepsItsTags() {
    let created = cases::create_cache_pool::<Case>("testItemSavedDuringInvalidationKeepsItsTags");
    let dsn = pdo_cases::dsn(&created.dir());
    let pdo = RecordingPdo::new(dsn.strip_prefix("sqlite:"));
    let connection = PdoConnection::from_connection(pdo.clone(), "sqlite");
    let racing_pool = pool(ConnOrDsn::Pdo(connection), b"race", 0);
    let other_pool = pool(ConnOrDsn::Dsn(dsn), b"race", 0);

    save(&racing_pool, b"k", "foo", &["t"]);
    let before_tags_delete = Box::new(move || save(&other_pool, b"k", "bar", &["t"]));
    *pdo.before.lock().unwrap() = Some(("DELETE FROM cache_tags", before_tags_delete));
    racing_pool.invalidate_tags(&[b"t"]).unwrap();
    assert!(pdo.before.lock().unwrap().is_none());
    assert!(racing_pool.get_item(b"k").unwrap().is_hit());

    racing_pool.invalidate_tags(&[b"t"]).unwrap();
    assert!(!racing_pool.get_item(b"k").unwrap().is_hit());
}

#[test]
fn testKeysEncodedForPostgreSQLAreFound() {
    let created = cases::create_cache_pool::<Case>("testKeysEncodedForPostgreSQLAreFound");
    save(&created, b"create_tables", "foo", &["create_tables"]);

    let dsn = pdo_cases::dsn(&created.dir());
    let pdo = RecordingPdo::new(dsn.strip_prefix("sqlite:"));
    *pdo.server_version.lock().unwrap() = Some("16.0");
    let connection = PdoConnection::from_connection(pdo, "pgsql");
    let cache = pool(ConnOrDsn::Pdo(connection), b"pgsql", 0);

    for key in [&b"john%40example.com"[..], b"a\0b", b"\xe9"] {
        save(&cache, key, "value", &["100%"]);
        assert!(cache.get_item(key).unwrap().is_hit());
        assert!(cache.invalidate_tags(&[b"100%"]).unwrap());
        assert!(!cache.get_item(key).unwrap().is_hit());
    }
}
