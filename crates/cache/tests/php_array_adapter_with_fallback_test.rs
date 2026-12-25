//! PhpArrayAdapterWithFallbackTest.php at symfony/cache: `new
//! PhpArrayAdapter(self::$file, new FilesystemAdapter('php-array-fallback',
//! $defaultLifetime))` with no warmed-up file, so every call goes to the
//! fallback pool, with the AdapterTestCase.php tests it inherits
//! (`adapter_test_case`). Upstream skips `testPrune`, `testNamespaces` and
//! the two SQL tests; they are `n/a` in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpArrayAdapterWithFallbackTest.php Tests/Adapter/AdapterTestCase.php

use symfony_cache::{FilesystemAdapter, PhpArrayAdapter};

use crate::adapter_test_case as cases;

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
