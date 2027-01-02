//! PhpArrayAdapterWithFallbackTest.php at symfony/cache: `new
//! PhpArrayAdapter(self::$file, new FilesystemAdapter('php-array-fallback',
//! $defaultLifetime))` with no warmed-up file, so every call goes to the
//! fallback pool, with the AdapterTestCase.php tests it inherits
//! (`adapter_test_case`). Upstream skips `testPrune`, `testNamespaces` and
//! the two SQL tests; they are `n/a` in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpArrayAdapterWithFallbackTest.php Tests/Adapter/AdapterTestCase.php

use php2rs_rustfony_cache::adapter::SharedAdapter;
use php2rs_rustfony_cache::{AdapterInterface as _, FilesystemAdapter, PhpArrayAdapter};

use crate::adapter_test_case as cases;
use crate::reset_adapters::reset_forwards_the_shutdown_flag;

/// `createCachePool($defaultLifetime)`.
struct Case;

impl cases::Case for Case {
    type Pool = PhpArrayAdapter<FilesystemAdapter>;

    const LABEL: &'static str = "php-array-with-fallback";

    fn create(dir: &[u8], default_lifetime: i64) -> PhpArrayAdapter<FilesystemAdapter> {
        let file = [dir, b"/php-array-adapter-test.php"].concat();
        let fallback =
            FilesystemAdapter::create(b"php-array-fallback", default_lifetime, Some(dir), None)
                .unwrap();
        PhpArrayAdapter::new(file, fallback)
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
fn testDefaultLifeTime() {
    cases::test_default_life_time::<Case>();
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly() {
    reset_forwards_the_shutdown_flag(|inner| {
        let file = std::env::temp_dir().join("symfony-rs-php-array-reset-no-file.php");
        let file = php2rs_compatibility_tools::value::path::from_path(&file);
        let pool = PhpArrayAdapter::new(file, SharedAdapter(inner));
        move |shutdown| pool.reset_pool_with(shutdown)
    });
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}
