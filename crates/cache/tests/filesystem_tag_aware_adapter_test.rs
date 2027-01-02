//! FilesystemTagAwareAdapterTest.php at symfony/cache: `new
//! FilesystemTagAwareAdapter('', $defaultLifetime)`, with the tests it
//! inherits from FilesystemAdapterTest.php and AdapterTestCase.php
//! (`adapter_test_case`) and TagAwareTestTrait.php's (`tag_aware_test_trait`,
//! whose `testGetMetadata` replaces `AdapterTestCase`'s). Upstream skips the
//! two SQL tests; they are `n/a` in the parity manifest. The
//! `FailingTagFilesystemAdapter` fixture is [`FailingTagFilesystem`].
//!
//! Upstream: symfony/cache Tests/Adapter/FilesystemTagAwareAdapterTest.php Tests/Adapter/FilesystemAdapterTest.php Tests/Adapter/AdapterTestCase.php Tests/Adapter/TagAwareTestTrait.php Tests/Fixtures/FailingTagFilesystemAdapter.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::abstract_adapter::{AbstractAdapter, Backend};
use php2rs_rustfony_cache::abstract_tag_aware_adapter::{DeletedTags, TagData, TagStorage};
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::filesystem_adapter::Unlink;
use php2rs_rustfony_cache::filesystem_tag_aware_adapter::FilesystemTagAware;
use php2rs_rustfony_cache::value_wrapper::Packed;
use php2rs_rustfony_cache::{FilesystemTagAwareAdapter, TagAwareAdapterInterface as _};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::ItemInterface;

use crate::adapter_test_case::{self as cases, time_sensitive};
use crate::{filesystem_adapter_test as filesystem_cases, tag_aware_test_trait as tag_cases};

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = FilesystemTagAwareAdapter;

    const LABEL: &'static str = "filesystem-tag-aware";

    fn create(dir: &[u8], default_lifetime: i64) -> FilesystemTagAwareAdapter {
        FilesystemTagAwareAdapter::create(b"", default_lifetime, Some(dir), None).unwrap()
    }
}

impl cases::FileCase for Case {
    fn get_file(cache: &FilesystemTagAwareAdapter, name: &[u8]) -> Vec<u8> {
        cache.backend().get_file(name)
    }
}

/// `FailingTagFilesystemAdapter`: its `doSave()` also gives the ids of the
/// added tags as failed.
#[derive(Debug)]
struct FailingTagFilesystem(FilesystemTagAware, Fails);

/// Which of the methods fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fails {
    /// `doSave()`, for the tags: `FailingTagFilesystemAdapter`.
    SaveTags,
    /// `doDeleteYieldTags()` throws: the anonymous class of
    /// `testDeleteItemsWhenFetchingTagsFails`.
    DeleteYieldTags,
}

const FAILING_CLASS: &str =
    "Symfony\\Component\\Cache\\Tests\\Fixtures\\FailingTagFilesystemAdapter";

impl Backend for FailingTagFilesystem {
    const CLASS: &'static str = FAILING_CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        self.0.do_fetch(ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.0.do_have(id)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        self.0.do_clear(namespace)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.0.do_delete(ids)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        self.0.do_save(values, lifetime)
    }

    fn tag_storage(&self) -> Option<&dyn TagStorage> {
        Some(self)
    }

    fn duplicate(&self) -> Self {
        Self(self.0.duplicate(), self.1)
    }
}

impl TagStorage for FailingTagFilesystem {
    fn do_save_tagged(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
        add_tag_data: &TagData,
        remove_tag_data: &TagData,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let mut failed = self
            .0
            .do_save_tagged(values, lifetime, add_tag_data, remove_tag_data)?;

        if self.1 != Fails::SaveTags {
            return Ok(failed);
        }

        // Simulate tag save failure by returning tag IDs as failed
        failed.extend(add_tag_data.keys().cloned());

        Ok(failed)
    }

    fn do_delete_yield_tags(
        &self,
        ids: &[Vec<u8>],
        tags: &mut DeletedTags,
    ) -> Result<(), Throwable> {
        if self.1 == Fails::DeleteYieldTags {
            return Err(Arc::new(Exception::new(
                Kind::Logic,
                "Fetching tags failed.",
            )));
        }
        self.0.do_delete_yield_tags(ids, tags)
    }

    fn do_delete_tag_relations(&self, tag_data: &TagData) -> Result<bool, Throwable> {
        self.0.do_delete_tag_relations(tag_data)
    }

    fn do_invalidate(&self, tag_ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.0.do_invalidate(tag_ids)
    }
}

/// Whether the system lets this process create symbolic links, which the
/// adapter stores its tags in. Windows does with a privilege or in
/// Developer Mode only; elsewhere the tests always run.
pub fn can_symlink() -> bool {
    #[cfg(windows)]
    {
        static CAN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            let link = std::env::temp_dir().join(format!(
                "symfony-cache-symlink-probe-{}",
                std::process::id()
            ));
            let made = std::os::windows::fs::symlink_file("target", &link).is_ok();
            let _ = std::fs::remove_file(&link);
            made
        });
        if !*CAN {
            eprintln!("skipped: this Windows account cannot create symbolic links");
        }
        *CAN
    }
    #[cfg(not(windows))]
    true
}

#[test]
fn testCommitDoesNotFailWhenTagSaveFails() {
    let _clock = time_sensitive();
    let pool = cases::create_cache_pool::<Case>("testCommitDoesNotFailWhenTagSaveFails");
    let dir = pool.dir();
    let backend = FilesystemTagAware::new(FAILING_CLASS, b"", Some(&dir), None).unwrap();
    let adapter =
        AbstractAdapter::new(FailingTagFilesystem(backend, Fails::SaveTags), b"", 0).unwrap();

    let mut item = adapter.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    item.tag(&Value::from("tag1")).unwrap();
    adapter.save_deferred(&item);

    assert!(
        !adapter.commit(),
        "Commit should return false when tag save fails"
    );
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
fn testInvalidTag() {
    tag_cases::test_invalid_tag::<Case>();
}

#[test]
fn testInvalidateTags() {
    if !can_symlink() {
        return;
    }
    tag_cases::test_invalidate_tags::<Case>();
}

#[test]
fn testInvalidateCommits() {
    if !can_symlink() {
        return;
    }
    tag_cases::test_invalidate_commits::<Case>();
}

#[test]
fn testTagsAreCleanedOnSave() {
    if !can_symlink() {
        return;
    }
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
    if !can_symlink() {
        return;
    }
    tag_cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if !can_symlink() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testRefreshAfterExpires() {
    if !can_symlink() {
        return;
    }
    tag_cases::test_refresh_after_expires::<Case>();
}

#[test]
fn testNamespacesAndTags() {
    if !can_symlink() {
        return;
    }
    tag_cases::test_namespaces_and_tags::<Case>();
}

#[test]
fn testKeysCannotOverwriteTags() {
    if !can_symlink() {
        return;
    }
    tag_cases::test_keys_cannot_overwrite_tags::<Case>();
}

#[test]
fn testDeleteItemsWhenUnlinkFails() {
    if can_symlink() {
        cases::test_delete_items_when_unlink_fails::<Case>();
    }
}

#[cfg(unix)]
#[test]
fn testDeleteItemsWhenFileIsNotReadable() {
    cases::test_delete_items_when_file_is_not_readable::<Case>();
}

#[test]
fn testDeleteItemsWhenFetchingTagsFails() {
    if !can_symlink() {
        return;
    }
    let _clock = time_sensitive();
    let pools = cases::create_cache_pool::<Case>("testDeleteItemsWhenFetchingTagsFails");
    let backend = FilesystemTagAware::new(FAILING_CLASS, b"", Some(&pools.dir()), None).unwrap();
    let pool = AbstractAdapter::new(
        FailingTagFilesystem(backend, Fails::DeleteYieldTags),
        b"",
        0,
    )
    .unwrap();

    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    pool.save(&item);

    assert!(pool.delete_item(b"foo").unwrap());
    assert!(!pool.has_item(b"foo").unwrap());
}

/// A pool whose `doUnlink()` gives `false` while `fail` is set.
fn with_failing_unlink(dir: &[u8]) -> (FilesystemTagAwareAdapter, Arc<AtomicBool>) {
    let fail = Arc::new(AtomicBool::new(true));
    let fails = Arc::clone(&fail);
    let unlink = Unlink(Arc::new(move |file| {
        !fails.load(Ordering::Relaxed)
            && php2rs_compatibility_tools::value::path::to_path(file)
                .is_some_and(|file| std::fs::remove_file(file).is_ok())
    }));
    let backend = FilesystemTagAware::new(FAILING_CLASS, b"", Some(dir), None).unwrap();
    let pool = AbstractAdapter::new(backend.with_unlink(unlink), b"", 0).unwrap();
    (pool, fail)
}

fn save_tagged(pool: &FilesystemTagAwareAdapter, key: &[u8], tag: &str) -> bool {
    let mut item = pool.get_item(key).unwrap();
    item.set(Value::from("old"));
    pool.save(item.tag(&Value::from(tag)).unwrap())
}

#[test]
fn testFailedInvalidationCanBeRetried() {
    let directory = cases::create_cache_pool::<Case>("testFailedInvalidationCanBeRetried");
    let (pool, fail) = with_failing_unlink(&directory.dir());
    assert!(save_tagged(&pool, b"product", "catalog"));
    assert!(!pool.invalidate_tags(&[b"catalog"]).unwrap());
    assert!(pool.has_item(b"product").unwrap());

    fail.store(false, Ordering::Relaxed);
    assert!(pool.invalidate_tags(&[b"catalog"]).unwrap());
    assert!(!pool.has_item(b"product").unwrap());
}

#[test]
fn testFailedRemovalOfExpiredItemFailsCommitTagAware() {
    let pool =
        cases::create_cache_pool::<Case>("testFailedRemovalOfExpiredItemFailsCommitTagAware");
    cases::failed_removal_of_expired_item_fails_commit(pool.backend().duplicate());
}

#[test]
fn testFailedPoolClearKeepsTagInvalidationWorking() {
    let directory =
        cases::create_cache_pool::<Case>("testFailedPoolClearKeepsTagInvalidationWorking");
    let (pool, fail) = with_failing_unlink(&directory.dir());
    assert!(save_tagged(&pool, b"order", "orders"));
    assert!(!pool.clear());
    fail.store(false, Ordering::Relaxed);

    assert!(pool.invalidate_tags(&[b"orders"]).unwrap());
    assert!(!pool.has_item(b"order").unwrap());
}

#[test]
fn testClearPrefixKeepsUnrelatedDeferredUpdates() {
    filesystem_cases::clear_prefix_keeps_unrelated_deferred_updates::<Case>();
}

#[cfg(unix)]
#[test]
fn testFailedWriteRemovesPartialFile() {
    if cases::with_limited_file_size(
        "filesystem_tag_aware_adapter_test::testFailedWriteRemovesPartialFile",
    ) {
        filesystem_cases::failed_write_removes_partial_file(
            "testFailedWriteRemovesPartialFile-tag-aware",
        );
    }
}

#[test]
fn testFailedRemovalOfExpiredItemFailsCommit() {
    filesystem_cases::failed_removal_of_expired_item(
        "testFailedRemovalOfExpiredItemFailsCommit-tag-aware",
    );
}
