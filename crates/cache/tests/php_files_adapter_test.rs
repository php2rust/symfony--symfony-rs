//! PhpFilesAdapterTest.php at symfony/cache: `new PhpFilesAdapter('sf-cache')`, with
//! the AdapterTestCase.php tests it inherits (`php_files_adapter_cases`).
//! Upstream skips `testDefaultLifeTime` (`"PhpFilesAdapter does not allow
//! configuring a default lifetime."`) and the two SQL tests; they are `n/a`
//! in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpFilesAdapterTest.php Tests/Adapter/AdapterTestCase.php

use crate::php_files_adapter_cases as cases;

const APPEND_ONLY: bool = false;

#[test]
fn testGet() {
    cases::test_get(APPEND_ONLY);
}

#[test]
fn testRecursiveGet() {
    cases::test_recursive_get(APPEND_ONLY);
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    cases::test_dont_save_when_asked_not_to(APPEND_ONLY);
}

#[test]
fn testGetMetadata() {
    cases::test_get_metadata(APPEND_ONLY);
}

#[test]
fn testExpiration() {
    cases::test_expiration(APPEND_ONLY);
}

#[test]
fn testNotUnserializable() {
    cases::test_not_unserializable(APPEND_ONLY);
}

#[test]
fn testPrune() {
    cases::test_prune(APPEND_ONLY);
}

#[test]
fn testClearPrefix() {
    cases::test_clear_prefix(APPEND_ONLY);
}

#[test]
fn testClearPrefixWithUnderscore() {
    cases::test_clear_prefix_with_underscore(APPEND_ONLY);
}

#[test]
fn testClearWithInvalidPrefix() {
    cases::test_clear_with_invalid_prefix(APPEND_ONLY);
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    cases::test_weird_data_matching_metadata_wrapped_values(APPEND_ONLY);
}

#[test]
fn testNullByteInKey() {
    cases::test_null_byte_in_key(APPEND_ONLY);
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    cases::test_numeric_keys_work_after_memory_leak_prevention(APPEND_ONLY);
}

#[test]
fn testErrorsDontInvalidate() {
    cases::test_errors_dont_invalidate(APPEND_ONLY);
}

#[test]
fn testNamespaces() {
    cases::test_namespaces(APPEND_ONLY);
}
