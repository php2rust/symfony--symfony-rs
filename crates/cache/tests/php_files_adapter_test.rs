//! PhpFilesAdapterTest.php at symfony/cache: `new PhpFilesAdapter('sf-cache')`, with
//! the AdapterTestCase.php tests it inherits (`adapter_test_case`).
//! Upstream skips `testDefaultLifeTime` (`"PhpFilesAdapter does not allow
//! configuring a default lifetime."`) and the two SQL tests; they are `n/a`
//! in the parity manifest. There is no `OPcache`: every read is of the file.
//!
//! Upstream: symfony/cache Tests/Adapter/PhpFilesAdapterTest.php Tests/Adapter/AdapterTestCase.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_cache::PhpFilesAdapter;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;

type Case = cases::PhpFilesCase<false>;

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

fn save(pool: &PhpFilesAdapter, value: &str) {
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::from(value));
    pool.save(&item);
}

#[test]
fn testHitWhenOpcacheDoesNotHoldTheFile() {
    let pool = cases::create_cache_pool::<Case>("testHitWhenOpcacheDoesNotHoldTheFile");
    let another = || <Case as cases::Case>::create(&pool.dir(), 0);

    save(&pool, "bar");
    assert!(another().has_item(b"foo").unwrap());

    save(&pool, "baz");
    assert_eq!(
        Value::from("baz"),
        another().get_item(b"foo").unwrap().get()
    );
}

/// The file of an item: `getFile($cache, getId($cache, $key))`.
fn file(pool: &PhpFilesAdapter, key: &[u8]) -> std::path::PathBuf {
    let file = pool.backend().get_file(&pool.id(key).unwrap(), false);
    php2rs_compatibility_tools::value::path::to_path(&file).unwrap()
}

/// `testKeysWithTheSameXxh128HashDoNotShareTheirFile`.
pub fn keys_with_the_same_xxh128_hash_do_not_share_their_file(test: &str) {
    const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter";
    let key = |first: u8, second: u8| {
        [
            "-".repeat(64 - CLASS.len()).as_bytes(),
            &[0x7c, 0x01, 0x81, 0x2c, first, 0, 0, 0],
            "-".repeat(56).as_bytes(),
            &[0xde, 0xd4, 0x6d, 0xe9, second, 0, 0, 0],
            "-".repeat(184).as_bytes(),
        ]
        .concat()
    };
    let (key1, key2) = (key(1, 2), key(2, 1));
    let hash = |key: &[u8]| twox_hash::XxHash3_128::oneshot(&[CLASS.as_bytes(), key].concat());
    assert_eq!(hash(&key1), hash(&key2));

    let directory = cases::create_cache_pool::<Case>(test);
    let cache = PhpFilesAdapter::create(b"", 0, Some(&directory.dir()), false).unwrap();
    let mut item = cache.get_item(&key1).unwrap();
    item.set(Value::from("value 1"));
    assert!(cache.save(&item));

    assert!(!cache.get_item(&key2).unwrap().is_hit());
}

/// `testSaveDoesNotChangeAFileThatIsBeingRead`: on Windows upstream waits
/// for the reader in `usleep()`; the reader ends after the save elsewhere.
#[cfg(unix)]
pub fn save_does_not_change_a_file_that_is_being_read<C: cases::Case<Pool = PhpFilesAdapter>>() {
    use std::io::Read as _;
    let cache = cases::create_cache_pool::<C>("testSaveDoesNotChangeAFileThatIsBeingRead");
    save(&cache, "old");

    let file = file(&cache, b"foo");
    let old = std::fs::read(&file).unwrap();
    let mut reader = std::fs::File::open(&file).unwrap();

    save(&cache, "new");
    let mut read = Vec::new();
    reader.read_to_end(&mut read).unwrap();

    assert_eq!(old, read);
    assert_eq!(Value::from("new"), cache.get_item(b"foo").unwrap().get());
}

/// `testSaveDoesNotWaitWhenTheFileIsNotWritable`: the time of the save in
/// place of the calls of `usleep()` (upstream waits up to 1 s on Windows).
pub fn save_does_not_wait_when_the_file_is_not_writable<C: cases::Case<Pool = PhpFilesAdapter>>() {
    let cache = cases::create_cache_pool::<C>("testSaveDoesNotWaitWhenTheFileIsNotWritable");
    save(&cache, "old");

    let file = file(&cache, b"foo");
    let writable = std::fs::metadata(&file).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&file, read_only).unwrap();

    let start = std::time::Instant::now();
    save(&cache, "new");
    let elapsed = start.elapsed();
    // Windows does not delete a read-only file
    let _ = std::fs::set_permissions(&file, writable);

    assert!(
        elapsed < std::time::Duration::from_millis(900),
        "{elapsed:?}"
    );
}

/// `testSaveWhenTheFileIsDeletedWhileItIsBeingRead`.
#[cfg(unix)]
pub fn save_when_the_file_is_deleted_while_it_is_being_read<
    C: cases::Case<Pool = PhpFilesAdapter>,
>() {
    let cache = cases::create_cache_pool::<C>("testSaveWhenTheFileIsDeletedWhileItIsBeingRead");
    save(&cache, "old");

    let file = file(&cache, b"foo");
    let reader = std::fs::File::open(&file).unwrap();
    std::fs::remove_file(&file).unwrap();

    save(&cache, "new");
    drop(reader);
    assert_eq!(Value::from("new"), cache.get_item(b"foo").unwrap().get());
}

#[test]
fn testKeysWithTheSameXxh128HashDoNotShareTheirFile() {
    keys_with_the_same_xxh128_hash_do_not_share_their_file("testKeysWithTheSameXxh128Hash");
}

#[cfg(unix)]
#[test]
fn testSaveDoesNotChangeAFileThatIsBeingRead() {
    save_does_not_change_a_file_that_is_being_read::<Case>();
}

#[test]
fn testSaveDoesNotWaitWhenTheFileIsNotWritable() {
    save_does_not_wait_when_the_file_is_not_writable::<Case>();
}

#[cfg(unix)]
#[test]
fn testSaveWhenTheFileIsDeletedWhileItIsBeingRead() {
    save_when_the_file_is_deleted_while_it_is_being_read::<Case>();
}

/// `testSaveKeepsTheCurrentTimeOfTheFileOnWindows`.
#[cfg(windows)]
pub fn save_keeps_the_current_time_of_the_file<C: cases::Case<Pool = PhpFilesAdapter>>() {
    let cache = cases::create_cache_pool::<C>("testSaveKeepsTheCurrentTimeOfTheFileOnWindows");
    save(&cache, "bar");

    let modified = std::fs::metadata(file(&cache, b"foo"))
        .unwrap()
        .modified()
        .unwrap();
    let age = modified.elapsed().unwrap_or_default();
    assert!(age < std::time::Duration::from_secs(5), "{age:?}");
}

#[cfg(windows)]
#[test]
fn testSaveKeepsTheCurrentTimeOfTheFileOnWindows() {
    save_keeps_the_current_time_of_the_file::<Case>();
}
