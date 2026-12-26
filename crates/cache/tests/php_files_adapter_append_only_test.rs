//! PhpFilesAdapterAppendOnlyTest.php at symfony/cache: `new PhpFilesAdapter('sf-cache', 0, null,
//! true)`, with the tests it inherits (`adapter_test_case`).
//! Upstream skips `testDefaultLifeTime`, `testExpiration` (`"PhpFilesAdapter in
//! append-only mode does not expiration."`) and the two SQL tests; they are
//! `n/a` in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpFilesAdapterAppendOnlyTest.php Tests/Adapter/PhpFilesAdapterTest.php Tests/Adapter/AdapterTestCase.php

use crate::adapter_test_case as cases;

type Case = cases::PhpFilesCase<true>;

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
