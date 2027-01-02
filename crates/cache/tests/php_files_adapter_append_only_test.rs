//! PhpFilesAdapterAppendOnlyTest.php at symfony/cache: `new PhpFilesAdapter('sf-cache', 0, null,
//! true)`, with the tests it inherits (`adapter_test_case`).
//! Upstream skips `testDefaultLifeTime`, `testExpiration` (`"PhpFilesAdapter in
//! append-only mode does not expiration."`) and the two SQL tests; they are
//! `n/a` in the parity manifest.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpFilesAdapterAppendOnlyTest.php Tests/Adapter/PhpFilesAdapterTest.php Tests/Adapter/AdapterTestCase.php

use crate::{adapter_test_case as cases, php_files_adapter_test as file_cases};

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

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

#[test]
fn testKeysWithTheSameXxh128HashDoNotShareTheirFile() {
    file_cases::keys_with_the_same_xxh128_hash_do_not_share_their_file(
        "testKeysWithTheSameXxh128Hash-append-only",
    );
}

#[cfg(unix)]
#[test]
fn testSaveDoesNotChangeAFileThatIsBeingRead() {
    file_cases::save_does_not_change_a_file_that_is_being_read::<Case>();
}

#[test]
fn testSaveDoesNotWaitWhenTheFileIsNotWritable() {
    file_cases::save_does_not_wait_when_the_file_is_not_writable::<Case>();
}

#[cfg(unix)]
#[test]
fn testSaveWhenTheFileIsDeletedWhileItIsBeingRead() {
    file_cases::save_when_the_file_is_deleted_while_it_is_being_read::<Case>();
}

#[cfg(windows)]
#[test]
fn testSaveKeepsTheCurrentTimeOfTheFileOnWindows() {
    file_cases::save_keeps_the_current_time_of_the_file::<Case>();
}
